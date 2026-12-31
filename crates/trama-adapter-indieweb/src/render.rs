//! Renderização mf2 pura: entrada genérica → HTML, sem HTTP e sem banco.
//!
//! Quem chama (o servidor) busca perfil, entradas e reações no storage e
//! entrega aqui; este módulo só traduz. É o que mantém o objeto de post
//! independente de origem e destino.

use trama_core::{
    EntryType, MediaKind, Protocol, ReactionType, SyndicationRecord, SyndicationStatus,
    UniversalEntry, UniversalReaction, Visibility,
};

use crate::licenses::License;
use crate::markdown::{escape_attr, escape_text, safe_http_url, sanitize_html, MarkdownRenderer};

/// O site oficial do Trama, destino do link do colofão
/// ("Publicado com Trama", ticket #141, SPEC-040).
///
/// **PENDENTE:** o destino exato está em confirmação com a
/// Lumen; até lá vale este placeholder — o endereço da
/// instância de referência da casa. Confirmado o destino, a
/// troca é só desta linha: nenhum outro ponto do código
/// conhece a URL.
pub const TRAMA_OFFICIAL_URL: &str = "https://trama.2lp.in/";

/// Um link `rel="me"` da operadora: a URL e o rótulo que a
/// apresenta (ticket #141, SPEC-040). Rótulo vazio significa
/// "a própria URL é o texto" — quem resolve é a renderização.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RelMeLink {
    pub label: String,
    pub url: String,
}

/// Perfil público da operadora, como a página precisa dele. O servidor monta
/// isto a partir do `actor_profile` do storage e das configurações do
/// tenant: `rel_me` são as contas vinculadas em outras redes, `email` o
/// endereço público de contato e `license` a licença vigente do conteúdo
/// (já resolvida, com o padrão da casa aplicado por quem monta).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OperatorProfile {
    pub handle: String,
    pub display_name: Option<String>,
    pub summary: Option<String>,
    pub avatar_url: Option<String>,
    pub base_url: String,
    pub rel_me: Vec<RelMeLink>,
    pub email: Option<String>,
    pub license: License,
}

impl OperatorProfile {
    fn name(&self) -> &str {
        self.display_name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or(&self.handle)
    }

    fn home_url(&self) -> String {
        format!("{}/", self.base_url.trim_end_matches('/'))
    }
}

/// Coleção pública do tipo, primeiro segmento da rota canônica local.
pub fn entry_collection(entry_type: EntryType) -> &'static str {
    match entry_type {
        EntryType::Note => "notes",
        EntryType::Article => "articles",
        EntryType::Photo => "photos",
        EntryType::Audio => "audio",
        EntryType::Video => "videos",
        EntryType::Reply => "replies",
        EntryType::Like => "likes",
        EntryType::Repost => "reposts",
        EntryType::Bookmark => "bookmarks",
        EntryType::Review => "reviews",
        EntryType::Read => "reads",
        EntryType::Event => "events",
        EntryType::Rsvp => "rsvps",
        EntryType::Checkin => "checkins",
        EntryType::Listen => "listens",
        EntryType::Watch => "watches",
    }
}

/// Rota local da entrada: `/{colecao}/{slug}`.
pub fn entry_path(entry: &UniversalEntry) -> String {
    format!("/{}/{}", entry_collection(entry.entry_type), entry.slug)
}

/// A entrada tem página pública? `private` e `federated_only` não têm:
/// para o visitante elas não existem (404 limpo no servidor).
pub fn is_publicly_renderable(entry: &UniversalEntry) -> bool {
    matches!(entry.visibility, Visibility::Public | Visibility::Unlisted)
}

/// A entrada aparece em stream e feeds? Só `public`; `unlisted` é
/// acessível por link direto e nada mais.
pub fn is_listable(entry: &UniversalEntry) -> bool {
    entry.visibility == Visibility::Public
}

fn page_shell(
    profile: &OperatorProfile,
    title: &str,
    canonical: Option<&str>,
    body: &str,
    theme: &crate::themes::Theme,
) -> String {
    let canonical_tag = canonical
        .map(|url| format!("<link rel=\"canonical\" href=\"{}\">\n", escape_attr(url)))
        .unwrap_or_default();
    let base = profile.base_url.trim_end_matches('/');
    let authorization_endpoint = escape_attr(&crate::indieauth::authorization_endpoint_url(base));
    let token_endpoint = escape_attr(&crate::indieauth::token_endpoint_url(base));
    let micropub_endpoint = escape_attr(&crate::micropub::micropub_url(base));
    let footer = render_page_footer(profile);
    format!(
        "<!DOCTYPE html>\n<html lang=\"pt-BR\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{}</title>\n{canonical_tag}\
         <link rel=\"alternate\" type=\"application/atom+xml\" title=\"Atom\" href=\"{base}/feed.xml\">\n\
         <link rel=\"alternate\" type=\"application/feed+json\" title=\"JSON Feed\" href=\"{base}/feed.json\">\n\
         <link rel=\"webmention\" href=\"{base}/webmention\">\n\
         <link rel=\"authorization_endpoint\" href=\"{authorization_endpoint}\">\n\
         <link rel=\"token_endpoint\" href=\"{token_endpoint}\">\n\
         <link rel=\"micropub\" href=\"{micropub_endpoint}\">\n\
         <style>\n{theme_css}</style>\n\
         </head>\n<body>\n{body}{footer}</body>\n</html>\n",
        escape_text(title),
        theme_css = theme.css()
    )
}

/// Rodapé de página (SPEC-004 §6.2, #126): fecha toda página
/// pública montada no `page_shell`. É filho direto de `<body>`,
/// depois do `</main>` — por isso é o landmark `contentinfo` da
/// página, distinto do `<footer>` interno de cada `h-entry`
/// (dentro do `<article>`, escopo daquela entrada). Conteúdo do
/// tenant da página, na composição do padrão nº 3 do #141
/// (SPEC-040): nome e handle da operadora, links pros feeds
/// (os mesmos destinos do `rel="alternate"` do `<head>`), a
/// licença vigente do conteúdo e a linha de colofão — com o
/// "Trama" ligando pro site oficial. Sem classe mf2: não é
/// h-card nem h-entry.
fn render_page_footer(profile: &OperatorProfile) -> String {
    let base = profile.base_url.trim_end_matches('/');
    let license_line = match profile.license.url {
        Some(url) => format!(
            "Conteúdo sob <a rel=\"license\" href=\"{}\">{}</a>",
            escape_attr(url),
            escape_text(profile.license.name)
        ),
        None => format!(
            "© {} · {}",
            escape_text(profile.name()),
            escape_text(profile.license.name)
        ),
    };
    format!(
        "<footer class=\"page-footer\">\n\
         <p class=\"page-footer-operator\"><a href=\"{}\">{}</a> <span>@{}</span></p>\n\
         <nav class=\"page-footer-feeds\"><a href=\"{base}/feed.xml\">Atom</a> · \
         <a href=\"{base}/feed.json\">JSON Feed</a></nav>\n\
         <p class=\"page-footer-license\">{license_line}</p>\n\
         <p class=\"colophon\">Publicado com <a href=\"{}\">Trama</a></p>\n\
         </footer>\n",
        escape_attr(&profile.home_url()),
        escape_text(profile.name()),
        escape_text(&profile.handle),
        escape_attr(TRAMA_OFFICIAL_URL),
    )
}

/// Guarda de renderização de e-mail: o `extensions` do perfil
/// é editável à mão, então um endereço torto não vira link
/// quebrado — simplesmente não renderiza. A validação estrita
/// de escrita é no painel (SPEC-040).
fn renderable_email(address: &str) -> bool {
    let mut parts = address.split('@');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(local), Some(domain), None) => {
            !local.is_empty()
                && domain.contains('.')
                && !address
                    .chars()
                    .any(|c| c.is_whitespace() || c == '"' || c == '<' || c == '>')
        }
        _ => false,
    }
}

/// h-card da operadora (SPEC-040): a identidade pública da
/// casa. A linha de identidade traz a foto ao lado dos nomes
/// (o layout é da folha estrutural), a bio é o `summary`
/// inteiro e as outras casas dela vêm rotuladas — links
/// `rel="me"` com o rótulo como texto e o e-mail como
/// `u-email`. O que o perfil não tem não vira buraco: foto,
/// bio, links e e-mail só nascem com conteúdo.
fn render_h_card(profile: &OperatorProfile) -> String {
    let mut out = String::from("<section class=\"h-card\">\n<div class=\"h-card-identity\">\n");
    if let Some(avatar) = profile.avatar_url.as_deref().and_then(safe_http_url) {
        out.push_str(&format!(
            "<img class=\"u-photo\" src=\"{}\" alt=\"\">\n",
            escape_attr(avatar)
        ));
    }
    out.push_str("<p class=\"h-card-names\">");
    out.push_str(&format!(
        "<a class=\"p-name u-url\" href=\"{}\">{}</a>",
        escape_attr(&profile.home_url()),
        escape_text(profile.name())
    ));
    // #123: o apelido só aparece quando é informação distinta do
    // nome exibido — iguais a menos de caixa e espaços, repetir o
    // handle ao lado do nome lia o nome duas vezes ("Blau Blau").
    let nome = profile.name().trim().to_lowercase();
    let apelido = profile.handle.trim().to_lowercase();
    if apelido != nome {
        out.push_str(&format!(
            " <span class=\"p-nickname\">{}</span>",
            escape_text(&profile.handle)
        ));
    }
    out.push_str("</p>\n</div>\n");
    if let Some(summary) = &profile.summary {
        out.push_str(&format!(
            "<p class=\"p-note\">{}</p>\n",
            escape_text(summary)
        ));
    }
    let mut links = String::new();
    for link in &profile.rel_me {
        let label = link.label.trim();
        if let Some(address) = link.url.trim().strip_prefix("mailto:") {
            // Link de correio da lista é e-mail (SPEC-040): as
            // duas portas — campo próprio e mailto: na lista —
            // convergem no u-email.
            let address = address.trim();
            if renderable_email(address) {
                let text = if label.is_empty() { address } else { label };
                links.push_str(&format!(
                    "<a class=\"u-email\" rel=\"me\" href=\"mailto:{}\">{}</a>\n",
                    escape_attr(address),
                    escape_text(text)
                ));
            }
        } else if let Some(url) = safe_http_url(&link.url) {
            let text = if label.is_empty() { url } else { label };
            links.push_str(&format!(
                "<a rel=\"me\" href=\"{}\">{}</a>\n",
                escape_attr(url),
                escape_text(text)
            ));
        }
    }
    if let Some(email) = profile.email.as_deref().map(str::trim) {
        if renderable_email(email) {
            links.push_str(&format!(
                "<a class=\"u-email\" rel=\"me\" href=\"mailto:{}\">{}</a>\n",
                escape_attr(email),
                escape_text(email)
            ));
        }
    }
    if !links.is_empty() {
        out.push_str("<nav class=\"h-card-links\">\n");
        out.push_str(&links);
        out.push_str("</nav>\n");
    }
    out.push_str("</section>\n");
    out
}

/// Página raiz: h-card + stream recente (só entradas listáveis).
///
/// Cada entrada vem com os seus registros de sindicação: o bloco
/// "Publicado também em" rotula os links pelo protocolo do registro, e
/// registro é contabilidade do servidor (D2), não campo da entrada —
/// por isso ele chega explicitamente, ao lado da entrada (SPEC-026).
pub fn render_home(
    profile: &OperatorProfile,
    entries: &[(UniversalEntry, Vec<SyndicationRecord>)],
    renderer: &dyn MarkdownRenderer,
) -> String {
    let items: Vec<(&UniversalEntry, &[SyndicationRecord], &[UniversalReaction])> = entries
        .iter()
        .map(|(entry, syndications)| (entry, syndications.as_slice(), &[][..]))
        .collect();
    render_home_impl(profile, &items, renderer, crate::themes::default_theme())
}

/// Página raiz com o tema escolhido do tenant (SPEC-039): a
/// estrutura é a de sempre; o tema só troca a folha de
/// variáveis embutida no shell.
pub fn render_home_with_theme(
    profile: &OperatorProfile,
    entries: &[(UniversalEntry, Vec<SyndicationRecord>)],
    renderer: &dyn MarkdownRenderer,
    theme: &crate::themes::Theme,
) -> String {
    let items: Vec<(&UniversalEntry, &[SyndicationRecord], &[UniversalReaction])> = entries
        .iter()
        .map(|(entry, syndications)| (entry, syndications.as_slice(), &[][..]))
        .collect();
    render_home_impl(profile, &items, renderer, theme)
}

/// Página raiz com contadores de reações por entrada (#125,
/// SPEC-004 §6.2): cada entrada listável com ao menos uma reação
/// exibe a sua linha `reactions-summary` ligando pra âncora de
/// reações da sua página; sem reações, a linha é omitida.
pub fn render_home_with_reactions(
    profile: &OperatorProfile,
    entries: &[(
        UniversalEntry,
        Vec<SyndicationRecord>,
        Vec<UniversalReaction>,
    )],
    renderer: &dyn MarkdownRenderer,
) -> String {
    render_home_with_theme_and_reactions(profile, entries, renderer, crate::themes::default_theme())
}

/// Página raiz com contadores e tema escolhido (#125 + SPEC-039).
pub fn render_home_with_theme_and_reactions(
    profile: &OperatorProfile,
    entries: &[(
        UniversalEntry,
        Vec<SyndicationRecord>,
        Vec<UniversalReaction>,
    )],
    renderer: &dyn MarkdownRenderer,
    theme: &crate::themes::Theme,
) -> String {
    let items: Vec<(&UniversalEntry, &[SyndicationRecord], &[UniversalReaction])> = entries
        .iter()
        .map(|(entry, syndications, reactions)| {
            (entry, syndications.as_slice(), reactions.as_slice())
        })
        .collect();
    render_home_impl(profile, &items, renderer, theme)
}

/// Núcleo da home por referências: nenhum chamador clona entrada,
/// sindicações ou reações só pra montar a lista.
fn render_home_impl(
    profile: &OperatorProfile,
    items: &[(&UniversalEntry, &[SyndicationRecord], &[UniversalReaction])],
    renderer: &dyn MarkdownRenderer,
    theme: &crate::themes::Theme,
) -> String {
    let mut body = String::new();
    body.push_str(&render_h_card(profile));
    body.push_str("<main class=\"h-feed\">\n");
    for (entry, syndications, reactions) in items.iter().filter(|(entry, _, _)| is_listable(entry))
    {
        body.push_str(&render_entry_fragment_with_summary(
            profile,
            entry,
            syndications,
            reactions,
            renderer,
        ));
    }
    body.push_str("</main>\n");
    page_shell(
        profile,
        profile.name(),
        Some(&profile.home_url()),
        &body,
        theme,
    )
}

/// Página da entrada, com bloco de reações. `None` quando a visibilidade
/// não permite página pública — o servidor responde 404 sem vazar existência.
pub fn render_entry_page(
    profile: &OperatorProfile,
    entry: &UniversalEntry,
    syndications: &[SyndicationRecord],
    reactions: &[UniversalReaction],
    renderer: &dyn MarkdownRenderer,
) -> Option<String> {
    render_entry_page_with_theme(
        profile,
        entry,
        syndications,
        reactions,
        renderer,
        crate::themes::default_theme(),
    )
}

/// Página da entrada com o tema escolhido do tenant (SPEC-039).
pub fn render_entry_page_with_theme(
    profile: &OperatorProfile,
    entry: &UniversalEntry,
    syndications: &[SyndicationRecord],
    reactions: &[UniversalReaction],
    renderer: &dyn MarkdownRenderer,
    theme: &crate::themes::Theme,
) -> Option<String> {
    if !is_publicly_renderable(entry) {
        return None;
    }
    let title = entry
        .title
        .clone()
        .unwrap_or_else(|| format!("{} — {}", entry.slug, profile.name()));
    let mut body = String::new();
    body.push_str(&render_h_card(profile));
    body.push_str("<main>\n");
    body.push_str(&render_entry_fragment(
        profile,
        entry,
        syndications,
        Some(reactions),
        renderer,
    ));
    body.push_str("</main>\n");
    Some(page_shell(
        profile,
        &title,
        Some(&entry.canonical_url),
        &body,
        theme,
    ))
}

/// Fragmento `h-entry` de uma entrada. Com `reactions`, inclui o bloco
/// agregado; sem, é o item de stream.
pub fn render_entry_fragment(
    profile: &OperatorProfile,
    entry: &UniversalEntry,
    syndications: &[SyndicationRecord],
    reactions: Option<&[UniversalReaction]>,
    renderer: &dyn MarkdownRenderer,
) -> String {
    // #139 (SPEC-039): a classe do tipo vai ao lado da mf2 —
    // adicional, nunca no lugar dela. É o vocabulário que os
    // temas usam pra apresentar cada tipo do seu jeito, na
    // lista e na página (os dois reusam este fragmento).
    let mut out = format!(
        "<article class=\"h-entry entry--{}\">\n",
        entry.entry_type.as_str()
    );

    if let Some(title) = &entry.title {
        out.push_str(&format!(
            "<h1 class=\"p-name\">{}</h1>\n",
            escape_text(title)
        ));
    }
    if let Some(summary) = &entry.summary {
        out.push_str(&format!(
            "<p class=\"p-summary\">{}</p>\n",
            escape_text(summary)
        ));
    }

    // Contexto de interação: a que esta entrada responde/curte/reposta/salva.
    // #139: no reply, o alvo é o contexto da conversa e ganha
    // o bloco nomeado `reply-context` em volta dos elos — a
    // mf2 segue no <a> interno; os demais tipos mantêm a
    // linha simples, que é a apresentação deles.
    if entry.entry_type == EntryType::Reply && !entry.interaction.in_reply_to.is_empty() {
        out.push_str("<div class=\"reply-context\">\n");
        out.push_str(&interaction_links(
            "u-in-reply-to",
            "Em resposta a",
            &entry.interaction.in_reply_to,
        ));
        out.push_str("</div>\n");
    } else {
        out.push_str(&interaction_links(
            "u-in-reply-to",
            "Em resposta a",
            &entry.interaction.in_reply_to,
        ));
    }
    out.push_str(&interaction_links(
        "u-like-of",
        "Curtiu",
        &entry.interaction.like_of,
    ));
    out.push_str(&interaction_links(
        "u-repost-of",
        "Repostou",
        &entry.interaction.repost_of,
    ));
    out.push_str(&interaction_links(
        "u-bookmark-of",
        "Salvou",
        &entry.interaction.bookmark_of,
    ));

    for attachment in &entry.attachments {
        let Some(url) = safe_http_url(&attachment.url).or_else(|| {
            // Mídia local servida pelo próprio servidor pode ser caminho.
            attachment
                .url
                .starts_with('/')
                .then_some(attachment.url.as_str())
        }) else {
            continue;
        };
        let alt = attachment.alt_text.as_deref().unwrap_or("");
        match attachment.kind {
            MediaKind::Image => out.push_str(&format!(
                "<img class=\"u-photo\" src=\"{}\" alt=\"{}\">\n",
                escape_attr(url),
                escape_attr(alt)
            )),
            MediaKind::Audio => out.push_str(&format!(
                "<audio class=\"u-audio\" controls src=\"{}\"></audio>\n",
                escape_attr(url)
            )),
            MediaKind::Video => out.push_str(&format!(
                "<video class=\"u-video\" controls src=\"{}\"></video>\n",
                escape_attr(url)
            )),
            MediaKind::Document | MediaKind::Model3d => out.push_str(&format!(
                "<a class=\"u-attachment\" href=\"{}\">{}</a>\n",
                escape_attr(url),
                escape_text(if alt.is_empty() { url } else { alt })
            )),
        }
    }

    let content_html = renderer
        .render(&entry.body_markdown)
        .unwrap_or_else(|_| format!("<p>{}</p>", escape_text(&entry.body_markdown)));
    if !content_html.trim().is_empty() {
        out.push_str(&format!(
            "<div class=\"e-content\">\n{content_html}</div>\n"
        ));
    }

    out.push_str("<footer>\n");
    out.push_str(&format!(
        "<a class=\"u-url\" href=\"{}\"><time class=\"dt-published\" datetime=\"{}\">{}</time></a>\n",
        escape_attr(&entry.canonical_url),
        escape_attr(&entry.published_at),
        escape_text(&entry.published_at)
    ));
    if let Some(updated) = &entry.updated_at {
        out.push_str(&format!(
            "<time class=\"dt-updated\" datetime=\"{}\">{}</time>\n",
            escape_attr(updated),
            escape_text(updated)
        ));
    }
    out.push_str(&format!(
        "<span class=\"p-author h-card\"><a class=\"p-name u-url\" href=\"{}\">{}</a></span>\n",
        escape_attr(&profile.home_url()),
        escape_text(profile.name())
    ));
    for tag in &entry.tags {
        out.push_str(&format!(
            "<a class=\"p-category\" href=\"{}/tags/{}\">#{}</a>\n",
            escape_attr(profile.base_url.trim_end_matches('/')),
            escape_attr(tag),
            escape_text(tag)
        ));
    }
    // Sindicações publicadas: "publicado também em", com rel=syndication.
    let syndicated: Vec<_> = syndications
        .iter()
        .filter(|record| record.status == SyndicationStatus::Published)
        .filter_map(|record| {
            let url = record
                .public_url
                .as_deref()
                .or_else(|| safe_http_url(&record.external_id))?;
            safe_http_url(url).map(|url| (record.protocol, url))
        })
        .collect();
    if !syndicated.is_empty() {
        out.push_str("<p class=\"syndication\">Publicado também em: ");
        for (index, (protocol, url)) in syndicated.iter().enumerate() {
            if index > 0 {
                out.push_str(" · ");
            }
            out.push_str(&format!(
                "<a class=\"u-syndication\" rel=\"syndication\" href=\"{}\">{}</a>",
                escape_attr(url),
                escape_text(&syndication_label(*protocol, url))
            ));
        }
        out.push_str("</p>\n");
    }
    out.push_str("</footer>\n");

    if let Some(reactions) = reactions {
        out.push_str(&render_reactions(reactions));
    }
    out.push_str("</article>\n");
    out
}

/// Fragmento `h-entry` da lista (#125): como o fragmento comum,
/// mais a linha de contadores ligando pra âncora de reações
/// quando a entrada tem ao menos uma reação.
fn render_entry_fragment_with_summary(
    profile: &OperatorProfile,
    entry: &UniversalEntry,
    syndications: &[SyndicationRecord],
    reactions: &[UniversalReaction],
    renderer: &dyn MarkdownRenderer,
) -> String {
    let mut out = render_entry_fragment(profile, entry, syndications, None, renderer);
    let summary = render_reactions_summary_link(entry, reactions);
    if !summary.is_empty() {
        // Insere dentro do h-entry, logo antes do fecho do article.
        if let Some(pos) = out.rfind("</article>") {
            out.insert_str(pos, &summary);
        }
    }
    out
}

/// Rótulo plural de cada tipo de reação, como ele aparece nos
/// contadores ("13 curtidas", "2 respostas").
fn reaction_plural_label(reaction_type: ReactionType) -> &'static str {
    match reaction_type {
        ReactionType::Like => "curtidas",
        ReactionType::Reply => "respostas",
        ReactionType::Repost => "reposts",
        ReactionType::Quote => "citações",
        ReactionType::Bookmark => "bookmarks",
        ReactionType::Mention => "menções",
        ReactionType::Rsvp => "rsvps",
    }
}

/// Contagem por tipo na ordem canônica dos contadores (#125/#124):
/// curtidas, respostas, reposts, citações, bookmarks, menções,
/// rsvps. É a fonte única de onde saem tanto a linha de resumo
/// inteira quanto o contador de cada grupo `<details>`.
fn reaction_counts(reactions: &[UniversalReaction]) -> [(ReactionType, usize); 7] {
    let count = |kind: ReactionType| {
        reactions
            .iter()
            .filter(|reaction| reaction.reaction_type == kind)
            .count()
    };
    [
        ReactionType::Like,
        ReactionType::Reply,
        ReactionType::Repost,
        ReactionType::Quote,
        ReactionType::Bookmark,
        ReactionType::Mention,
        ReactionType::Rsvp,
    ]
    .map(|kind| (kind, count(kind)))
}

/// Fragmento `{contador} {rótulo}` de um tipo: o texto do
/// `<summary>` de cada grupo (#124) e cada trecho da linha de
/// resumo (#125) nascem desta mesma formatação.
fn reaction_count_text(reaction_type: ReactionType, count: usize) -> String {
    format!("{} {}", count, reaction_plural_label(reaction_type))
}

/// Texto único dos contadores (#125): a mesma frase no bloco da
/// página da entrada e na linha da lista.
pub fn reactions_summary_text(reactions: &[UniversalReaction]) -> String {
    reaction_counts(reactions)
        .iter()
        .map(|(kind, count)| reaction_count_text(*kind, *count))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Linha de contadores da lista (#125, SPEC-004 §6.2): vazia
/// quando a entrada não tem reações (decisão de omitir); senão,
/// o texto compartilhado como elo pra `{canônica}#reactions`.
pub fn render_reactions_summary_link(
    entry: &UniversalEntry,
    reactions: &[UniversalReaction],
) -> String {
    if reactions.is_empty() {
        return String::new();
    }
    format!(
        "<p class=\"reactions-summary\"><a href=\"{}#reactions\">{}</a></p>\n",
        escape_attr(&entry.canonical_url),
        escape_text(&reactions_summary_text(reactions))
    )
}

fn interaction_links(class: &str, label: &str, targets: &[String]) -> String {
    let mut out = String::new();
    for target in targets {
        match safe_http_url(target) {
            Some(url) => out.push_str(&format!(
                "<p>{label}: <a class=\"{class}\" href=\"{}\">{}</a></p>\n",
                escape_attr(url),
                escape_text(url)
            )),
            // Alvo sem URL web (at://, hash twtxt): texto, nunca link quebrado.
            None => out.push_str(&format!(
                "<p>{label}: <span class=\"{class}\">{}</span></p>\n",
                escape_text(target)
            )),
        }
    }
    out
}

/// Nome legível do protocolo para badge e link de sindicação.
pub(crate) fn protocol_label(protocol: Protocol) -> &'static str {
    match protocol {
        Protocol::ActivityPub => "ActivityPub",
        Protocol::IndieWeb => "IndieWeb",
        Protocol::Nostr => "Nostr",
        Protocol::AtProto => "Bluesky",
        Protocol::Twtxt => "twtxt",
        Protocol::Garden => "Jardim",
        Protocol::Local => "Local",
    }
}

/// Host de uma URL http(s) já validada: sem esquema, porta,
/// caminho nem credenciais, em minúsculas.
fn url_host(url: &str) -> &str {
    let sem_esquema = url.split_once("://").map(|(_, resto)| resto).unwrap_or(url);
    let autoridade = sem_esquema
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(sem_esquema);
    let sem_credencial = autoridade
        .rsplit_once('@')
        .map(|(_, host)| host)
        .unwrap_or(autoridade);
    sem_credencial
        .split(':')
        .next()
        .unwrap_or(sem_credencial)
        .trim()
}

/// Rótulo do link de sindicação (SPEC-030): cópia declarada via
/// Micropub nasce com protocolo `indie_web`, que diz como ela foi
/// declarada, não onde está — pra ela, o rótulo é o nome do
/// serviço dono do host da URL, ou o próprio host. Pros demais
/// protocolos, o rótulo segue o do protocolo.
fn syndication_label(protocol: Protocol, url: &str) -> String {
    if protocol != Protocol::IndieWeb {
        return protocol_label(protocol).to_string();
    }
    let host = url_host(url).to_ascii_lowercase();
    let eh_ou_subdominio = |dominio: &str| {
        host == dominio
            || host
                .strip_suffix(dominio)
                .is_some_and(|prefixo| prefixo.ends_with('.'))
    };
    if eh_ou_subdominio("instagram.com") {
        "Instagram".to_string()
    } else if eh_ou_subdominio("threads.com") || eh_ou_subdominio("threads.net") {
        "Threads".to_string()
    } else if eh_ou_subdominio("facebook.com") {
        "Facebook".to_string()
    } else {
        host
    }
}

fn reaction_label(reaction_type: ReactionType) -> &'static str {
    match reaction_type {
        ReactionType::Like => "curtida",
        ReactionType::Reply => "resposta",
        ReactionType::Repost => "repost",
        ReactionType::Quote => "citação",
        ReactionType::Bookmark => "bookmark",
        ReactionType::Mention => "menção",
        ReactionType::Rsvp => "rsvp",
    }
}

/// Bloco de reações agregadas (#124, SPEC-004 §6.3): a linha de
/// contadores por tipo e um `<details>` por tipo com reação, com o
/// `<summary>` carregando o contador do tipo. Só respostas nascem
/// abertas; os demais grupos, fechados. Sem JavaScript — `<details>`
/// puro. As reações seguem como `u-comment h-cite` dentro dos
/// grupos — nunca `h-entry`, para não gerar eco (ADR-004).
pub fn render_reactions(reactions: &[UniversalReaction]) -> String {
    let mut out = String::from("<section id=\"reactions\">\n");
    out.push_str(&format!(
        "<p class=\"reactions-summary\">{}</p>\n",
        escape_text(&reactions_summary_text(reactions))
    ));
    if reactions.is_empty() {
        out.push_str("</section>\n");
        return out;
    }
    for (kind, count) in reaction_counts(reactions) {
        if count == 0 {
            continue;
        }
        let open = if kind == ReactionType::Reply {
            " open"
        } else {
            ""
        };
        out.push_str(&format!(
            "<details class=\"reactions-group\" data-reaction-type=\"{}\"{open}>\n",
            kind.as_str()
        ));
        out.push_str(&format!(
            "<summary>{}</summary>\n",
            escape_text(&reaction_count_text(kind, count))
        ));
        out.push_str("<ul class=\"reactions\">\n");
        for reaction in reactions
            .iter()
            .filter(|reaction| reaction.reaction_type == kind)
        {
            out.push_str(&render_reaction_item(reaction));
        }
        out.push_str("</ul>\n</details>\n");
    }
    out.push_str("</section>\n");
    out
}

/// Uma reação como `u-comment h-cite`: autor, tipo, origem,
/// conteúdo sanitizado e data — o item que mora dentro do grupo
/// `<details>` do seu tipo (#124).
fn render_reaction_item(reaction: &UniversalReaction) -> String {
    let mut out = String::new();
    out.push_str("<li class=\"u-comment h-cite\">\n");
    // Autor da reação: tudo escapado, URL só se for http/https.
    let actor_name = reaction
        .actor
        .name
        .as_deref()
        .or(reaction.actor.handle.as_deref())
        .unwrap_or("alguém");
    out.push_str("<span class=\"p-author h-card\">");
    if let Some(avatar) = reaction.actor.avatar_url.as_deref().and_then(safe_http_url) {
        out.push_str(&format!(
            "<img class=\"u-photo\" src=\"{}\" alt=\"\">",
            escape_attr(avatar)
        ));
    }
    match reaction
        .actor
        .profile_url
        .as_deref()
        .and_then(safe_http_url)
    {
        Some(url) => out.push_str(&format!(
            "<a class=\"p-name u-url\" href=\"{}\">{}</a>",
            escape_attr(url),
            escape_text(actor_name)
        )),
        None => out.push_str(&format!(
            "<span class=\"p-name\">{}</span>",
            escape_text(actor_name)
        )),
    }
    out.push_str("</span>\n");
    out.push_str(&format!(
        "<span class=\"reaction-kind\">{}</span> <span class=\"reaction-origin\">{}</span>\n",
        reaction_label(reaction.reaction_type),
        protocol_label(reaction.protocol)
    ));
    if let Some(content) = &reaction.content_html {
        // Já nasce sanitizado no ingestor; sanitiza de novo na exibição,
        // porque página pública não confia em dado de terceiro gravado.
        let clean = sanitize_html(content);
        if !clean.trim().is_empty() {
            out.push_str(&format!("<div class=\"e-content\">{clean}</div>\n"));
        }
    }
    out.push_str(&format!(
        "<time class=\"dt-published\" datetime=\"{}\">{}</time>\n",
        escape_attr(&reaction.created_at),
        escape_text(&reaction.created_at)
    ));
    out.push_str("</li>\n");
    out
}
