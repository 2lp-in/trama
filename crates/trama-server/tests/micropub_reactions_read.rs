//! Micropub — leitura de reações por entrada (#105, SPEC-038):
//! `GET /micropub?q=reactions&url=<canônica>` atrás do escopo
//! `reactions:read` devolve as reações VIVAS da entrada (tipo,
//! actor, alvo e data) em JSON, com contagens por tipo
//! explícitas vindas da mesma consulta. No molde de
//! `indieauth_api.rs`: com escopo lê, sem escopo é 403
//! `insufficient_scope`, token inválido ou ausente é 401, e
//! reação tombstonada não aparece nem conta.

use std::net::SocketAddr;

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use trama_core::{
    EntryType, InteractionContext, Protocol, ReactionActor, ReactionType, UniversalEntry,
    UniversalReaction, Visibility,
};
use trama_server::{router_with_fetcher, GuardedFetcher};
use trama_storage_sqlite::{ActorProfile, SqliteStore};

const NOW: &str = "2026-12-28T12:00:00Z";
const BASE: &str = "https://lumen.pink";
const CLIENT: &str = "https://cliente.exemplo/";
const ENTRY_URL: &str = "https://lumen.pink/notes/nota";
const MARIA: &str = "https://remoto.exemplo/users/maria";

fn profile() -> ActorProfile {
    ActorProfile {
        handle: "lumen".into(),
        display_name: Some("Lumen".into()),
        summary: None,
        avatar_url: None,
        base_url: BASE.into(),
        ap_actor_uri: None,
        ap_public_key_pem: None,
        ap_key_id: None,
        ap_key_algorithm: None,
        extensions: json!({}),
        updated_at: NOW.into(),
    }
}

fn entry(id: &str, slug: &str, url: &str) -> UniversalEntry {
    UniversalEntry {
        id: id.into(),
        slug: slug.into(),
        canonical_url: url.into(),
        entry_type: EntryType::Note,
        visibility: Visibility::Public,
        published_at: NOW.into(),
        updated_at: None,
        language: "pt-BR".into(),
        title: None,
        summary: None,
        body_markdown: "post da casa".into(),
        tags: vec![],
        wikilinks: vec![],
        attachments: vec![],
        interaction: InteractionContext::default(),
        location: None,
        metadata: Default::default(),
        author: None,
        content_warning: None,
        syndicated: vec![],
        extensions: Default::default(),
    }
}

fn reaction(
    id: &str,
    protocol: Protocol,
    external_id: &str,
    reaction_type: ReactionType,
    actor: ReactionActor,
    content_html: Option<&str>,
    created_at: &str,
) -> UniversalReaction {
    UniversalReaction {
        id: id.into(),
        entry_id: "e1".into(),
        protocol,
        external_id: external_id.into(),
        reaction_type,
        actor,
        content_html: content_html.map(str::to_string),
        parent_reaction_id: None,
        created_at: created_at.into(),
        ingested_at: NOW.into(),
    }
}

fn maria_actor() -> ReactionActor {
    ReactionActor {
        native_id: Some(MARIA.into()),
        name: Some("Maria".into()),
        handle: Some("@maria@remoto.exemplo".into()),
        profile_url: Some("https://remoto.exemplo/@maria".into()),
        avatar_url: None,
    }
}

/// Loja com o post `e1` e três reações vivas (like e repost da
/// Maria por AP, reply por IndieWeb) — a base dos testes de
/// leitura.
fn store_com_reacoes() -> SqliteStore {
    let store = SqliteStore::open_in_memory().unwrap();
    store.save_actor_profile(&profile()).unwrap();
    store.save_entry(&entry("e1", "nota", ENTRY_URL)).unwrap();
    store
        .upsert_reaction(&reaction(
            "r1",
            Protocol::ActivityPub,
            "https://remoto.exemplo/users/maria/statuses/100",
            ReactionType::Like,
            maria_actor(),
            None,
            "2026-12-28T10:00:00Z",
        ))
        .unwrap();
    store
        .upsert_reaction(&reaction(
            "r2",
            Protocol::IndieWeb,
            "https://blog.exemplo/resposta",
            ReactionType::Reply,
            ReactionActor {
                native_id: None,
                name: Some("Beto".into()),
                handle: None,
                profile_url: Some("https://blog.exemplo/".into()),
                avatar_url: None,
            },
            Some("<p>concordo</p>"),
            "2026-12-28T11:00:00Z",
        ))
        .unwrap();
    store
        .upsert_reaction(&reaction(
            "r3",
            Protocol::ActivityPub,
            "https://remoto.exemplo/users/maria/statuses/101",
            ReactionType::Repost,
            maria_actor(),
            None,
            "2026-12-28T11:30:00Z",
        ))
        .unwrap();
    store
}

fn token(store: &SqliteStore, scopes: &[&str]) -> String {
    trama_identity::create_indieauth_token(
        store,
        CLIENT,
        scopes.iter().map(|scope| scope.to_string()).collect(),
        NOW,
    )
    .unwrap()
    .token
}

async fn serve(store: SqliteStore) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = router_with_fetcher(store, GuardedFetcher::new(), false);
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    addr
}

// ---- HTTP cru ---------------------------------------------------------------

struct HttpResult {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl HttpResult {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|_| panic!("corpo não é JSON: {}", self.body))
    }
}

fn urlencode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

async fn get(addr: SocketAddr, path: &str, authorization: Option<&str>) -> HttpResult {
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut raw = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n");
    if let Some(value) = authorization {
        raw.push_str(&format!("Authorization: Bearer {value}\r\n"));
    }
    raw.push_str("\r\n");
    stream.write_all(raw.as_bytes()).await.unwrap();
    let mut text = String::new();
    stream.read_to_string(&mut text).await.unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status: u16 = head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    let headers = head
        .lines()
        .skip(1)
        .filter_map(|line| {
            line.split_once(':')
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        })
        .collect();
    HttpResult {
        status,
        headers,
        body: body.to_string(),
    }
}

async fn get_reactions(addr: SocketAddr, token: Option<&str>, url: &str) -> HttpResult {
    let path = format!("/micropub?q=reactions&url={}", urlencode(url));
    get(addr, &path, token).await
}

// ---- Testes ------------------------------------------------------------------

#[tokio::test]
async fn com_escopo_le_reacoes_vivas_com_tipo_actor_alvo_data_e_contagens() {
    let store = store_com_reacoes();
    let reader = token(&store, &["reactions:read"]);
    let addr = serve(store).await;

    let result = get_reactions(addr, Some(&reader), ENTRY_URL).await;
    assert_eq!(result.status, 200, "corpo: {}", result.body);
    let body = result.json();
    assert_eq!(body["url"], ENTRY_URL);

    let reactions = body["reactions"].as_array().unwrap();
    assert_eq!(reactions.len(), 3, "corpo: {}", result.body);

    let like = &reactions[0];
    assert_eq!(like["type"], "like");
    assert_eq!(like["protocol"], "activity_pub");
    assert_eq!(like["actor"]["native_id"], MARIA);
    assert_eq!(like["actor"]["handle"], "@maria@remoto.exemplo");
    assert_eq!(like["actor"]["name"], "Maria");
    assert_eq!(
        like["actor"]["profile_url"],
        "https://remoto.exemplo/@maria"
    );
    assert_eq!(like["target"], ENTRY_URL);
    assert_eq!(
        like["url"],
        "https://remoto.exemplo/users/maria/statuses/100"
    );
    assert_eq!(like["published"], "2026-12-28T10:00:00Z");

    let reply = &reactions[1];
    assert_eq!(reply["type"], "reply");
    assert_eq!(reply["protocol"], "indie_web");
    assert_eq!(reply["actor"]["profile_url"], "https://blog.exemplo/");
    assert_eq!(reply["content"], "<p>concordo</p>");
    assert_eq!(reply["published"], "2026-12-28T11:00:00Z");

    assert_eq!(reactions[2]["type"], "repost");

    // Contagens explícitas, da mesma consulta: um de cada tipo.
    assert_eq!(body["counts"]["like"], 1);
    assert_eq!(body["counts"]["reply"], 1);
    assert_eq!(body["counts"]["repost"], 1);
    assert_eq!(body["counts"]["total"], 3);
    // Tipo sem reação viva NÃO entra nas contagens: o objeto tem
    // exatamente os tipos presentes mais o total (é o que mata o
    // mutante `> 0` → `>= 0` do filtro de contagens).
    let counts = body["counts"].as_object().unwrap();
    let mut keys: Vec<&str> = counts.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["like", "reply", "repost", "total"]);
}

#[tokio::test]
async fn sem_o_escopo_e_403_insufficient_scope_nomeando_reactions_read() {
    let store = store_com_reacoes();
    // Token válido, mas só com o escopo de gestão de post: ler
    // reações não vem de tabela.
    let writer = token(&store, &["post:write"]);
    let addr = serve(store).await;

    let result = get_reactions(addr, Some(&writer), ENTRY_URL).await;
    assert_eq!(result.status, 403, "corpo: {}", result.body);
    let body = result.json();
    assert_eq!(body["error"], "insufficient_scope");
    assert_eq!(body["scope"], "reactions:read");
    let authenticate = result.header("www-authenticate").unwrap_or("");
    assert!(
        authenticate.contains("reactions:read"),
        "WWW-Authenticate sem o escopo: {authenticate}"
    );
}

#[tokio::test]
async fn token_invalido_e_401() {
    let store = store_com_reacoes();
    let addr = serve(store).await;

    let result = get_reactions(addr, Some("token-que-nao-existe"), ENTRY_URL).await;
    assert_eq!(result.status, 401, "corpo: {}", result.body);
    assert_eq!(result.json()["error"], "invalid_token");
}

#[tokio::test]
async fn sem_token_e_401() {
    let store = store_com_reacoes();
    let addr = serve(store).await;

    let result = get_reactions(addr, None, ENTRY_URL).await;
    assert_eq!(result.status, 401, "corpo: {}", result.body);
    assert_eq!(result.json()["error"], "invalid_token");
}

#[tokio::test]
async fn reacao_tombstonada_nao_aparece_nem_conta() {
    let store = store_com_reacoes();
    // Um segundo like, apagado na origem: vira tombstone.
    store
        .upsert_reaction(&reaction(
            "r4",
            Protocol::ActivityPub,
            "https://remoto.exemplo/users/maria/statuses/102",
            ReactionType::Like,
            maria_actor(),
            None,
            "2026-12-28T11:45:00Z",
        ))
        .unwrap();
    store
        .delete_reaction_at(
            Protocol::ActivityPub,
            "https://remoto.exemplo/users/maria/statuses/102",
            NOW,
        )
        .unwrap();
    let reader = token(&store, &["reactions:read"]);
    let addr = serve(store).await;

    let result = get_reactions(addr, Some(&reader), ENTRY_URL).await;
    assert_eq!(result.status, 200, "corpo: {}", result.body);
    let body = result.json();
    let reactions = body["reactions"].as_array().unwrap();
    assert_eq!(reactions.len(), 3, "corpo: {}", result.body);
    assert!(
        reactions
            .iter()
            .all(|item| item["url"] != "https://remoto.exemplo/users/maria/statuses/102"),
        "tombstone vazou na lista: {}",
        result.body
    );
    assert_eq!(body["counts"]["like"], 1);
    assert_eq!(body["counts"]["total"], 3);
}

#[tokio::test]
async fn post_vivo_sem_reacoes_devolve_lista_vazia_e_total_zero() {
    let store = SqliteStore::open_in_memory().unwrap();
    store.save_actor_profile(&profile()).unwrap();
    store.save_entry(&entry("e1", "nota", ENTRY_URL)).unwrap();
    let reader = token(&store, &["reactions:read"]);
    let addr = serve(store).await;

    let result = get_reactions(addr, Some(&reader), ENTRY_URL).await;
    assert_eq!(result.status, 200, "corpo: {}", result.body);
    let body = result.json();
    assert_eq!(body["reactions"], json!([]));
    assert_eq!(body["counts"]["total"], 0);
}

#[tokio::test]
async fn sem_url_e_400() {
    let store = store_com_reacoes();
    let reader = token(&store, &["reactions:read"]);
    let addr = serve(store).await;

    let result = get(addr, "/micropub?q=reactions", Some(&reader)).await;
    assert_eq!(result.status, 400, "corpo: {}", result.body);
    assert_eq!(result.json()["error"], "invalid_request");
}

#[tokio::test]
async fn post_inexistente_e_400() {
    let store = store_com_reacoes();
    let reader = token(&store, &["reactions:read"]);
    let addr = serve(store).await;

    let result = get_reactions(addr, Some(&reader), "https://lumen.pink/notes/nada").await;
    assert_eq!(result.status, 400, "corpo: {}", result.body);
    assert_eq!(result.json()["error"], "invalid_request");
}

#[tokio::test]
async fn post_excluido_e_400() {
    let store = store_com_reacoes();
    store.delete_entry("e1", NOW).unwrap();
    let reader = token(&store, &["reactions:read"]);
    let addr = serve(store).await;

    let result = get_reactions(addr, Some(&reader), ENTRY_URL).await;
    assert_eq!(result.status, 400, "corpo: {}", result.body);
    assert_eq!(result.json()["error"], "invalid_request");
}
