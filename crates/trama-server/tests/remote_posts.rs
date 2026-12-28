//! Posts remotos de quem se segue (ticket #102, SPEC-036): Create
//! avulso de actor com following `accepted` é persistido em caixa
//! própria, sanitizado, e resolve pela superfície da operadora
//! (`GET /micropub?q=source&url=<id>`); de não-seguido (ou de
//! following não-aceito) continua descartado; `Delete` remoto
//! tombstona e a resolução some com ele. Fixture e assinatura no
//! mesmo molde de `activitypub_inbox.rs`.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, Mutex, OnceLock};

use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json};
use axum::routing::{get, post};
use axum::Router;
use rsa::pkcs1v15::{Signature, SigningKey};
use rsa::pkcs8::{EncodePublicKey, LineEnding};
use rsa::signature::{SignatureEncoding as _, Signer as _};
use rsa::{RsaPrivateKey, RsaPublicKey};
use serde_json::{json, Value};
use sha2::Sha256;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use trama_adapter_activitypub::{
    build_signing_string, format_http_date, format_signature_header, sha256_digest_header,
};
use trama_identity::ApSigner;
use trama_server::{router_with_signer, GuardedFetcher};
use trama_storage_sqlite::{ActorProfile, ApFollowing, SqliteStore};

const OUR_ACTOR: &str = "https://lumen.pink/ap/actor";
const OUR_KEY_ID: &str = "https://lumen.pink/ap/actor#main-key";
const NOW: &str = "2026-12-28T12:00:00Z";
const CLIENT: &str = "https://cliente.exemplo/";

fn keypair(
    pem_slot: &'static OnceLock<(RsaPrivateKey, String)>,
) -> &'static (RsaPrivateKey, String) {
    pem_slot.get_or_init(|| {
        let private = RsaPrivateKey::new(&mut rand::rngs::OsRng, 2048).unwrap();
        let pem = RsaPublicKey::from(&private)
            .to_public_key_pem(LineEnding::LF)
            .unwrap();
        (private, pem)
    })
}

fn remote_key() -> &'static (RsaPrivateKey, String) {
    static KEY: OnceLock<(RsaPrivateKey, String)> = OnceLock::new();
    keypair(&KEY)
}

fn operator_key() -> &'static (RsaPrivateKey, String) {
    static KEY: OnceLock<(RsaPrivateKey, String)> = OnceLock::new();
    keypair(&KEY)
}

#[derive(Clone)]
struct Remote {
    actor_doc: Value,
    #[allow(dead_code)]
    captured: Arc<Mutex<Vec<String>>>,
    #[allow(dead_code)]
    inbox_status: Arc<AtomicUsize>,
    #[allow(dead_code)]
    actor_needs_signature: Arc<AtomicBool>,
}

async fn remote_router() -> (Remote, SocketAddr) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{addr}");
    let actor_id = format!("{base}/users/maria");
    let remote = Remote {
        actor_doc: json!({
            "@context": ["https://www.w3.org/ns/activitystreams", "https://w3id.org/security/v1"],
            "id": actor_id,
            "type": "Person",
            "preferredUsername": "maria",
            "name": "Maria Remota",
            "url": format!("{base}/@maria"),
            "inbox": format!("{base}/inbox"),
            "outbox": format!("{base}/outbox"),
            "endpoints": { "sharedInbox": format!("{base}/inbox") },
            "publicKey": {
                "id": format!("{actor_id}#main-key"),
                "owner": actor_id,
                "publicKeyPem": remote_key().1,
            }
        }),
        captured: Arc::new(Mutex::new(Vec::new())),
        inbox_status: Arc::new(AtomicUsize::new(202)),
        actor_needs_signature: Arc::new(AtomicBool::new(false)),
    };
    let app = Router::new()
        .route(
            "/users/maria",
            get(
                |State(remote): State<Remote>, _headers: HeaderMap| async move {
                    (
                        [(
                            header::CONTENT_TYPE,
                            "application/activity+json; charset=utf-8",
                        )],
                        Json(remote.actor_doc.clone()),
                    )
                        .into_response()
                },
            ),
        )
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

fn seed_following(store: &SqliteStore, remote_addr: SocketAddr, state: &str) {
    store
        .upsert_following(&ApFollowing {
            actor_uri: actor_id(remote_addr),
            inbox_url: inbox_url(remote_addr),
            shared_inbox_url: None,
            state: state.to_string(),
            followed_at: NOW.to_string(),
            updated_at: NOW.to_string(),
        })
        .unwrap();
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

async fn our_server(store: SqliteStore, fetcher: GuardedFetcher) -> SocketAddr {
    let signer = ApSigner::new(OUR_KEY_ID.to_string(), operator_key().0.clone()).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = router_with_signer(store, fetcher, false, Some(signer));
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    addr
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn signed_headers(
    key: &RsaPrivateKey,
    key_id: &str,
    path: &str,
    host: &str,
    body: &str,
    date_unix: i64,
) -> Vec<(String, String)> {
    let digest = sha256_digest_header(body.as_bytes());
    let date = format_http_date(date_unix);
    let signed = [
        "(request-target)".to_string(),
        "host".to_string(),
        "date".to_string(),
        "digest".to_string(),
    ];
    let values = |name: &str| match name {
        "host" => Some(host.to_string()),
        "date" => Some(date.clone()),
        "digest" => Some(digest.clone()),
        _ => None,
    };
    let signing = build_signing_string("post", path, &signed, &values).unwrap();
    let signature: Signature = SigningKey::<Sha256>::new(key.clone()).sign(signing.as_bytes());
    let signature_header = format_signature_header(
        key_id,
        &signed.iter().map(String::as_str).collect::<Vec<_>>(),
        &trama_adapter_activitypub::base64_encode(&signature.to_vec()),
    );
    vec![
        ("host".to_string(), host.to_string()),
        ("date".to_string(), date),
        ("digest".to_string(), digest),
        ("signature".to_string(), signature_header),
        (
            "content-type".to_string(),
            "application/activity+json".to_string(),
        ),
    ]
}

async fn post_raw(
    addr: SocketAddr,
    path: &str,
    headers: &[(String, String)],
    body: &str,
) -> (u16, String) {
    let mut request = format!("POST {path} HTTP/1.0\r\nContent-Length: {}\r\n", body.len());
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(body);
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).await.unwrap();
    let status: u16 = raw
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    (status, raw)
}

async fn post_activity_signed(our_addr: SocketAddr, activity: &Value) -> (u16, String) {
    let body = activity.to_string();
    let host = format!("127.0.0.1:{}", our_addr.port());
    let headers = signed_headers(
        &remote_key().0,
        &format!("{}#main-key", activity["actor"].as_str().unwrap()),
        "/ap/inbox",
        &host,
        &body,
        now_unix(),
    );
    post_raw(our_addr, "/ap/inbox", &headers, &body).await
}

fn create_avulso(
    remote_addr: SocketAddr,
    activity_id: &str,
    object_id: &str,
    content: &str,
) -> Value {
    json!({
        "@context": "https://www.w3.org/ns/activitystreams",
        "id": activity_id,
        "type": "Create",
        "actor": actor_id(remote_addr),
        "published": "2026-12-28T11:00:00Z",
        "object": {
            "id": object_id,
            "type": "Note",
            "attributedTo": actor_id(remote_addr),
            "content": content,
            "published": "2026-12-28T11:00:00Z",
            "url": object_id,
        }
    })
}

fn urlencode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Resolução pela superfície da operadora: `q=source&url=<ref>`.
async fn get_source(addr: SocketAddr, token: &str, reference: &str) -> (u16, String) {
    let path = format!("/micropub?q=source&url={}", urlencode(reference));
    let request =
        format!("GET {path} HTTP/1.0\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\n\r\n");
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).await.unwrap();
    let status: u16 = raw
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    let body = raw
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
        .unwrap_or_default();
    (status, body)
}

#[tokio::test]
async fn post_avulso_de_seguido_aceito_chega_sanitizado_e_e_observavel() {
    let (_remote, remote_addr) = remote_router().await;
    let store = our_store();
    seed_following(&store, remote_addr, "accepted");
    let fetcher = GuardedFetcher::for_tests([remote_addr]);
    let our_addr = our_server(store.clone(), fetcher).await;
    let leitura = token(&store, &["post:write"]);

    let object_id = format!("http://{remote_addr}/notes/post-da-maria");
    let activity = create_avulso(
        remote_addr,
        &format!("http://{remote_addr}/activities/create-1"),
        &object_id,
        "<p>Post novo da Maria</p><script>alert(1)</script>",
    );
    let (status, raw) = post_activity_signed(our_addr, &activity).await;
    assert_eq!(status, 202, "{raw}");

    let (status, body) = get_source(our_addr, &leitura, &object_id).await;
    assert_eq!(status, 200, "{body}");
    let objeto: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(objeto["type"], json!(["h-entry"]));
    let conteudo = objeto["properties"]["content"][0].as_str().unwrap();
    assert!(conteudo.contains("Post novo da Maria"), "{conteudo}");
    assert!(!conteudo.contains("<script"), "{conteudo}");
    assert_eq!(objeto["properties"]["url"][0], object_id);
    assert_eq!(objeto["properties"]["author"][0], actor_id(remote_addr));
}

#[tokio::test]
async fn artigo_de_seguido_resolve_com_nome_e_sem_nome_quando_ausente() {
    let (_remote, remote_addr) = remote_router().await;
    let store = our_store();
    seed_following(&store, remote_addr, "accepted");
    let fetcher = GuardedFetcher::for_tests([remote_addr]);
    let our_addr = our_server(store.clone(), fetcher).await;
    let leitura = token(&store, &["post:write"]);

    // Article com `name`: o nome atravessa a caixa e a resolução.
    let object_id = format!("http://{remote_addr}/articles/artigo-da-maria");
    let mut activity = create_avulso(
        remote_addr,
        &format!("http://{remote_addr}/activities/create-a"),
        &object_id,
        "<p>Corpo do artigo</p>",
    );
    activity["object"]["type"] = json!("Article");
    activity["object"]["name"] = json!("Artigo da Maria");
    let (status, raw) = post_activity_signed(our_addr, &activity).await;
    assert_eq!(status, 202, "{raw}");

    let (status, body) = get_source(our_addr, &leitura, &object_id).await;
    assert_eq!(status, 200, "{body}");
    let objeto: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(objeto["properties"]["name"][0], "Artigo da Maria");
    let conteudo = objeto["properties"]["content"][0].as_str().unwrap();
    assert!(conteudo.contains("Corpo do artigo"), "{conteudo}");

    // Note sem `name`: a propriedade não nasce vazia na resolução.
    let note_id = format!("http://{remote_addr}/notes/nota-sem-nome");
    let activity = create_avulso(
        remote_addr,
        &format!("http://{remote_addr}/activities/create-n"),
        &note_id,
        "<p>Nota simples</p>",
    );
    let (status, raw) = post_activity_signed(our_addr, &activity).await;
    assert_eq!(status, 202, "{raw}");
    let (status, body) = get_source(our_addr, &leitura, &note_id).await;
    assert_eq!(status, 200, "{body}");
    let objeto: Value = serde_json::from_str(&body).unwrap();
    assert!(objeto["properties"].get("name").is_none(), "{body}");
}

#[tokio::test]
async fn post_avulso_de_nao_seguido_continua_descartado() {
    let (_remote, remote_addr) = remote_router().await;
    let store = our_store();
    let fetcher = GuardedFetcher::for_tests([remote_addr]);
    let our_addr = our_server(store.clone(), fetcher).await;
    let leitura = token(&store, &["post:write"]);

    let object_id = format!("http://{remote_addr}/notes/post-de-estranha");
    let activity = create_avulso(
        remote_addr,
        &format!("http://{remote_addr}/activities/create-x"),
        &object_id,
        "<p>Ninguém segue esta autora</p>",
    );
    let (status, raw) = post_activity_signed(our_addr, &activity).await;
    assert_eq!(status, 202, "{raw}");

    let (status, body) = get_source(our_addr, &leitura, &object_id).await;
    assert_eq!(status, 400, "{body}");
}

#[tokio::test]
async fn post_avulso_de_following_pendente_tambem_e_descartado() {
    let (_remote, remote_addr) = remote_router().await;
    let store = our_store();
    seed_following(&store, remote_addr, "pending");
    let fetcher = GuardedFetcher::for_tests([remote_addr]);
    let our_addr = our_server(store.clone(), fetcher).await;
    let leitura = token(&store, &["post:write"]);

    let object_id = format!("http://{remote_addr}/notes/post-pendente");
    let activity = create_avulso(
        remote_addr,
        &format!("http://{remote_addr}/activities/create-p"),
        &object_id,
        "<p>Ainda não aceitou o Follow</p>",
    );
    let (status, raw) = post_activity_signed(our_addr, &activity).await;
    assert_eq!(status, 202, "{raw}");

    let (status, body) = get_source(our_addr, &leitura, &object_id).await;
    assert_eq!(status, 400, "{body}");
}

#[tokio::test]
async fn delete_remoto_some_com_o_post_remoto() {
    let (_remote, remote_addr) = remote_router().await;
    let store = our_store();
    seed_following(&store, remote_addr, "accepted");
    let fetcher = GuardedFetcher::for_tests([remote_addr]);
    let our_addr = our_server(store.clone(), fetcher).await;
    let leitura = token(&store, &["post:write"]);

    let object_id = format!("http://{remote_addr}/notes/post-apagavel");
    let activity = create_avulso(
        remote_addr,
        &format!("http://{remote_addr}/activities/create-d"),
        &object_id,
        "<p>Vai sumir</p>",
    );
    let (status, raw) = post_activity_signed(our_addr, &activity).await;
    assert_eq!(status, 202, "{raw}");
    let (status, body) = get_source(our_addr, &leitura, &object_id).await;
    assert_eq!(status, 200, "{body}");

    let delete = json!({
        "@context": "https://www.w3.org/ns/activitystreams",
        "id": format!("http://{remote_addr}/activities/delete-d"),
        "type": "Delete",
        "actor": actor_id(remote_addr),
        "object": {
            "id": object_id,
            "type": "Tombstone",
        }
    });
    let (status, raw) = post_activity_signed(our_addr, &delete).await;
    assert_eq!(status, 202, "{raw}");

    let (status, body) = get_source(our_addr, &leitura, &object_id).await;
    assert_eq!(status, 400, "{body}");
}

#[tokio::test]
async fn replay_do_mesmo_post_atualiza_sem_duplicar() {
    let (_remote, remote_addr) = remote_router().await;
    let store = our_store();
    seed_following(&store, remote_addr, "accepted");
    let fetcher = GuardedFetcher::for_tests([remote_addr]);
    let our_addr = our_server(store.clone(), fetcher).await;
    let leitura = token(&store, &["post:write"]);

    let object_id = format!("http://{remote_addr}/notes/post-repetido");
    for (n, conteudo) in [(1, "<p>Versão um</p>"), (2, "<p>Versão dois</p>")] {
        let activity = create_avulso(
            remote_addr,
            &format!("http://{remote_addr}/activities/create-r{n}"),
            &object_id,
            conteudo,
        );
        let (status, raw) = post_activity_signed(our_addr, &activity).await;
        assert_eq!(status, 202, "{raw}");
    }

    let (status, body) = get_source(our_addr, &leitura, &object_id).await;
    assert_eq!(status, 200, "{body}");
    let objeto: Value = serde_json::from_str(&body).unwrap();
    let conteudo = objeto["properties"]["content"][0].as_str().unwrap();
    assert!(conteudo.contains("Versão dois"), "{conteudo}");
}
