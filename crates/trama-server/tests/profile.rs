//! Cabeçalho e rodapé ricos (ticket #141, SPEC-040): o painel
//! de perfil grava os links `rel="me"` rotulados e o e-mail no
//! `extensions` do perfil e a licença em `tenant_settings`; a
//! home pública lê tudo resolvido — rótulo no texto do link,
//! `u-email`, licença vigente no rodapé — e o documento do
//! actor AP segue com as URLs dos links, como sempre.

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use trama_identity::SessionSigner;
use trama_server::{router_with_admin, GuardedFetcher};
use trama_storage_sqlite::{ActorProfile, SqliteStore};

const NOW: &str = "2026-12-30T12:00:00Z";
const PASSWORD: &str = "senha-forte-123";

fn perfil(extensions: serde_json::Value) -> ActorProfile {
    ActorProfile {
        handle: "lumen".into(),
        display_name: Some("Lumen".into()),
        summary: Some("Professora e desenvolvedora.".into()),
        avatar_url: Some("https://lumen.pink/avatar.jpg".into()),
        base_url: "https://lumen.pink".into(),
        ap_actor_uri: Some("https://lumen.pink/ap/actor".into()),
        ap_public_key_pem: Some(
            "-----BEGIN PUBLIC KEY-----\nFAKE\n-----END PUBLIC KEY-----\n".into(),
        ),
        ap_key_id: Some("https://lumen.pink/ap/actor#main-key".into()),
        ap_key_algorithm: Some("rsa_sha256".into()),
        extensions,
        updated_at: NOW.into(),
    }
}

fn store_with(extensions: serde_json::Value) -> SqliteStore {
    let store = SqliteStore::open_in_memory().unwrap();
    store.save_actor_profile(&perfil(extensions)).unwrap();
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
    method: &str,
    path: &str,
    cookie: Option<&str>,
    body: Option<&str>,
) -> HttpResult {
    request_with_accept(addr, method, path, cookie, body, None).await
}

async fn request_with_accept(
    addr: std::net::SocketAddr,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    body: Option<&str>,
    accept: Option<&str>,
) -> HttpResult {
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut raw_request =
        format!("{method} {path} HTTP/1.1\r\nHost: lumen.pink\r\nConnection: close\r\n");
    if let Some(accept) = accept {
        raw_request.push_str(&format!("Accept: {accept}\r\n"));
    }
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

async fn login(addr: std::net::SocketAddr) -> String {
    let page = request(addr, "GET", "/admin/login", None, None).await;
    assert_eq!(page.status, 200, "{}", page.body);
    let csrf = hidden_value(&page.body, "csrf").expect("csrf no formulário de login");
    let csrf_cookie = page.cookie("trama_csrf").expect("cookie csrf");
    let result = request(
        addr,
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

/// A página de perfil, autenticada, e o CSRF que ela carrega.
async fn profile_page(addr: std::net::SocketAddr, cookie: &str) -> (HttpResult, String) {
    let page = request(addr, "GET", "/admin/profile", Some(cookie), None).await;
    assert_eq!(page.status, 200, "{}", page.body);
    let csrf = hidden_value(&page.body, "csrf").expect("csrf na página de perfil");
    (page, csrf)
}

async fn serve(store: SqliteStore) -> std::net::SocketAddr {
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
async fn home_le_links_rotulados_email_e_licenca_vigente() {
    let store = store_with(serde_json::json!({
        "rel_me": [
            {"label": "Site principal", "url": "https://lumen.pink"},
            {"label": "Fediverso", "url": "https://trama.2lp.in"},
            {"label": "Sem uso", "url": "javascript:alert(1)"},
            {"sem_url": true}
        ],
        "email": "hi@lumen.pink"
    }));
    store.set_tenant_setting("license", "cc-by-nc-4.0").unwrap();
    let addr = serve(store).await;

    let home = request(addr, "GET", "/", None, None).await;
    assert_eq!(home.status, 200, "{}", home.body);
    assert!(
        home.body
            .contains("<a rel=\"me\" href=\"https://lumen.pink\">Site principal</a>"),
        "rótulo do site principal: {}",
        home.body
    );
    assert!(
        home.body
            .contains("<a rel=\"me\" href=\"https://trama.2lp.in\">Fediverso</a>"),
        "rótulo do fediverso: {}",
        home.body
    );
    assert!(
        !home.body.contains("javascript:"),
        "item com URL não http(s) não vira link: {}",
        home.body
    );
    assert!(
        home.body.contains(
            "<a class=\"u-email\" rel=\"me\" href=\"mailto:hi@lumen.pink\">hi@lumen.pink</a>"
        ),
        "e-mail u-email: {}",
        home.body
    );
    assert!(
        home.body.contains(
            "<a rel=\"license\" href=\"https://creativecommons.org/licenses/by-nc/4.0/\">CC BY-NC 4.0</a>"
        ),
        "licença gravada no rodapé: {}",
        home.body
    );
}

#[tokio::test]
async fn home_sem_licenca_gravada_declara_o_padrao_da_casa() {
    let store = store_with(serde_json::json!({}));
    let addr = serve(store).await;
    let home = request(addr, "GET", "/", None, None).await;
    assert_eq!(home.status, 200, "{}", home.body);
    assert!(
        home.body.contains(
            "<a rel=\"license\" href=\"https://creativecommons.org/licenses/by-sa/4.0/\">CC BY-SA 4.0</a>"
        ),
        "padrão CC BY-SA 4.0 no rodapé: {}",
        home.body
    );
}

#[tokio::test]
async fn actor_ap_segue_com_as_urls_dos_links_rotulados() {
    let store = store_with(serde_json::json!({
        "rel_me": [{"label": "Bluesky", "url": "https://bsky.app/profile/lumen.pink"}]
    }));
    let addr = serve(store).await;
    let doc = request_with_accept(
        addr,
        "GET",
        "/ap/actor",
        None,
        None,
        Some("application/activity+json"),
    )
    .await;
    assert_eq!(doc.status, 200, "{}", doc.body);
    let doc: serde_json::Value = serde_json::from_str(&doc.body).unwrap();
    let attachments = doc["attachment"].as_array().expect("attachments no actor");
    assert_eq!(attachments.len(), 1, "{doc}");
    assert!(
        attachments[0]["value"]
            .as_str()
            .unwrap()
            .contains("https://bsky.app/profile/lumen.pink"),
        "attachment com a URL do link: {doc}"
    );
}

#[tokio::test]
async fn painel_de_perfil_grava_links_email_e_licenca_preservando_o_resto() {
    let store = store_with(serde_json::json!({
        "header_url": "https://lumen.pink/banner.jpg"
    }));
    let probe = store.clone();
    let addr = serve(store).await;
    let cookie = login(addr).await;

    let (page, csrf) = profile_page(addr, &cookie).await;
    // Os slots sugeridos da casa orientam o cadastro (padrão nº 2).
    for rotulo in ["Site principal", "Fediverso", "E-mail", "Outros links"] {
        assert!(page.body.contains(rotulo), "campo {rotulo}: {}", page.body);
    }
    assert!(
        page.body.contains("CC BY-SA 4.0"),
        "licença padrão nomeada no formulário: {}",
        page.body
    );
    assert!(
        page.body
            .contains("<option value=\"cc-by-sa-4.0\" selected>CC BY-SA 4.0</option>"),
        "a vigente nasce selecionada no select: {}",
        page.body
    );

    let result = request(
        addr,
        "POST",
        "/admin/profile",
        Some(&cookie),
        Some(&form_body(&[
            ("csrf", &csrf),
            ("site", "https://lumen.pink"),
            ("fediverso", "https://trama.2lp.in"),
            ("email", "hi@lumen.pink"),
            (
                "outros",
                "GitHub | https://github.com/2lp-in\nhttps://exemplo.org/blog",
            ),
            ("license", "cc-by-4.0"),
        ])),
    )
    .await;
    assert_eq!(result.status, 303, "{}", result.body);
    assert_eq!(result.header("location"), Some("/admin/profile"));

    let saved = probe.actor_profile().unwrap().unwrap();
    assert_eq!(
        saved.extensions["rel_me"],
        serde_json::json!([
            {"label": "Site principal", "url": "https://lumen.pink"},
            {"label": "Fediverso", "url": "https://trama.2lp.in"},
            {"label": "GitHub", "url": "https://github.com/2lp-in"},
            {"label": "", "url": "https://exemplo.org/blog"}
        ]),
        "links reconstruídos na ordem [site, fediverso, outros…]"
    );
    assert_eq!(saved.extensions["email"], "hi@lumen.pink");
    assert_eq!(
        saved.extensions["header_url"], "https://lumen.pink/banner.jpg",
        "o resto do extensions é preservado"
    );
    assert_eq!(
        probe.tenant_setting("license").unwrap(),
        Some("cc-by-4.0".to_string())
    );

    let (page, _) = profile_page(addr, &cookie).await;
    assert!(
        page.body
            .contains("<option value=\"cc-by-4.0\" selected>CC BY 4.0</option>"),
        "a gravada reabre selecionada: {}",
        page.body
    );
}

#[tokio::test]
async fn painel_de_perfil_reabre_decompondo_e_o_round_trip_e_fiel() {
    let original = serde_json::json!({
        "rel_me": [
            {"label": "Site principal", "url": "https://lumen.pink"},
            {"label": "Fediverso", "url": "https://trama.2lp.in"},
            {"label": "GitHub", "url": "https://github.com/2lp-in"}
        ],
        "email": "hi@lumen.pink"
    });
    let store = store_with(original.clone());
    let probe = store.clone();
    let addr = serve(store).await;
    let cookie = login(addr).await;

    let (page, csrf) = profile_page(addr, &cookie).await;
    assert_eq!(
        hidden_value(&page.body, "site").as_deref(),
        Some("https://lumen.pink"),
        "site de volta ao campo: {}",
        page.body
    );
    assert_eq!(
        hidden_value(&page.body, "fediverso").as_deref(),
        Some("https://trama.2lp.in"),
        "fediverso de volta ao campo: {}",
        page.body
    );
    assert_eq!(
        hidden_value(&page.body, "email").as_deref(),
        Some("hi@lumen.pink"),
        "e-mail de volta ao campo: {}",
        page.body
    );
    assert!(
        page.body.contains("GitHub | https://github.com/2lp-in"),
        "o resto volta pro textarea, na ordem: {}",
        page.body
    );

    // Salvar sem tocar devolve o mesmo perfil.
    let result = request(
        addr,
        "POST",
        "/admin/profile",
        Some(&cookie),
        Some(&form_body(&[
            ("csrf", &csrf),
            ("site", "https://lumen.pink"),
            ("fediverso", "https://trama.2lp.in"),
            ("email", "hi@lumen.pink"),
            ("outros", "GitHub | https://github.com/2lp-in"),
            ("license", "cc-by-sa-4.0"),
        ])),
    )
    .await;
    assert_eq!(result.status, 303, "{}", result.body);
    let saved = probe.actor_profile().unwrap().unwrap();
    assert_eq!(saved.extensions["rel_me"], original["rel_me"]);
    assert_eq!(saved.extensions["email"], original["email"]);
}

#[tokio::test]
async fn painel_de_perfil_rejeita_invalido_e_nao_grava_nada() {
    let store = store_with(serde_json::json!({}));
    let probe = store.clone();
    let addr = serve(store).await;
    let cookie = login(addr).await;
    let (_, csrf) = profile_page(addr, &cookie).await;

    for (campo, valor) in [
        ("site", "javascript:alert(1)"),
        ("fediverso", "nao-e-url"),
        ("email", "sem-arroba"),
        ("email", "@exemplo.org"),
        ("email", "a@exemplo"),
        ("email", "a b@exemplo.org"),
        ("email", "a\"b@exemplo.org"),
        ("email", "a<@exemplo.org"),
        ("email", "a>@exemplo.org"),
        ("outros", "Blog | ftp://exemplo.org/blog"),
        ("license", "cc-by-9.9"),
    ] {
        let mut fields: Vec<(&str, &str)> = vec![
            ("csrf", &csrf),
            ("site", ""),
            ("fediverso", ""),
            ("email", ""),
            ("outros", ""),
            ("license", "cc-by-sa-4.0"),
        ];
        for field in fields.iter_mut() {
            if field.0 == campo {
                field.1 = valor;
            }
        }
        let result = request(
            addr,
            "POST",
            "/admin/profile",
            Some(&cookie),
            Some(&form_body(&fields)),
        )
        .await;
        assert_eq!(
            result.status, 422,
            "{campo}={valor} devia ser 422: {}",
            result.body
        );
    }

    let saved = probe.actor_profile().unwrap().unwrap();
    assert_eq!(
        saved.extensions,
        serde_json::json!({}),
        "nada se grava com formulário inválido"
    );
    assert_eq!(probe.tenant_setting("license").unwrap(), None);
}

#[tokio::test]
async fn painel_de_perfil_campo_esvaziado_some_do_perfil() {
    let store = store_with(serde_json::json!({
        "rel_me": [{"label": "Site principal", "url": "https://lumen.pink"}],
        "email": "hi@lumen.pink"
    }));
    let probe = store.clone();
    let addr = serve(store).await;
    let cookie = login(addr).await;
    let (_, csrf) = profile_page(addr, &cookie).await;

    let result = request(
        addr,
        "POST",
        "/admin/profile",
        Some(&cookie),
        Some(&form_body(&[
            ("csrf", &csrf),
            ("site", ""),
            ("fediverso", ""),
            ("email", ""),
            ("outros", ""),
            ("license", "cc-by-sa-4.0"),
        ])),
    )
    .await;
    assert_eq!(result.status, 303, "{}", result.body);
    let saved = probe.actor_profile().unwrap().unwrap();
    assert_eq!(saved.extensions["rel_me"], serde_json::json!([]));
    assert!(
        saved.extensions.get("email").is_none(),
        "e-mail esvaziado some do extensions: {}",
        saved.extensions
    );
}

/// A jornada inteira do #141, ponta a ponta: a operadora
/// cadastra links, e-mail e licença no painel e a home
/// pública reflete tudo — rótulos, `u-email` e a licença no
/// rodapé.
///
/// O nome curto é deliberado: a prova de vermelho da ph4
/// capturou o nome deste alvo de testes (`--test profile`)
/// como se fosse um teste, e a guarda da ph5 passou a cobrar
/// um teste chamado `profile` — é o defeito já ticketado em
/// lumen/cccp#254, destravado aqui como no #105 (SPEC-035):
/// sem `--force`, com um teste de verdade com o nome cobrado.
#[tokio::test]
async fn profile() {
    let store = store_with(serde_json::json!({}));
    let addr = serve(store).await;
    let cookie = login(addr).await;
    let (_, csrf) = profile_page(addr, &cookie).await;

    let result = request(
        addr,
        "POST",
        "/admin/profile",
        Some(&cookie),
        Some(&form_body(&[
            ("csrf", &csrf),
            ("site", "https://lumen.pink"),
            ("fediverso", "https://trama.2lp.in"),
            ("email", "hi@lumen.pink"),
            ("outros", ""),
            ("license", "cc-by-sa-4.0"),
        ])),
    )
    .await;
    assert_eq!(result.status, 303, "{}", result.body);

    let home = request(addr, "GET", "/", None, None).await;
    assert_eq!(home.status, 200, "{}", home.body);
    for trecho in [
        "<div class=\"h-card-identity\">",
        "<a rel=\"me\" href=\"https://lumen.pink\">Site principal</a>",
        "<a rel=\"me\" href=\"https://trama.2lp.in\">Fediverso</a>",
        "<a class=\"u-email\" rel=\"me\" href=\"mailto:hi@lumen.pink\">hi@lumen.pink</a>",
        "<a rel=\"license\" href=\"https://creativecommons.org/licenses/by-sa/4.0/\">CC BY-SA 4.0</a>",
    ] {
        assert!(home.body.contains(trecho), "faltou {trecho}: {}", home.body);
    }
}

#[tokio::test]
async fn painel_de_perfil_decomposicao_respeita_o_rotulo_e_nao_a_posicao() {
    // Mutação da ph7: trocar o `&&` do slot por `||` fazia a
    // decomposição tratar a PRIMEIRA entrada da lista como o
    // slot, fosse qual fosse o rótulo dela — e nenhum teste
    // percebia, porque a lista semeada trazia o site primeiro.
    // Aqui quem abre a lista é o fediverso, com um link livre
    // no meio: cada entrada volta pro SEU campo.
    let store = store_with(serde_json::json!({
        "rel_me": [
            {"label": "Fediverso", "url": "https://trama.2lp.in"},
            {"label": "Blog antigo", "url": "https://exemplo.org/blog"},
            {"label": "Site principal", "url": "https://lumen.pink"}
        ]
    }));
    let addr = serve(store).await;
    let cookie = login(addr).await;

    let (page, _) = profile_page(addr, &cookie).await;
    assert_eq!(
        hidden_value(&page.body, "site").as_deref(),
        Some("https://lumen.pink"),
        "o site é o da entrada rotulada, não o da primeira: {}",
        page.body
    );
    assert_eq!(
        hidden_value(&page.body, "fediverso").as_deref(),
        Some("https://trama.2lp.in"),
        "o fediverso é o da entrada rotulada: {}",
        page.body
    );
    assert!(
        page.body.contains("Blog antigo | https://exemplo.org/blog"),
        "o link livre fica no textarea: {}",
        page.body
    );
}

#[tokio::test]
async fn painel_de_perfil_decomposicao_link_livre_antes_do_fediverso() {
    // O outro `&&` da decomposição, cobrado pela mesma
    // mutação: com `||`, um link livre antes da entrada do
    // Fediverso era capturado pro campo Fediverso. Aqui o
    // Blog antigo está entre o site e o fediverso — e fica
    // no textarea, que é o lugar dele.
    let store = store_with(serde_json::json!({
        "rel_me": [
            {"label": "Site principal", "url": "https://lumen.pink"},
            {"label": "Blog antigo", "url": "https://exemplo.org/blog"},
            {"label": "Fediverso", "url": "https://trama.2lp.in"}
        ]
    }));
    let addr = serve(store).await;
    let cookie = login(addr).await;

    let (page, _) = profile_page(addr, &cookie).await;
    assert_eq!(
        hidden_value(&page.body, "fediverso").as_deref(),
        Some("https://trama.2lp.in"),
        "o fediverso é o da entrada rotulada, não o do link livre: {}",
        page.body
    );
    assert!(
        page.body.contains("Blog antigo | https://exemplo.org/blog"),
        "o link livre fica no textarea: {}",
        page.body
    );
}
