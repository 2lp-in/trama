//! Bloquear/desbloquear pela superfície Micropub (ticket #104,
//! SPEC-037): `POST /micropub` com `action=block`/`action=unblock`
//! atrás do escopo próprio `moderation:write`, reusando o MESMO
//! miolo do painel (blocklist + efeitos retroativos + diário) e
//! enfileirando o `Block` assinado para a inbox do actor conhecido
//! — a fixture remota captura e confere. Sem token é 401, sem o
//! escopo é 403, alvo vazio ou `kind` inválido é 400 sem gravar.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, OnceLock};

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::Router;
use rsa::pkcs8::{EncodePublicKey, LineEnding};
use rsa::{RsaPrivateKey, RsaPublicKey};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use trama_core::{
    EntryType, InteractionContext, Protocol, ReactionActor, ReactionType, UniversalEntry,
    UniversalReaction, Visibility,
};
use trama_identity::ApSigner;
use trama_server::{process_ap_due, router_with_signer, GuardedFetcher};
use trama_storage_sqlite::{ActorProfile, ApFollower, SqliteStore};

const OUR_ACTOR: &str = "https://lumen.pink/ap/actor";
const OUR_KEY_ID: &str = "https://lumen.pink/ap/actor#main-key";
const NOW: &str = "2026-12-28T12:00:00Z";
const CLIENT: &str = "https://cliente.exemplo/";

fn operator_key() -> &'static (RsaPrivateKey, String) {
    static KEY: OnceLock<(RsaPrivateKey, String)> = OnceLock::new();
    KEY.get_or_init(|| {
        let private = RsaPrivateKey::new(&mut rand::rngs::OsRng, 2048).unwrap();
        let pem = RsaPublicKey::from(&private)
            .to_public_key_pem(LineEnding::LF)
            .unwrap();
        (private, pem)
    })
}

// ---- Fixture remota: só a inbox que captura ------------------------------

#[derive(Clone)]
struct Remote {
    captured: Arc<Mutex<Vec<String>>>,
}

impl Remote {
    fn captured(&self) -> Vec<String> {
        self.captured.lock().unwrap().clone()
    }
}

async fn remote_router() -> (Remote, SocketAddr) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let remote = Remote {
        captured: Arc::new(Mutex::new(Vec::new())),
    };
    let app = Router::new()
        .route(
            "/inbox",
            post(|State(remote): State<Remote>, body: String| async move {
                remote.captured.lock().unwrap().push(body);
                StatusCode::ACCEPTED
            }),
        )
        .with_state(remote.clone());
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (remote, addr)
}

fn actor_id(addr: SocketAddr) -> String {
    format!("http://{addr}/users/maria")
}

fn inbox_url(addr: SocketAddr) -> String {
    format!("http://{addr}/inbox")
}

// ---- Nosso lado ------------------------------------------------------------

fn our_store() -> SqliteStore {
    let store = SqliteStore::open_in_memory().unwrap();
    store
        .save_actor_profile(&ActorProfile {
            handle: "lumen".into(),
            display_name: Some("Lumen".into()),
            summary: None,
            avatar_url: None,
            base_url: "https://lumen.pink".into(),
            ap_actor_uri: Some(OUR_ACTOR.into()),
            ap_public_key_pem: Some(operator_key().1.clone()),
            ap_key_id: Some(OUR_KEY_ID.into()),
            ap_key_algorithm: Some("rsa_sha256".into()),
            extensions: json!({}),
            updated_at: NOW.into(),
        })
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

async fn our_server(
    store: SqliteStore,
    remote_addr: SocketAddr,
) -> (SocketAddr, GuardedFetcher, ApSigner) {
    let fetcher = GuardedFetcher::for_tests([remote_addr]);
    let signer = ApSigner::new(OUR_KEY_ID.to_string(), operator_key().0.clone()).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = router_with_signer(store, fetcher.clone(), false, Some(signer.clone()));
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (addr, fetcher, signer)
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

async fn pump(store: &SqliteStore, fetcher: &GuardedFetcher, signer: &ApSigner) {
    let unix = now_unix();
    let outcomes = process_ap_due(
        store,
        fetcher,
        Some(signer),
        &trama_storage_sqlite::rfc3339_from_unix(unix),
        unix,
        "teste-block",
    )
    .await;
    assert!(
        outcomes
            .iter()
            .all(|(_, outcome)| *outcome == trama_server::ApOutcome::Delivered),
        "{outcomes:?}"
    );
}

/// Maria é seguidora aceita nossa, com uma reação viva num post.
fn seed_follower_and_reaction(store: &SqliteStore, remote_addr: SocketAddr) {
    let maria = actor_id(remote_addr);
    store
        .upsert_follower(&ApFollower {
            actor_uri: maria.clone(),
            inbox_url: inbox_url(remote_addr),
            shared_inbox_url: None,
            state: "accepted".into(),
            followed_at: NOW.into(),
            updated_at: NOW.into(),
        })
        .unwrap();
    store
        .save_entry(&UniversalEntry {
            id: "e1".into(),
            slug: "nota".into(),
            canonical_url: "https://lumen.pink/notes/nota".into(),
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
        })
        .unwrap();
    store
        .upsert_reaction(&UniversalReaction {
            id: "r1".into(),
            entry_id: "e1".into(),
            protocol: Protocol::ActivityPub,
            external_id: format!("{maria}/statuses/1"),
            reaction_type: ReactionType::Reply,
            actor: ReactionActor {
                native_id: Some(maria),
                name: None,
                handle: None,
                profile_url: None,
                avatar_url: None,
            },
            content_html: Some("<p>spam da maria</p>".into()),
            parent_reaction_id: None,
            created_at: NOW.into(),
            ingested_at: NOW.into(),
        })
        .unwrap();
}

// ---- HTTP cru ---------------------------------------------------------------

struct HttpResult {
    status: u16,
    body: String,
}

async fn post_micropub(
    addr: SocketAddr,
    authorization: Option<&str>,
    content_type: &str,
    body: &str,
) -> HttpResult {
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut raw = "POST /micropub HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n".to_string();
    if let Some(value) = authorization {
        raw.push_str(&format!("Authorization: Bearer {value}\r\n"));
    }
    raw.push_str(&format!("Content-Type: {content_type}\r\n"));
    raw.push_str(&format!("Content-Length: {}\r\n\r\n", body.len()));
    raw.push_str(body);
    stream.write_all(raw.as_bytes()).await.unwrap();
    let mut text = String::new();
    stream.read_to_string(&mut text).await.unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status: u16 = head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    HttpResult {
        status,
        body: body.to_string(),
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

fn form(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(key, value)| format!("{key}={}", urlencode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

// ---- Testes ------------------------------------------------------------------

#[tokio::test]
async fn block_sem_token_e_401_e_sem_escopo_e_403() {
    let (_remote, remote_addr) = remote_router().await;
    let store = our_store();
    let (addr, _fetcher, _signer) = our_server(store.clone(), remote_addr).await;
    let alvo = actor_id(remote_addr);
    let corpo = form(&[("action", "block"), ("kind", "actor"), ("target", &alvo)]);

    let result = post_micropub(addr, None, "application/x-www-form-urlencoded", &corpo).await;
    assert_eq!(result.status, 401, "{}", result.body);

    let so_post = token(&store, &["post:write"]);
    let result = post_micropub(
        addr,
        Some(&so_post),
        "application/x-www-form-urlencoded",
        &corpo,
    )
    .await;
    assert_eq!(result.status, 403, "{}", result.body);
    let erro: Value = serde_json::from_str(&result.body).unwrap();
    assert_eq!(erro["error"], "insufficient_scope");
    assert_eq!(erro["scope"], "moderation:write");
    assert!(store.blocklist().unwrap().is_empty());
}

#[tokio::test]
async fn block_de_actor_grava_efeitos_e_entrega_block_a_inbox_remota() {
    let (remote, remote_addr) = remote_router().await;
    let store = our_store();
    seed_follower_and_reaction(&store, remote_addr);
    let (addr, fetcher, signer) = our_server(store.clone(), remote_addr).await;
    let alvo = actor_id(remote_addr);
    let com_escopo = token(&store, &["moderation:write"]);

    let result = post_micropub(
        addr,
        Some(&com_escopo),
        "application/x-www-form-urlencoded",
        &form(&[
            ("action", "block"),
            ("kind", "actor"),
            ("target", &alvo),
            ("reason", "spam"),
        ]),
    )
    .await;
    assert_eq!(result.status, 200, "{}", result.body);
    let corpo: Value = serde_json::from_str(&result.body).unwrap();
    assert_eq!(corpo["status"], "blocked");
    assert_eq!(corpo["kind"], "actor");
    assert_eq!(corpo["target"], alvo);

    // Blocklist, efeitos retroativos e diário — o miolo do painel.
    let blocklist = store.blocklist().unwrap();
    assert_eq!(blocklist.len(), 1);
    assert_eq!(blocklist[0].kind, "actor");
    assert_eq!(blocklist[0].value, alvo);
    assert_eq!(blocklist[0].reason.as_deref(), Some("spam"));
    assert!(
        store.followers(None).unwrap().is_empty(),
        "bloquear encerra a seguidora"
    );
    let record = store.reaction_record_by_id("r1").unwrap().unwrap();
    assert!(record.is_tombstoned(), "reação viva vira tombstone");
    let log = store.moderation_log_recent(10).unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].action, "block_actor");
    assert_eq!(log[0].target, alvo);

    // O Block sai pela fila assinada e pousa na inbox remota.
    pump(&store, &fetcher, &signer).await;
    let captured = remote.captured();
    assert_eq!(captured.len(), 1);
    let block: Value = serde_json::from_str(&captured[0]).unwrap();
    assert_eq!(block["type"], "Block");
    assert_eq!(block["actor"], OUR_ACTOR);
    assert_eq!(block["object"], alvo);
    assert!(block["id"]
        .as_str()
        .unwrap()
        .starts_with("https://lumen.pink/ap/blocks/"));
}

#[tokio::test]
async fn block_de_actor_desconhecido_bloqueia_sem_emitir_atividade() {
    let (remote, remote_addr) = remote_router().await;
    let store = our_store();
    let (addr, fetcher, signer) = our_server(store.clone(), remote_addr).await;
    let com_escopo = token(&store, &["moderation:write"]);
    // Sem relação nenhuma: nem seguidora, nem seguido, nem cache.
    let result = post_micropub(
        addr,
        Some(&com_escopo),
        "application/json",
        &json!({"action": "block", "target": actor_id(remote_addr)}).to_string(),
    )
    .await;
    assert_eq!(result.status, 200, "{}", result.body);
    assert_eq!(store.blocklist().unwrap().len(), 1);
    pump(&store, &fetcher, &signer).await;
    assert!(
        remote.captured().is_empty(),
        "sem inbox conhecida, nada sai"
    );
}

#[tokio::test]
async fn block_de_dominio_grava_sem_atividade_e_unblock_limpa() {
    let (remote, remote_addr) = remote_router().await;
    let store = our_store();
    let (addr, fetcher, signer) = our_server(store.clone(), remote_addr).await;
    let com_escopo = token(&store, &["moderation:write"]);
    let dominio = format!("{remote_addr}");

    let result = post_micropub(
        addr,
        Some(&com_escopo),
        "application/x-www-form-urlencoded",
        &form(&[
            ("action", "block"),
            ("kind", "domain"),
            ("target", &dominio),
        ]),
    )
    .await;
    assert_eq!(result.status, 200, "{}", result.body);
    let blocklist = store.blocklist().unwrap();
    assert_eq!(blocklist.len(), 1);
    assert_eq!(blocklist[0].kind, "domain");
    pump(&store, &fetcher, &signer).await;
    assert!(remote.captured().is_empty());

    let result = post_micropub(
        addr,
        Some(&com_escopo),
        "application/x-www-form-urlencoded",
        &form(&[
            ("action", "unblock"),
            ("kind", "domain"),
            ("target", &dominio),
        ]),
    )
    .await;
    assert_eq!(result.status, 204, "{}", result.body);
    assert!(store.blocklist().unwrap().is_empty());
    let log = store.moderation_log_recent(10).unwrap();
    assert!(log.iter().any(|a| a.action == "block_domain"));
    assert!(log.iter().any(|a| a.action == "unblock_domain"));
}

#[tokio::test]
async fn unblock_de_actor_conhecido_entrega_undo_do_block() {
    let (remote, remote_addr) = remote_router().await;
    let store = our_store();
    seed_follower_and_reaction(&store, remote_addr);
    let (addr, fetcher, signer) = our_server(store.clone(), remote_addr).await;
    let alvo = actor_id(remote_addr);
    let com_escopo = token(&store, &["moderation:write"]);

    let result = post_micropub(
        addr,
        Some(&com_escopo),
        "application/x-www-form-urlencoded",
        &form(&[("action", "block"), ("target", &alvo)]),
    )
    .await;
    assert_eq!(result.status, 200, "{}", result.body);
    pump(&store, &fetcher, &signer).await;
    assert_eq!(remote.captured().len(), 1);

    // A relação de seguidora foi encerrada pelo bloqueio, mas o
    // actor segue conhecido pelo cache? Não: quem guarda a inbox
    // para o Undo é a relação capturada — o unblock resolve pela
    // seguidora/seguido/cache; aqui re-semeamos a seguidora para
    // representar um actor conhecido por outra via (seguido).
    store
        .upsert_following(&trama_storage_sqlite::ApFollowing {
            actor_uri: alvo.clone(),
            inbox_url: inbox_url(remote_addr),
            shared_inbox_url: None,
            state: "accepted".into(),
            followed_at: NOW.into(),
            updated_at: NOW.into(),
        })
        .unwrap();

    let result = post_micropub(
        addr,
        Some(&com_escopo),
        "application/x-www-form-urlencoded",
        &form(&[("action", "unblock"), ("target", &alvo)]),
    )
    .await;
    assert_eq!(result.status, 204, "{}", result.body);
    assert!(store.blocklist().unwrap().is_empty());
    // Desbloquear não ressuscita o tombstone (SPEC-011).
    assert!(store
        .reaction_record_by_id("r1")
        .unwrap()
        .unwrap()
        .is_tombstoned());

    pump(&store, &fetcher, &signer).await;
    let captured = remote.captured();
    assert_eq!(captured.len(), 2);
    let undo: Value = serde_json::from_str(&captured[1]).unwrap();
    assert_eq!(undo["type"], "Undo");
    assert_eq!(undo["actor"], OUR_ACTOR);
    assert_eq!(undo["object"]["type"], "Block");
    assert_eq!(undo["object"]["object"], alvo);
}

#[tokio::test]
async fn block_invalido_e_400_sem_gravar() {
    let (_remote, remote_addr) = remote_router().await;
    let store = our_store();
    let (addr, _fetcher, _signer) = our_server(store.clone(), remote_addr).await;
    let com_escopo = token(&store, &["moderation:write"]);

    for corpo in [
        form(&[("action", "block"), ("kind", "actor"), ("target", "")]),
        form(&[
            ("action", "block"),
            ("kind", "planeta"),
            ("target", &actor_id(remote_addr)),
        ]),
        form(&[("action", "block"), ("kind", "domain"), ("target", "  ")]),
    ] {
        let result = post_micropub(
            addr,
            Some(&com_escopo),
            "application/x-www-form-urlencoded",
            &corpo,
        )
        .await;
        assert_eq!(result.status, 400, "{corpo} -> {}", result.body);
    }
    assert!(store.blocklist().unwrap().is_empty());
    assert!(store.moderation_log_recent(10).unwrap().is_empty());
    assert!(store.queue_recent(10).unwrap().is_empty());
}

// ---- Painel com worker: o disparo em background é da moderação ---------------

struct RawResult {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl RawResult {
    fn cookie(&self, name: &str) -> Option<String> {
        self.headers
            .iter()
            .filter(|(key, _)| key.eq_ignore_ascii_case("set-cookie"))
            .find_map(|(_, value)| {
                value
                    .split(';')
                    .next()
                    .and_then(|pair| pair.strip_prefix(&format!("{name}=")))
                    .map(str::to_string)
            })
    }
}

async fn raw_request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    body: Option<&str>,
) -> RawResult {
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut raw = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n");
    if let Some(cookie) = cookie {
        raw.push_str(&format!("Cookie: {cookie}\r\n"));
    }
    if let Some(body) = body {
        raw.push_str("Content-Type: application/x-www-form-urlencoded\r\n");
        raw.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    raw.push_str("\r\n");
    if let Some(body) = body {
        raw.push_str(body);
    }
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
    RawResult {
        status,
        headers,
        body: body.to_string(),
    }
}

fn hidden_value(html: &str, name: &str) -> Option<String> {
    let marker = format!("name=\"{name}\" value=\"");
    let start = html.find(&marker)? + marker.len();
    let end = html[start..].find('"')? + start;
    Some(html[start..end].to_string())
}

/// Bloquear PELO PAINEL com a instância rodando com worker: quem
/// entrega o `Block` na inbox remota é o disparo em background da
/// própria moderação (`spawn_delivery`), sem bomba manual na fila.
/// É o mutante `spawn_delivery -> ()` que este teste existe para
/// pegar: sem o disparo, a atividade fica na fila e nada chega.
#[tokio::test]
async fn block_pelo_painel_com_worker_entrega_block_sem_bomba_manual() {
    const PASSWORD: &str = "senha-forte-104";
    let (remote, remote_addr) = remote_router().await;
    let store = our_store();
    trama_identity::set_initial_password(&store, PASSWORD, NOW).unwrap();
    seed_follower_and_reaction(&store, remote_addr);
    let fetcher = GuardedFetcher::for_tests([remote_addr]);
    let signer = ApSigner::new(OUR_KEY_ID.to_string(), operator_key().0.clone()).unwrap();
    let session = trama_identity::SessionSigner::from_secret(vec![7u8; 32]).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app =
        trama_server::router_with_admin(store.clone(), fetcher, true, Some(signer), Some(session));
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let alvo = actor_id(remote_addr);

    // Login da operadora (página -> csrf + cookie -> sessão).
    let page = raw_request(addr, "GET", "/admin/login", None, None).await;
    assert_eq!(page.status, 200, "{}", page.body);
    let csrf = hidden_value(&page.body, "csrf").expect("csrf do login");
    let csrf_cookie = page.cookie("trama_csrf").expect("cookie csrf");
    let login = raw_request(
        addr,
        "POST",
        "/admin/login",
        Some(&format!("trama_csrf={csrf_cookie}")),
        Some(&form(&[("password", PASSWORD), ("csrf", &csrf)])),
    )
    .await;
    assert_eq!(login.status, 303, "{}", login.body);
    let session_cookie = format!(
        "trama_session={}",
        login.cookie("trama_session").expect("cookie de sessão")
    );

    let page = raw_request(
        addr,
        "GET",
        "/admin/moderation",
        Some(&session_cookie),
        None,
    )
    .await;
    assert_eq!(page.status, 200, "{}", page.body);
    let csrf = hidden_value(&page.body, "csrf").expect("csrf da moderação");
    let blocked = raw_request(
        addr,
        "POST",
        "/admin/moderation/block",
        Some(&session_cookie),
        Some(&form(&[
            ("csrf", &csrf),
            ("kind", "actor"),
            ("value", &alvo),
            ("reason", "spam"),
        ])),
    )
    .await;
    assert_eq!(blocked.status, 303, "{}", blocked.body);
    assert_eq!(store.blocklist().unwrap().len(), 1);

    // Sem pump: a entrega tem que acontecer sozinha, pelo disparo.
    let mut captured = remote.captured();
    for _ in 0..150 {
        if !captured.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        captured = remote.captured();
    }
    assert_eq!(
        captured.len(),
        1,
        "o Block do painel não chegou sem bomba manual"
    );
    let block: Value = serde_json::from_str(&captured[0]).unwrap();
    assert_eq!(block["type"], "Block");
    assert_eq!(block["actor"], OUR_ACTOR);
    assert_eq!(block["object"], alvo);
}
