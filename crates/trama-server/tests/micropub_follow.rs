//! Seguir actor remoto pela superfície Micropub (ticket #101,
//! SPEC-035): `POST /micropub` com `action=follow` atrás do
//! escopo próprio `follow:write` — resolve o actor pelo fetcher
//! guardado, grava a relação `pending` em `ap_following` e
//! enfileira o `Follow` assinado para a inbox do remoto, que a
//! fixture captura e confere. `action=unfollow` remove a relação
//! e enfileira o `Undo`. Sem token é 401, sem o escopo é 403,
//! alvo bloqueado é recusado sem gravar nada.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, OnceLock};

use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Json};
use axum::routing::{get, post};
use axum::Router;
use rsa::pkcs8::{EncodePublicKey, LineEnding};
use rsa::{RsaPrivateKey, RsaPublicKey};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use trama_identity::ApSigner;
use trama_server::{process_ap_due, router_with_signer, GuardedFetcher};
use trama_storage_sqlite::{ActorProfile, SqliteStore};

const OUR_ACTOR: &str = "https://lumen.pink/ap/actor";
const OUR_KEY_ID: &str = "https://lumen.pink/ap/actor#main-key";
const NOW: &str = "2026-12-27T12:00:00Z";
const CLIENT: &str = "https://cliente.exemplo/";

fn remote_key() -> &'static (RsaPrivateKey, String) {
    static KEY: OnceLock<(RsaPrivateKey, String)> = OnceLock::new();
    KEY.get_or_init(|| {
        let private = RsaPrivateKey::new(&mut rand::rngs::OsRng, 2048).unwrap();
        let pem = RsaPublicKey::from(&private)
            .to_public_key_pem(LineEnding::LF)
            .unwrap();
        (private, pem)
    })
}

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

// ---- Fixture remota: documento de actor + inbox que captura --------------

#[derive(Clone)]
struct Remote {
    actor_doc: Value,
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
            "endpoints": { "sharedInbox": format!("{base}/shared-inbox") },
            "publicKey": {
                "id": format!("{actor_id}#main-key"),
                "owner": actor_id,
                "publicKeyPem": remote_key().1,
            }
        }),
        captured: Arc::new(Mutex::new(Vec::new())),
    };
    let app = Router::new()
        .route(
            "/users/maria",
            get(|State(remote): State<Remote>| async move {
                (
                    [(
                        header::CONTENT_TYPE,
                        "application/activity+json; charset=utf-8",
                    )],
                    Json(remote.actor_doc.clone()),
                )
                    .into_response()
            }),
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
        "teste-follow",
    )
    .await;
    assert!(
        outcomes
            .iter()
            .all(|(_, outcome)| *outcome == trama_server::ApOutcome::Delivered),
        "{outcomes:?}"
    );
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

fn form(action: &str, target: &str) -> String {
    format!("action={action}&target={}", urlencode(target))
}

// ---- Testes ------------------------------------------------------------------

#[tokio::test]
async fn follow_sem_token_e_401_e_sem_escopo_e_403() {
    let (_remote, remote_addr) = remote_router().await;
    let store = our_store();
    let (addr, _fetcher, _signer) = our_server(store.clone(), remote_addr).await;
    let alvo = actor_id(remote_addr);

    let result = post_micropub(
        addr,
        None,
        "application/x-www-form-urlencoded",
        &form("follow", &alvo),
    )
    .await;
    assert_eq!(result.status, 401, "{}", result.body);

    // Token válido, mas só com post:write: seguir é outro escopo.
    let so_post = token(&store, &["post:write"]);
    let result = post_micropub(
        addr,
        Some(&so_post),
        "application/x-www-form-urlencoded",
        &form("follow", &alvo),
    )
    .await;
    assert_eq!(result.status, 403, "{}", result.body);
    let erro: Value = serde_json::from_str(&result.body).unwrap();
    assert_eq!(erro["error"], "insufficient_scope");
    assert_eq!(erro["scope"], "follow:write");
    assert!(store.following(None).unwrap().is_empty());
}

#[tokio::test]
async fn follow_por_uri_grava_pending_e_entrega_follow_assinado() {
    let (remote, remote_addr) = remote_router().await;
    let store = our_store();
    let (addr, fetcher, signer) = our_server(store.clone(), remote_addr).await;
    let alvo = actor_id(remote_addr);
    let com_escopo = token(&store, &["follow:write"]);

    let result = post_micropub(
        addr,
        Some(&com_escopo),
        "application/x-www-form-urlencoded",
        &form("follow", &alvo),
    )
    .await;
    assert_eq!(result.status, 202, "{}", result.body);
    let corpo: Value = serde_json::from_str(&result.body).unwrap();
    assert_eq!(corpo["state"], "pending");
    assert_eq!(corpo["actor"], alvo);

    let seguindo = store.following(None).unwrap();
    assert_eq!(seguindo.len(), 1);
    assert_eq!(seguindo[0].actor_uri, alvo);
    assert_eq!(seguindo[0].state, "pending");
    assert_eq!(seguindo[0].inbox_url, inbox_url(remote_addr));
    assert_eq!(
        seguindo[0].shared_inbox_url.as_deref(),
        Some(format!("http://{remote_addr}/shared-inbox").as_str())
    );
    // O actor remoto foi cacheado pela resolução.
    assert!(store.remote_actor(&alvo).unwrap().is_some());

    // A fila entrega o Follow à inbox pessoal da Maria.
    pump(&store, &fetcher, &signer).await;
    let captured = remote.captured();
    assert_eq!(captured.len(), 1);
    let follow: Value = serde_json::from_str(&captured[0]).unwrap();
    assert_eq!(follow["type"], "Follow");
    assert_eq!(follow["actor"], OUR_ACTOR);
    assert_eq!(follow["object"], alvo);

    // Seguir de novo em JSON, ainda pendente: mesma relação, e o
    // Follow reenfileirado tem o mesmo id determinístico.
    let result = post_micropub(
        addr,
        Some(&com_escopo),
        "application/json",
        &json!({"action": "follow", "target": alvo}).to_string(),
    )
    .await;
    assert_eq!(result.status, 202, "{}", result.body);
    assert_eq!(store.following(None).unwrap().len(), 1);
    pump(&store, &fetcher, &signer).await;
    let captured = remote.captured();
    assert_eq!(captured.len(), 2);
    let de_novo: Value = serde_json::from_str(&captured[1]).unwrap();
    assert_eq!(de_novo["id"], follow["id"]);
}

#[tokio::test]
async fn follow_de_ator_bloqueado_e_recusado_sem_gravar() {
    let (_remote, remote_addr) = remote_router().await;
    let store = our_store();
    store
        .block("actor", &actor_id(remote_addr), Some("teste"), NOW)
        .unwrap();
    let (addr, _fetcher, _signer) = our_server(store.clone(), remote_addr).await;
    let com_escopo = token(&store, &["follow:write"]);
    let result = post_micropub(
        addr,
        Some(&com_escopo),
        "application/x-www-form-urlencoded",
        &form("follow", &actor_id(remote_addr)),
    )
    .await;
    assert_eq!(result.status, 400, "{}", result.body);
    assert!(store.following(None).unwrap().is_empty());
    assert!(store.queue_recent(10).unwrap().is_empty());
}

#[tokio::test]
async fn unfollow_remove_a_relacao_e_entrega_undo() {
    let (remote, remote_addr) = remote_router().await;
    let store = our_store();
    let (addr, fetcher, signer) = our_server(store.clone(), remote_addr).await;
    let alvo = actor_id(remote_addr);
    let com_escopo = token(&store, &["follow:write"]);

    let result = post_micropub(
        addr,
        Some(&com_escopo),
        "application/x-www-form-urlencoded",
        &form("follow", &alvo),
    )
    .await;
    assert_eq!(result.status, 202, "{}", result.body);
    pump(&store, &fetcher, &signer).await;

    let result = post_micropub(
        addr,
        Some(&com_escopo),
        "application/x-www-form-urlencoded",
        &form("unfollow", &alvo),
    )
    .await;
    assert_eq!(result.status, 204, "{}", result.body);
    assert!(store.following(None).unwrap().is_empty());

    pump(&store, &fetcher, &signer).await;
    let captured = remote.captured();
    assert_eq!(captured.len(), 2);
    let undo: Value = serde_json::from_str(&captured[1]).unwrap();
    assert_eq!(undo["type"], "Undo");
    assert_eq!(undo["actor"], OUR_ACTOR);
    assert_eq!(undo["object"]["type"], "Follow");
    assert_eq!(undo["object"]["object"], alvo);

    // Desfazer de novo: alvo que não consta é erro nomeado.
    let result = post_micropub(
        addr,
        Some(&com_escopo),
        "application/x-www-form-urlencoded",
        &form("unfollow", &alvo),
    )
    .await;
    assert_eq!(result.status, 400, "{}", result.body);
}
