//! O binário em modo condomínio (SPEC-021 + SPEC-039): sobe
//! pela raiz de tenants de verdade, resolve pelo Host e serve a
//! home com o tema inicial do `tenant.toml` — a fiação do
//! `main`/`serve_tenants` que os testes de roteador não veem.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use trama_storage_sqlite::{ActorProfile, SqliteStore};

const BIN: &str = env!("CARGO_BIN_EXE_trama-server");
const NOW: &str = "2026-12-28T12:00:00Z";
const DOMAIN: &str = "alfa.example";

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn temp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("trama-binario-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn http_get(port: u16, host: &str, path: &str) -> Option<(u16, String)> {
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .ok()?;
    stream
        .write_all(
            format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes(),
        )
        .ok()?;
    let mut raw = String::new();
    stream.read_to_string(&mut raw).ok()?;
    let status = raw
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())?;
    let body = raw
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
        .unwrap_or_default();
    Some((status, body))
}

#[test]
fn binario_serve_o_tenant_da_raiz_com_o_tema_inicial() {
    // Tenant completo no layout da SPEC-020, com o tema inicial
    // declarado no tenant.toml (SPEC-039).
    let root = temp_root("condominio");
    let dir = root.join(DOMAIN);
    std::fs::create_dir_all(dir.join("media")).unwrap();
    std::fs::create_dir_all(dir.join("secrets")).unwrap();
    std::fs::write(
        dir.join("tenant.toml"),
        "handle = \"alfa\"\ntheme = \"casa\"\n",
    )
    .unwrap();
    {
        let store = SqliteStore::open(dir.join("trama.db")).unwrap();
        store
            .save_actor_profile(&ActorProfile {
                handle: "alfa".into(),
                display_name: Some("Casa da Alfa".into()),
                summary: None,
                avatar_url: None,
                base_url: format!("https://{DOMAIN}"),
                ap_actor_uri: None,
                ap_public_key_pem: None,
                ap_key_id: None,
                ap_key_algorithm: None,
                extensions: serde_json::json!({}),
                updated_at: NOW.into(),
            })
            .unwrap();
    }

    // Porta livre efêmera.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();

    let child = Command::new(BIN)
        .arg("--tenants-dir")
        .arg(&root)
        .arg("--bind")
        .arg(format!("127.0.0.1:{port}"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut guard = ChildGuard(child);

    // Espera o processo atender (ou morrer na partida).
    let deadline = Instant::now() + Duration::from_secs(120);
    let health = loop {
        if let Some(status) = guard.0.try_wait().unwrap() {
            panic!("o binário morreu na partida: {status}");
        }
        if let Some(resposta) = http_get(port, DOMAIN, "/healthz") {
            break resposta;
        }
        assert!(Instant::now() < deadline, "o binário não subiu a tempo");
        std::thread::sleep(Duration::from_millis(200));
    };
    assert_eq!(health.0, 200);

    // A home do tenant responde pelo Host, com o h-card dele e a
    // folha do tema vigente (o inicial do tenant.toml: da casa).
    let (status, body) = http_get(port, DOMAIN, "/").expect("home do tenant");
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("h-card"), "{body}");
    assert!(body.contains("Casa da Alfa"), "{body}");
    assert!(body.contains("--trama-width: 42rem"), "{body}");

    let _ = std::fs::remove_dir_all(&root);
}
