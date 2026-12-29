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
        assert!(html.contains("class=\"h-entry\""), "{html}");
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
