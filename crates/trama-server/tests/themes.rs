//! Temas por tenant (ticket #117, SPEC-039): a operadora escolhe
//! na galeria do painel, a escolha grava no banco do próprio
//! tenant e não vaza pro vizinho do condomínio; sem escolha, o
//! tema vigente é o da casa; o `tenant.toml` só dá o valor
//! inicial e perde pra escolha gravada.

use std::path::PathBuf;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use trama_identity::SessionSigner;
use trama_server::tenant::discover_tenants;
use trama_server::{
    router_with_admin, router_with_tenants, AdminState, GuardedFetcher, TenantRuntime,
};
use trama_storage_sqlite::{ActorProfile, SqliteStore};

const NOW: &str = "2026-12-28T12:00:00Z";
const PASSWORD: &str = "senha-forte-123";
const ALFA: &str = "alfa.example";
const BETA: &str = "beta.example";

fn profile(handle: &str, domain: &str) -> ActorProfile {
    ActorProfile {
        handle: handle.into(),
        display_name: Some(format!("Casa de {handle}")),
        summary: None,
        avatar_url: None,
        base_url: format!("https://{domain}"),
        ap_actor_uri: None,
        ap_public_key_pem: None,
        ap_key_id: None,
        ap_key_algorithm: None,
        extensions: serde_json::json!({}),
        updated_at: NOW.into(),
    }
}

fn store_with_password(handle: &str, domain: &str) -> SqliteStore {
    let store = SqliteStore::open_in_memory().unwrap();
    store.save_actor_profile(&profile(handle, domain)).unwrap();
    trama_identity::set_initial_password(&store, PASSWORD, NOW).unwrap();
    store
}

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

fn form_body(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(key, value)| format!("{}={}", urlencode(key), urlencode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

async fn request(
    addr: std::net::SocketAddr,
    host: &str,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    body: Option<&str>,
) -> HttpResult {
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut raw_request =
        format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n");
    if let Some(cookie) = cookie {
        raw_request.push_str(&format!("Cookie: {cookie}\r\n"));
    }
    if let Some(body) = body {
        raw_request.push_str("Content-Type: application/x-www-form-urlencoded\r\n");
        raw_request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    raw_request.push_str("\r\n");
    if let Some(body) = body {
        raw_request.push_str(body);
    }
    stream.write_all(raw_request.as_bytes()).await.unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).await.unwrap();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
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

fn hidden_value(html: &str, name: &str) -> Option<String> {
    let marker = format!("name=\"{name}\" value=\"");
    let start = html.find(&marker)? + marker.len();
    let end = html[start..].find('"')? + start;
    Some(html[start..end].to_string())
}

/// Login completo num host do condomínio: devolve o cookie de sessão.
async fn login(addr: std::net::SocketAddr, host: &str) -> String {
    let page = request(addr, host, "GET", "/admin/login", None, None).await;
    assert_eq!(page.status, 200, "{}", page.body);
    let csrf = hidden_value(&page.body, "csrf").expect("csrf no formulário de login");
    let csrf_cookie = page.cookie("trama_csrf").expect("cookie csrf");
    let result = request(
        addr,
        host,
        "POST",
        "/admin/login",
        Some(&format!("trama_csrf={csrf_cookie}")),
        Some(&form_body(&[("password", PASSWORD), ("csrf", &csrf)])),
    )
    .await;
    assert_eq!(result.status, 303, "{}", result.body);
    let session = result.cookie("trama_session").expect("cookie de sessão");
    format!("trama_session={session}")
}

/// A página da galeria, autenticada, e o CSRF que ela carrega.
async fn theme_page(addr: std::net::SocketAddr, host: &str, cookie: &str) -> (HttpResult, String) {
    let page = request(addr, host, "GET", "/admin/theme", Some(cookie), None).await;
    assert_eq!(page.status, 200, "{}", page.body);
    let csrf = hidden_value(&page.body, "csrf").expect("csrf na página de temas");
    (page, csrf)
}

async fn serve_single(store: SqliteStore) -> std::net::SocketAddr {
    let router = router_with_admin(
        store,
        GuardedFetcher::new(),
        false,
        None,
        Some(SessionSigner::from_secret(vec![9u8; 32]).unwrap()),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    addr
}

#[tokio::test]
async fn painel_lista_a_galeria_e_a_escolha_persiste_no_tenant() {
    let store = store_with_password("lumen", "lumen.pink");
    let probe = store.clone();
    let addr = serve_single(store).await;
    let cookie = login(addr, "lumen.pink").await;

    // A galeria lista o tema da casa; sem escolha, o vigente é o
    // padrão do Trama.
    let (page, csrf) = theme_page(addr, "lumen.pink", &cookie).await;
    assert!(page.body.contains("Da casa"), "{}", page.body);
    assert!(page.body.contains("padrão do Trama"), "{}", page.body);
    // A navegação do painel leva à galeria (o link nasce com a rota).
    assert!(
        page.body.contains("<a href=\"/admin/theme\">Tema</a>"),
        "{}",
        page.body
    );
    // As amostras de cor das duas variantes acompanham cada tema.
    assert!(page.body.contains("clara ·"), "{}", page.body);
    assert!(page.body.contains("escura ·"), "{}", page.body);
    assert!(page.body.contains("background: #16181d"), "{}", page.body);
    // O rádio do tema vigente nasce marcado (e só ele).
    assert!(
        page.body.contains("value=\"casa\" checked"),
        "{}",
        page.body
    );

    // Escolher grava e volta pra página da galeria.
    let result = request(
        addr,
        "lumen.pink",
        "POST",
        "/admin/theme",
        Some(&cookie),
        Some(&form_body(&[("csrf", &csrf), ("theme", "casa")])),
    )
    .await;
    assert_eq!(result.status, 303, "{}", result.body);
    assert_eq!(result.header("location"), Some("/admin/theme"));
    assert_eq!(
        probe.tenant_setting("theme").unwrap(),
        Some("casa".to_string()),
        "a escolha mora no banco do tenant"
    );

    // A página passa a dizer que há escolha gravada, e a home
    // pública sai com a folha do tema da casa.
    let (page, _) = theme_page(addr, "lumen.pink", &cookie).await;
    assert!(
        page.body.contains("escolha gravada no painel"),
        "{}",
        page.body
    );
    let home = request(addr, "lumen.pink", "GET", "/", None, None).await;
    assert_eq!(home.status, 200, "{}", home.body);
    assert!(home.body.contains("--trama-width: 42rem"), "{}", home.body);
    assert!(home.body.contains("#16181d"), "{}", home.body);
}

#[tokio::test]
async fn painel_oferece_o_caderno_e_a_escolha_sai_na_home() {
    // #128 / SPEC-039: o quarto tema aparece na galeria do
    // painel com as amostras das duas variantes, a escolha
    // grava por tenant e a home pública sai com a folha dele.
    let store = store_with_password("lumen", "lumen.pink");
    let probe = store.clone();
    let addr = serve_single(store).await;
    let cookie = login(addr, "lumen.pink").await;

    let (page, csrf) = theme_page(addr, "lumen.pink", &cookie).await;
    assert!(page.body.contains("Caderno"), "{}", page.body);
    assert!(page.body.contains("value=\"caderno\""), "{}", page.body);
    assert!(page.body.contains("background: #ffffff"), "{}", page.body);
    assert!(page.body.contains("background: #171512"), "{}", page.body);

    let result = request(
        addr,
        "lumen.pink",
        "POST",
        "/admin/theme",
        Some(&cookie),
        Some(&form_body(&[("csrf", &csrf), ("theme", "caderno")])),
    )
    .await;
    assert_eq!(result.status, 303, "{}", result.body);
    assert_eq!(
        probe.tenant_setting("theme").unwrap(),
        Some("caderno".to_string())
    );

    let home = request(addr, "lumen.pink", "GET", "/", None, None).await;
    assert_eq!(home.status, 200, "{}", home.body);
    assert!(home.body.contains("--trama-width: 38rem"), "{}", home.body);
    assert!(
        home.body.contains("--trama-heading-caps: small-caps"),
        "{}",
        home.body
    );
    assert!(home.body.contains("#7f1d1d"), "{}", home.body);
}

#[tokio::test]
async fn tema_desconhecido_no_painel_e_recusado_e_nada_grava() {
    let store = store_with_password("lumen", "lumen.pink");
    let probe = store.clone();
    let addr = serve_single(store).await;
    let cookie = login(addr, "lumen.pink").await;
    let (_, csrf) = theme_page(addr, "lumen.pink", &cookie).await;

    let result = request(
        addr,
        "lumen.pink",
        "POST",
        "/admin/theme",
        Some(&cookie),
        Some(&form_body(&[("csrf", &csrf), ("theme", "nao-existe")])),
    )
    .await;
    assert_eq!(result.status, 422, "{}", result.body);
    assert_eq!(probe.tenant_setting("theme").unwrap(), None);
}

/// Sobe o condomínio alfa/beta com as lojas devolvidas pra prova.
async fn serve_condominio(
    seed_alfa: Option<String>,
) -> (std::net::SocketAddr, SqliteStore, SqliteStore) {
    let store_alfa = store_with_password("alfa", ALFA);
    let store_beta = store_with_password("beta", BETA);
    let probe_alfa = store_alfa.clone();
    let probe_beta = store_beta.clone();
    let app = router_with_tenants(
        vec![
            TenantRuntime {
                domain: ALFA.to_string(),
                store: store_alfa,
                signer: None,
                admin: Some(AdminState::new(
                    SessionSigner::from_secret(vec![7u8; 32]).unwrap(),
                )),
                media: None,
                theme_seed: seed_alfa,
            },
            TenantRuntime {
                domain: BETA.to_string(),
                store: store_beta,
                signer: None,
                admin: Some(AdminState::new(
                    SessionSigner::from_secret(vec![8u8; 32]).unwrap(),
                )),
                media: None,
                theme_seed: None,
            },
        ],
        GuardedFetcher::new(),
        false,
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (addr, probe_alfa, probe_beta)
}

#[tokio::test]
async fn escolha_de_um_tenant_nao_vaza_pro_outro() {
    let (addr, probe_alfa, probe_beta) = serve_condominio(None).await;

    // A alfa escolhe o tema da casa no painel dela.
    let cookie_alfa = login(addr, ALFA).await;
    let (_, csrf) = theme_page(addr, ALFA, &cookie_alfa).await;
    let result = request(
        addr,
        ALFA,
        "POST",
        "/admin/theme",
        Some(&cookie_alfa),
        Some(&form_body(&[("csrf", &csrf), ("theme", "casa")])),
    )
    .await;
    assert_eq!(result.status, 303, "{}", result.body);
    assert_eq!(
        probe_alfa.tenant_setting("theme").unwrap(),
        Some("casa".to_string())
    );
    // A beta não ganhou escolha nenhuma.
    assert_eq!(probe_beta.tenant_setting("theme").unwrap(), None);

    // O painel da beta segue no padrão, sem marca de escolha.
    let cookie_beta = login(addr, BETA).await;
    let (page_beta, _) = theme_page(addr, BETA, &cookie_beta).await;
    assert!(
        page_beta.body.contains("padrão do Trama"),
        "{}",
        page_beta.body
    );
    assert!(
        !page_beta.body.contains("escolha gravada no painel"),
        "{}",
        page_beta.body
    );

    // E a home da beta renderiza o tema da casa, o padrão.
    let home_beta = request(addr, BETA, "GET", "/", None, None).await;
    assert_eq!(home_beta.status, 200, "{}", home_beta.body);
    assert!(
        home_beta.body.contains("--trama-width: 42rem"),
        "{}",
        home_beta.body
    );
}

#[tokio::test]
async fn valor_inicial_do_tenant_toml_vale_sem_escolha_e_perde_pra_escolha() {
    let (addr, probe_alfa, _) = serve_condominio(Some("casa".to_string())).await;
    let cookie = login(addr, ALFA).await;

    // Sem escolha gravada, a página nomeia o valor inicial.
    let (page, csrf) = theme_page(addr, ALFA, &cookie).await;
    assert!(
        page.body.contains("valor inicial do tenant.toml"),
        "{}",
        page.body
    );

    // Gravada a escolha, ela é a fonte que a página nomeia.
    let result = request(
        addr,
        ALFA,
        "POST",
        "/admin/theme",
        Some(&cookie),
        Some(&form_body(&[("csrf", &csrf), ("theme", "casa")])),
    )
    .await;
    assert_eq!(result.status, 303, "{}", result.body);
    assert_eq!(
        probe_alfa.tenant_setting("theme").unwrap(),
        Some("casa".to_string())
    );
    let (page, _) = theme_page(addr, ALFA, &cookie).await;
    assert!(
        page.body.contains("escolha gravada no painel"),
        "{}",
        page.body
    );
    assert!(
        !page.body.contains("valor inicial do tenant.toml"),
        "{}",
        page.body
    );
}

// ---- tenant.toml: theme como valor inicial -------------------------------

fn temp_root(name: &str) -> PathBuf {
    static CONTADOR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = CONTADOR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("trama-temas-{}-{}-{}", name, std::process::id(), n));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_tenant(root: &std::path::Path, domain: &str, extra_toml: &str) {
    let dir = root.join(domain);
    std::fs::create_dir_all(dir.join("media")).unwrap();
    std::fs::create_dir_all(dir.join("secrets")).unwrap();
    std::fs::write(
        dir.join("tenant.toml"),
        format!("handle = \"casa\"\n{extra_toml}"),
    )
    .unwrap();
    let store = SqliteStore::open(dir.join("trama.db")).unwrap();
    drop(store);
}

#[tokio::test]
async fn painel_oferece_mare_e_mata_e_a_escolha_renderiza_a_pele() {
    // Ciclo B do #117: a galeria do painel lista os três temas
    // da fase 1, e escolher a Maré veste a home pública do
    // tenant com a folha dela (SPEC-039).
    let store = store_with_password("lumen", "lumen.pink");
    let probe = store.clone();
    let addr = serve_single(store).await;
    let cookie = login(addr, "lumen.pink").await;

    let (page, csrf) = theme_page(addr, "lumen.pink", &cookie).await;
    for nome in ["Da casa", "Maré", "Mata"] {
        assert!(
            page.body.contains(nome),
            "galeria sem {nome}: {}",
            page.body
        );
    }
    // As amostras trazem as cores dos temas novos nas variantes.
    assert!(page.body.contains("background: #081826"), "{}", page.body);
    assert!(page.body.contains("background: #0b1a10"), "{}", page.body);

    let result = request(
        addr,
        "lumen.pink",
        "POST",
        "/admin/theme",
        Some(&cookie),
        Some(&form_body(&[("csrf", &csrf), ("theme", "mare")])),
    )
    .await;
    assert_eq!(result.status, 303, "{}", result.body);
    assert_eq!(
        probe.tenant_setting("theme").unwrap(),
        Some("mare".to_string())
    );

    // O rádio vigente passa a ser o da Maré, e a home pública
    // sai com a folha dela: coluna de 40rem, azul abissal na
    // variante escura e a serifa da leitura longa.
    let (page, _) = theme_page(addr, "lumen.pink", &cookie).await;
    assert!(
        page.body.contains("value=\"mare\" checked"),
        "{}",
        page.body
    );
    let home = request(addr, "lumen.pink", "GET", "/", None, None).await;
    assert_eq!(home.status, 200, "{}", home.body);
    assert!(home.body.contains("--trama-width: 40rem"), "{}", home.body);
    assert!(home.body.contains("#081826"), "{}", home.body);
    assert!(home.body.contains("Georgia"), "{}", home.body);
}

#[test]
fn tenant_toml_aceita_theme_da_galeria_e_recusa_desconhecido() {
    let root = temp_root("toml-tema");
    make_tenant(&root, "alfa.example", "theme = \"casa\"\n");
    let tenants = discover_tenants(&root).unwrap();
    assert_eq!(tenants[0].config().theme.as_deref(), Some("casa"));
    let _ = std::fs::remove_dir_all(&root);

    // Id fora da galeria é erro nomeado na descoberta (fail-fast).
    let root = temp_root("toml-tema-ruim");
    make_tenant(&root, "alfa.example", "theme = \"nao-existe\"\n");
    let erro = discover_tenants(&root).unwrap_err().to_string();
    assert!(erro.contains("nao-existe"), "{erro}");
    let _ = std::fs::remove_dir_all(&root);
}
