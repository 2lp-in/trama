//! Galeria de temas (ticket #117, SPEC-039): registro embutido,
//! tema da casa como padrão, folha de variáveis com variantes
//! clara/escura e o HTML idêntico entre temas (R1) — só a pele
//! muda, a estrutura microformats2 é uma só.

use trama_adapter_indieweb::{
    default_theme, gallery, render_entry_page_with_theme, render_home, render_home_with_theme,
    resolve_theme, theme_by_id, JoajuRenderer, OperatorProfile, Theme,
};
use trama_core::{EntryType, InteractionContext, UniversalEntry, Visibility};

fn profile() -> OperatorProfile {
    OperatorProfile {
        handle: "lumen".into(),
        display_name: Some("Lumen".into()),
        summary: Some("Professora e desenvolvedora.".into()),
        avatar_url: None,
        base_url: "https://lumen.pink".into(),
        rel_me: vec![],
        email: None,
        license: trama_adapter_indieweb::License::default(),
    }
}

fn entry(slug: &str) -> UniversalEntry {
    UniversalEntry {
        id: format!("id-{slug}"),
        slug: slug.into(),
        canonical_url: format!("https://lumen.pink/notes/{slug}"),
        entry_type: EntryType::Note,
        visibility: Visibility::Public,
        published_at: "2026-12-28T12:00:00Z".into(),
        updated_at: None,
        language: "pt-BR".into(),
        title: None,
        summary: None,
        body_markdown: "Olá, **mundo**.".into(),
        tags: vec!["trama".into()],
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

/// Um tema de mentira, só de variáveis: prova que o mecanismo
/// aceita a próxima entrada da galeria sem tocar na estrutura.
const TEMA_PROVA: Theme = Theme {
    id: "prova",
    name: "Prova",
    description: "Tema sintético dos testes do mecanismo.",
    light: &[
        ("--trama-bg", "#fefefe"),
        ("--trama-fg", "#101010"),
        ("--trama-link", "#0055aa"),
        ("--trama-width", "38rem"),
    ],
    dark: &[
        ("--trama-bg", "#050505"),
        ("--trama-fg", "#f0f0f0"),
        ("--trama-link", "#99ccff"),
    ],
    extra_css: "",
};

/// A página sem o bloco da folha: é a estrutura que o R1 manda
/// ser idêntica entre temas.
fn sem_folha(html: &str) -> String {
    let inicio = html.find("<style>").expect("página tem <style>");
    let fim = html.find("</style>").expect("página fecha </style>") + "</style>".len();
    format!("{}{}", &html[..inicio], &html[fim..])
}

#[test]
fn registro_tem_o_da_casa_como_padrao_e_ids_unicos() {
    let galeria = gallery();
    assert!(!galeria.is_empty(), "a galeria nasce com o tema da casa");
    let mut ids: Vec<&str> = galeria.iter().map(|tema| tema.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), galeria.len(), "ids de tema são únicos");

    let casa = default_theme();
    assert_eq!(casa.id, "casa");
    assert_eq!(theme_by_id("casa"), Some(casa));
    assert_eq!(theme_by_id("nao-existe"), None);
    // Resolução: sem escolha, com a escolha da casa e com id
    // desconhecido, o vigente é o da casa (SPEC-039).
    assert_eq!(resolve_theme(None), casa);
    assert_eq!(resolve_theme(Some("casa")), casa);
    assert_eq!(resolve_theme(Some("nao-existe")), casa);
}

#[test]
fn folha_da_casa_preserva_o_visual_da_spec_029_nas_duas_variantes() {
    let css = default_theme().css();
    // Variante clara em :root, escura no media query de quem visita.
    assert!(css.contains(":root {"), "{css}");
    assert!(css.contains("@media (prefers-color-scheme: dark)"), "{css}");
    // O visual da SPEC-029, agora como variáveis do tema.
    for trecho in [
        "--trama-width: 42rem",
        "--trama-line-height: 1.6",
        "system-ui",
        "#16181d",
        "#e8e8e8",
        "#8ab4f8",
    ] {
        assert!(css.contains(trecho), "faltou {trecho}: {css}");
    }
    // A estrutura lê as variáveis; foco visível é da estrutura (R2).
    assert!(css.contains("max-width: var(--trama-width)"), "{css}");
    assert!(css.contains(":focus-visible"), "{css}");
    // Zero chamadas externas na folha.
    for proibido in ["@import", "url(", "http://", "https://"] {
        assert!(!css.contains(proibido), "folha com {proibido}: {css}");
    }
}

#[test]
fn html_e_identico_entre_temas_so_a_folha_muda() {
    let casa = default_theme();
    let entradas = [(entry("ola"), vec![])];

    let home_casa = render_home_with_theme(&profile(), &entradas, &JoajuRenderer, casa);
    let home_prova = render_home_with_theme(&profile(), &entradas, &JoajuRenderer, &TEMA_PROVA);
    assert_ne!(home_casa, home_prova, "a pele muda com o tema");
    assert_eq!(
        sem_folha(&home_casa),
        sem_folha(&home_prova),
        "a estrutura da home é idêntica entre temas (R1)"
    );

    let pagina_casa =
        render_entry_page_with_theme(&profile(), &entry("ola"), &[], &[], &JoajuRenderer, casa)
            .unwrap();
    let pagina_prova = render_entry_page_with_theme(
        &profile(),
        &entry("ola"),
        &[],
        &[],
        &JoajuRenderer,
        &TEMA_PROVA,
    )
    .unwrap();
    assert_eq!(
        sem_folha(&pagina_casa),
        sem_folha(&pagina_prova),
        "a estrutura da página de entrada é idêntica entre temas (R1)"
    );
    // As classes mf2 seguem lá nos dois temas.
    for html in [&pagina_casa, &pagina_prova] {
        assert!(html.contains("class=\"h-entry entry--"), "{html}");
        assert!(html.contains("e-content"), "{html}");
    }
}

#[test]
fn renderizar_sem_tema_declarado_e_renderizar_o_da_casa() {
    let entradas = [(entry("ola"), vec![])];
    let padrao = render_home(&profile(), &entradas, &JoajuRenderer);
    let casa = render_home_with_theme(&profile(), &entradas, &JoajuRenderer, default_theme());
    assert_eq!(padrao, casa);
}

#[test]
fn galeria_da_fase_1_tem_casa_mare_e_mata_nesta_ordem() {
    // Decisão 6 do #108 + SPEC-039 (ciclo B), o #128 e o
    // #139: a galeria lista casa, Maré, Mata, Caderno e
    // Diário, nesta ordem.
    let ids: Vec<&str> = gallery().iter().map(|tema| tema.id).collect();
    assert_eq!(ids, ["casa", "mare", "mata", "caderno", "diario"]);
    let mare = theme_by_id("mare").expect("a galeria tem o tema Maré");
    let mata = theme_by_id("mata").expect("a galeria tem o tema Mata");
    let caderno = theme_by_id("caderno").expect("a galeria tem o tema Caderno");
    let diario = theme_by_id("diario").expect("a galeria tem o tema Diário");
    assert_eq!(mare.name, "Maré");
    assert_eq!(mata.name, "Mata");
    assert_eq!(caderno.name, "Caderno");
    assert_eq!(diario.name, "Diário");
    assert_eq!(resolve_theme(Some("mare")), mare);
    assert_eq!(resolve_theme(Some("mata")), mata);
    assert_eq!(resolve_theme(Some("caderno")), caderno);
    assert_eq!(resolve_theme(Some("diario")), diario);
}

#[test]
fn caderno_tem_as_paletas_e_metricas_da_spec_039() {
    let caderno = theme_by_id("caderno").unwrap();
    // Serifa de livro, só do sistema; nenhuma fonte externa.
    let fonte = efetiva(caderno, false, "--trama-font").unwrap();
    assert!(fonte.contains("Iowan Old Style"), "{fonte}");
    assert!(fonte.contains("Palatino"), "{fonte}");
    assert!(fonte.contains("serif"), "{fonte}");
    // A coluna de livro e a entrelinha mais generosa da galeria.
    assert_eq!(efetiva(caderno, false, "--trama-width"), Some("38rem"));
    assert_eq!(efetiva(caderno, false, "--trama-line-height"), Some("1.8"));
    // Papel branco de verdade, tinta preta, um acento só: o
    // carmim de editor, que é a cor do link.
    assert_eq!(efetiva(caderno, false, "--trama-bg"), Some("#ffffff"));
    assert_eq!(efetiva(caderno, false, "--trama-fg"), Some("#16130e"));
    assert_eq!(efetiva(caderno, false, "--trama-link"), Some("#7f1d1d"));
    // Papel escuro com tinta clara; o mesmo carmim, aclarado
    // pelo contraste (SPEC-039).
    assert_eq!(efetiva(caderno, true, "--trama-bg"), Some("#171512"));
    assert_eq!(efetiva(caderno, true, "--trama-fg"), Some("#ede8dc"));
    assert_eq!(efetiva(caderno, true, "--trama-link"), Some("#e39a87"));
    // Versalete nos títulos e fio fino entre posts: as duas
    // variáveis novas do modelo, só dele na galeria.
    assert_eq!(
        efetiva(caderno, false, "--trama-heading-caps"),
        Some("small-caps")
    );
    assert_eq!(efetiva(caderno, false, "--trama-rule"), Some("#d9d2c2"));
    assert_eq!(efetiva(caderno, true, "--trama-rule"), Some("#3d382f"));
    for tema in gallery() {
        if tema.id != "caderno" {
            assert_eq!(
                tema.variable(false, "--trama-heading-caps"),
                None,
                "{} não declara versalete: vale o fallback normal",
                tema.id
            );
        }
    }
    // A folha estrutural lê as variáveis novas com fallback.
    let css = caderno.css();
    assert!(
        css.contains("font-variant-caps: var(--trama-heading-caps, normal)"),
        "{css}"
    );
    assert!(
        css.contains("border-top: 1px solid var(--trama-rule, transparent)"),
        "{css}"
    );
    // Zero chamadas externas na folha.
    for proibido in ["@import", "url(", "http://", "https://"] {
        assert!(!css.contains(proibido), "folha com {proibido}: {css}");
    }
}

/// O valor vigente de uma variável numa variante: a escura
/// herda da clara o que não redefine (como o CSS faz).
fn efetiva(tema: &Theme, dark: bool, nome: &str) -> Option<&'static str> {
    tema.variable(dark, nome)
        .or_else(|| tema.variable(false, nome))
}

#[test]
fn mare_e_mata_tem_as_paletas_e_metricas_da_spec_039() {
    let mare = theme_by_id("mare").unwrap();
    // Serifa do sistema pra leitura longa; nenhuma fonte externa.
    let fonte_mare = efetiva(mare, false, "--trama-font").unwrap();
    assert!(fonte_mare.contains("Georgia"), "{fonte_mare}");
    assert!(fonte_mare.contains("serif"), "{fonte_mare}");
    assert_eq!(efetiva(mare, false, "--trama-width"), Some("40rem"));
    assert_eq!(efetiva(mare, false, "--trama-line-height"), Some("1.75"));
    // Azuis profundos; o acento quente é a cor do link.
    assert_eq!(efetiva(mare, false, "--trama-bg"), Some("#edf3f6"));
    assert_eq!(efetiva(mare, false, "--trama-fg"), Some("#0e2a3f"));
    assert_eq!(efetiva(mare, false, "--trama-link"), Some("#9c4400"));
    assert_eq!(efetiva(mare, true, "--trama-bg"), Some("#081826"));
    assert_eq!(efetiva(mare, true, "--trama-fg"), Some("#d9e8f2"));
    assert_eq!(efetiva(mare, true, "--trama-link"), Some("#ffb35c"));

    let mata = theme_by_id("mata").unwrap();
    let fonte_mata = efetiva(mata, false, "--trama-font").unwrap();
    assert!(fonte_mata.contains("system-ui"), "{fonte_mata}");
    assert_eq!(efetiva(mata, false, "--trama-width"), Some("44rem"));
    assert_eq!(efetiva(mata, false, "--trama-line-height"), Some("1.65"));
    // Os verdes da mata, nas duas variantes.
    assert_eq!(efetiva(mata, false, "--trama-bg"), Some("#f2f6ee"));
    assert_eq!(efetiva(mata, false, "--trama-fg"), Some("#1c3320"));
    assert_eq!(efetiva(mata, false, "--trama-link"), Some("#0f5a2a"));
    assert_eq!(efetiva(mata, true, "--trama-bg"), Some("#0b1a10"));
    assert_eq!(efetiva(mata, true, "--trama-fg"), Some("#dcede2"));
    assert_eq!(efetiva(mata, true, "--trama-link"), Some("#93d99a"));

    // Nenhum dos dois chama recurso externo na folha.
    for tema in [mare, mata] {
        let css = tema.css();
        for proibido in ["@import", "url(", "http://", "https://"] {
            assert!(!css.contains(proibido), "folha com {proibido}: {css}");
        }
    }
}

/// Luminância relativa WCAG 2.x de uma cor `#rrggbb`.
fn luminancia(hex: &str) -> Option<f64> {
    let hex = hex.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let canal = |i: usize| -> Option<f64> {
        let v = u8::from_str_radix(&hex[i..i + 2], 16).ok()? as f64 / 255.0;
        Some(if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        })
    };
    Some(0.2126 * canal(0)? + 0.7152 * canal(2)? + 0.0722 * canal(4)?)
}

fn razao_contraste(a: &str, b: &str) -> Option<f64> {
    let (la, lb) = (luminancia(a)?, luminancia(b)?);
    let (maior, menor) = if la >= lb { (la, lb) } else { (lb, la) };
    Some((maior + 0.05) / (menor + 0.05))
}

/// A cor do texto a 75% de opacidade sobre o fundo — o caso do
/// rodapé `.syndication` (0.875em, `opacity: 0.75` na folha
/// estrutural), que também é texto e também deve o AA.
fn mistura(fg: &str, bg: &str) -> Option<String> {
    let parse = |h: &str| -> Option<[u8; 3]> {
        let h = h.strip_prefix('#')?;
        Some([
            u8::from_str_radix(&h[0..2], 16).ok()?,
            u8::from_str_radix(&h[2..4], 16).ok()?,
            u8::from_str_radix(&h[4..6], 16).ok()?,
        ])
    };
    let (f, b) = (parse(fg)?, parse(bg)?);
    let m: Vec<u8> = (0..3)
        .map(|i| (0.75 * f64::from(f[i]) + 0.25 * f64::from(b[i])).round() as u8)
        .collect();
    Some(format!("#{:02x}{:02x}{:02x}", m[0], m[1], m[2]))
}

#[test]
fn contraste_aa_nas_duas_variantes_de_todo_tema_com_cores_hex() {
    // R2 do #108 como aceite mensurável: pra cada tema da
    // galeria e cada variante cujas cores são hex (a clara da
    // casa usa cores de sistema do navegador e não entra na
    // conta — comportamento da SPEC-029), texto, link e a
    // mistura da sindicação passam de 4.5 sobre o fundo.
    let mut medidas = 0;
    for tema in gallery() {
        for dark in [false, true] {
            let (bg, fg, link) = (
                efetiva(tema, dark, "--trama-bg"),
                efetiva(tema, dark, "--trama-fg"),
                efetiva(tema, dark, "--trama-link"),
            );
            let (Some(bg), Some(fg), Some(link)) = (bg, fg, link) else {
                continue;
            };
            let (Some(r_texto), Some(r_link)) =
                (razao_contraste(fg, bg), razao_contraste(link, bg))
            else {
                continue;
            };
            medidas += 1;
            let variante = if dark { "escura" } else { "clara" };
            assert!(
                r_texto >= 4.5,
                "{} {variante}: texto/fundo = {r_texto:.2} < 4.5",
                tema.id
            );
            assert!(
                r_link >= 4.5,
                "{} {variante}: link/fundo = {r_link:.2} < 4.5",
                tema.id
            );
            let sind = mistura(fg, bg).expect("cores hex misturam");
            let r_sind = razao_contraste(&sind, bg).unwrap();
            assert!(
                r_sind >= 4.5,
                "{} {variante}: sindicação/fundo = {r_sind:.2} < 4.5",
                tema.id
            );
        }
    }
    // A conta não pode passar em silêncio: casa escura, Maré,
    // Mata, Caderno e Diário (#139) nas duas variantes são
    // hex e entram — 9 medições.
    assert_eq!(medidas, 9, "variantes hex medidas: {medidas}");
}

#[test]
fn html_identico_entre_casa_mare_e_mata() {
    // R1 com os temas de verdade da galeria: home e página de
    // entrada com a mesma estrutura nos três temas.
    let entradas = [(entry("ola"), vec![])];
    let casa = theme_by_id("casa").unwrap();
    let home_casa = render_home_with_theme(&profile(), &entradas, &JoajuRenderer, casa);
    let pagina_casa =
        render_entry_page_with_theme(&profile(), &entry("ola"), &[], &[], &JoajuRenderer, casa)
            .unwrap();
    for id in ["mare", "mata", "caderno"] {
        let tema = theme_by_id(id).unwrap();
        let home = render_home_with_theme(&profile(), &entradas, &JoajuRenderer, tema);
        assert_ne!(home, home_casa, "a pele do {id} muda a folha");
        assert_eq!(
            sem_folha(&home),
            sem_folha(&home_casa),
            "a estrutura da home é idêntica no tema {id} (R1)"
        );
        let pagina =
            render_entry_page_with_theme(&profile(), &entry("ola"), &[], &[], &JoajuRenderer, tema)
                .unwrap();
        assert_eq!(
            sem_folha(&pagina),
            sem_folha(&pagina_casa),
            "a estrutura da página é idêntica no tema {id} (R1)"
        );
        assert!(pagina.contains("class=\"h-entry entry--"), "{pagina}");
    }
}

#[test]
fn variavel_do_tema_le_a_variante_pedida_e_so_ela() {
    // Theme::variable é a leitura que o painel usa pras
    // amostras de cor: variante clara e escura são conjuntos
    // distintos, e variável fora do conjunto é None.
    let casa = default_theme();
    assert_eq!(casa.variable(false, "--trama-bg"), Some("Canvas"));
    assert_eq!(casa.variable(true, "--trama-bg"), Some("#16181d"));
    assert_eq!(casa.variable(false, "--trama-width"), Some("42rem"));
    // A escura não redefine largura: quem lê a escura não a acha
    // lá (a herança pra clara é de quem consome, como no painel).
    assert_eq!(casa.variable(true, "--trama-width"), None);
    assert_eq!(casa.variable(false, "--nao-existe"), None);
}

#[test]
fn todo_tema_define_o_separador_de_entradas_nas_duas_variantes() {
    // #127 (SPEC-039): a separacao entre posts da lista le a
    // variavel --trama-separator do tema — regra completa da
    // linha (largura, estilo e cor) — definida na variante
    // clara e na escura de cada tema da galeria. Tema sem a
    // variavel numa variante deixaria a lista sem fronteira
    // justamente naquela variante.
    for tema in gallery() {
        for dark in [false, true] {
            let variante = if dark { "escura" } else { "clara" };
            let valor = tema.variable(dark, "--trama-separator").unwrap_or_else(|| {
                panic!("{} {variante}: --trama-separator nao definida", tema.id)
            });
            assert!(
                valor.contains("px solid"),
                "{} {variante}: separador deve ser regra completa (largura + solid + cor): {valor}",
                tema.id
            );
            assert!(
                valor.contains('#'),
                "{} {variante}: separador deve trazer a cor do tema: {valor}",
                tema.id
            );
        }
        // A folha emitida carrega a variavel nas duas variantes:
        // uma ocorrencia em :root e outra no bloco escuro.
        let css = tema.css();
        assert_eq!(
            css.matches("--trama-separator:").count(),
            2,
            "{}: a folha deve definir --trama-separator na clara e na escura: {css}",
            tema.id
        );
    }
}

#[test]
fn home_com_tres_entradas_separa_posts_pela_folha_estrutural() {
    // #127 (SPEC-039): a fronteira entre posts mora na folha
    // estrutural compartilhada — regra do irmao adjacente no
    // h-feed, com border-top pela variavel do tema (com o
    // fallback que garante a separacao mesmo sem a variavel)
    // e respiro por padding. Vale pra todo tema da galeria,
    // porque a regra e uma so.
    let entradas = [
        (entry("um"), vec![]),
        (entry("dois"), vec![]),
        (entry("tres"), vec![]),
    ];
    for tema in gallery() {
        let html = render_home_with_theme(&profile(), &entradas, &JoajuRenderer, tema);
        assert_eq!(
            html.matches("<article class=\"h-entry").count(),
            3,
            "{}: a home de prova tem 3 entradas: {html}",
            tema.id
        );
        for trecho in [
            ".h-feed .h-entry + .h-entry",
            "border-top: var(--trama-separator, 1px solid var(--trama-fg))",
            "padding-top: var(--trama-block-gap)",
        ] {
            assert!(
                html.contains(trecho),
                "{}: faltou {trecho} na folha da home: {html}",
                tema.id
            );
        }
    }
    // O tema sintetico, que nao define --trama-separator, tambem
    // carrega a regra estrutural com o fallback: a separacao
    // existe mesmo quando o tema nao da a aparencia dela.
    let html = render_home_with_theme(&profile(), &entradas, &JoajuRenderer, &TEMA_PROVA);
    assert!(
        html.contains(".h-feed .h-entry + .h-entry"),
        "tema sem variavel tambem separa pelo fallback: {html}"
    );
    assert!(
        html.contains("border-top: var(--trama-separator, 1px solid var(--trama-fg))"),
        "regra estrutural com fallback presente: {html}"
    );
}

#[test]
fn diario_tem_as_paletas_e_metricas_da_spec_039() {
    // #139 (SPEC-039): o blog clássico — pilha sans da era,
    // coluna de 40rem, entrelinha 1.7 e o azul clássico de
    // link na clara; fundo escuro azulado e link aclarado na
    // escura. Paletas medidas na SPEC (AA nas duas variantes,
    // conferido também pelo teste de contraste da galeria).
    let diario = theme_by_id("diario").unwrap();
    let fonte = efetiva(diario, false, "--trama-font").unwrap();
    assert!(fonte.contains("Lucida Grande"), "{fonte}");
    assert!(fonte.contains("Verdana"), "{fonte}");
    assert!(fonte.contains("sans-serif"), "{fonte}");
    assert_eq!(efetiva(diario, false, "--trama-width"), Some("40rem"));
    assert_eq!(efetiva(diario, false, "--trama-line-height"), Some("1.7"));
    assert_eq!(efetiva(diario, false, "--trama-bg"), Some("#fcfcfa"));
    assert_eq!(efetiva(diario, false, "--trama-fg"), Some("#191919"));
    assert_eq!(efetiva(diario, false, "--trama-link"), Some("#21759b"));
    assert_eq!(efetiva(diario, true, "--trama-bg"), Some("#0f141a"));
    assert_eq!(efetiva(diario, true, "--trama-fg"), Some("#e8ebee"));
    assert_eq!(efetiva(diario, true, "--trama-link"), Some("#7fb6d9"));
    assert_eq!(
        efetiva(diario, false, "--trama-separator"),
        Some("1px solid #c9cfd6")
    );
    assert_eq!(
        efetiva(diario, true, "--trama-separator"),
        Some("1px solid #33424f")
    );
    // Zero chamadas externas na folha.
    let css = diario.css();
    for proibido in ["@import", "url(", "http://", "https://"] {
        assert!(!css.contains(proibido), "folha com {proibido}: {css}");
    }
}

#[test]
fn diario_fala_por_tipo_e_os_outros_temas_nao() {
    // #139: o tratamento por tipo mora nas regras próprias do
    // Diário — a folha dele mira as classes da base
    // (entry--article/photo/like…, reply-context). Os temas
    // anteriores não ganham nenhuma regra por tipo: a folha
    // deles segue sem "entry--", e a apresentação de hoje não
    // muda.
    let css = theme_by_id("diario").unwrap().css();
    for seletor in [
        ".entry--article",
        ".entry--note",
        ".entry--photo",
        ".entry--like",
        ".entry--repost",
        ".entry--bookmark",
        ".reply-context",
    ] {
        assert!(
            css.contains(seletor),
            "faltou {seletor} nas regras do Diário: {css}"
        );
    }
    for id in ["casa", "mare", "mata", "caderno"] {
        let folha = theme_by_id(id).unwrap().css();
        assert!(
            !folha.contains("entry--"),
            "{id} não pode ganhar regra por tipo: {folha}"
        );
        assert!(
            !folha.contains("reply-context"),
            "{id} não pode ganhar regra do bloco de contexto: {folha}"
        );
    }
}

// ---------------------------------------------------------------------
// #141 (SPEC-040): o cabeçalho e o rodapé ricos moram na base —
// a folha estrutural compartilhada traz o layout do h-card e
// todo tema da galeria serve a mesma estrutura nova.

#[test]
fn folha_estrutural_de_todo_tema_traz_o_layout_do_h_card_rico() {
    for theme in gallery() {
        let css = theme.css();
        for seletor in [".h-card-identity", ".h-card-links"] {
            assert!(
                css.contains(seletor),
                "faltou {seletor} na folha do tema {}: {css}",
                theme.id
            );
        }
    }
}

#[test]
fn cabecalho_rico_aparece_igual_no_diario_e_no_caderno() {
    // A estrutura rica é da base: dois temas distantes servem
    // o mesmo h-card completo — foto na identidade, link
    // rotulado, e-mail u-email e a licença no rodapé.
    let mut completo = profile();
    completo.display_name = Some("Blau".into());
    completo.handle = "blau".into();
    completo.base_url = "https://blau.2lp.in".into();
    completo.avatar_url = Some("https://blau.2lp.in/avatar.png".into());
    completo.rel_me = vec![trama_adapter_indieweb::RelMeLink {
        label: "Site principal".into(),
        url: "https://lumen.pink".into(),
    }];
    completo.email = Some("hi@lumen.pink".into());
    for id in ["diario", "caderno"] {
        let theme = theme_by_id(id).unwrap();
        let home = render_home_with_theme(&completo, &[], &JoajuRenderer, theme);
        for trecho in [
            "<div class=\"h-card-identity\">",
            "<a rel=\"me\" href=\"https://lumen.pink\">Site principal</a>",
            "<a class=\"u-email\" rel=\"me\" href=\"mailto:hi@lumen.pink\">hi@lumen.pink</a>",
            "<a rel=\"license\" href=\"https://creativecommons.org/licenses/by-sa/4.0/\">CC BY-SA 4.0</a>",
        ] {
            assert!(home.contains(trecho), "tema {id}: faltou {trecho}: {home}");
        }
    }
}
