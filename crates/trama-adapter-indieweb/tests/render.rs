use trama_adapter_indieweb::{
    atom_feed, default_theme, entry_path, json_feed, license_by_id, render_entry_page, render_home,
    render_home_with_reactions, render_home_with_theme_and_reactions, JoajuRenderer, License,
    OperatorProfile, RelMeLink, TRAMA_OFFICIAL_URL,
};
use trama_core::{
    EntryType, InteractionContext, MediaAttachment, MediaKind, Protocol, ReactionActor,
    ReactionType, SyndicationRecord, SyndicationStatus, UniversalEntry, UniversalReaction,
    Visibility,
};

fn profile() -> OperatorProfile {
    OperatorProfile {
        handle: "lumen".into(),
        display_name: Some("Lumen".into()),
        summary: Some("Professora e desenvolvedora.".into()),
        avatar_url: Some("https://lumen.pink/avatar.jpg".into()),
        base_url: "https://lumen.pink".into(),
        rel_me: vec![RelMeLink {
            label: "Bluesky".into(),
            url: "https://bsky.app/profile/lumen.pink".into(),
        }],
        email: None,
        license: License::default(),
    }
}

fn entry(entry_type: EntryType, slug: &str) -> UniversalEntry {
    UniversalEntry {
        id: format!("id-{slug}"),
        slug: slug.into(),
        canonical_url: format!("https://lumen.pink/notes/{slug}"),
        entry_type,
        visibility: Visibility::Public,
        published_at: "2026-12-13T12:00:00Z".into(),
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

#[test]
fn home_tem_h_card_rel_me_e_stream_publico() {
    let mut privada = entry(EntryType::Note, "segredo");
    privada.visibility = Visibility::Private;
    let mut nao_listada = entry(EntryType::Note, "discreta");
    nao_listada.visibility = Visibility::Unlisted;
    let html = render_home(
        &profile(),
        &[
            (entry(EntryType::Note, "ola"), vec![]),
            (privada, vec![]),
            (nao_listada, vec![]),
        ],
        &JoajuRenderer,
    );
    assert!(html.contains("class=\"h-card\""), "{html}");
    assert!(html.contains("rel=\"me\""), "{html}");
    assert!(html.contains("class=\"h-feed\""), "{html}");
    assert!(html.contains("h-entry"), "{html}");
    assert!(html.contains("<strong>mundo</strong>"), "{html}");
    assert!(!html.contains("segredo"), "{html}");
    assert!(!html.contains("discreta"), "{html}");
}

#[test]
fn cabecalho_nao_duplica_nome_quando_apelido_igual_ao_nome() {
    // #123: profile() é Lumen/lumen — iguais a menos da caixa.
    // O cabeçalho mostra o nome uma vez: p-name presente,
    // p-nickname fora do markup, na home e na página de nota.
    let home = render_home(
        &profile(),
        &[(entry(EntryType::Note, "ola"), vec![])],
        &JoajuRenderer,
    );
    let pagina = render_entry_page(
        &profile(),
        &entry(EntryType::Note, "ola"),
        &[],
        &[],
        &JoajuRenderer,
    )
    .unwrap();
    for (nome, html) in [("home", &home), ("nota", &pagina)] {
        assert!(html.contains("class=\"p-name u-url\""), "{nome}: {html}");
        assert!(
            !html.contains("p-nickname"),
            "{nome}: apelido igual ao nome não pode duplicar a leitura: {html}"
        );
    }

    // O caso ao vivo da Blau: nome "Blau", handle "blau".
    let blau = OperatorProfile {
        handle: "blau".into(),
        display_name: Some("Blau".into()),
        ..profile()
    };
    let home = render_home(&blau, &[], &JoajuRenderer);
    assert!(!home.contains("p-nickname"), "{home}");
}

#[test]
fn cabecalho_sem_nome_exibido_nao_emite_p_nickname() {
    // Sem display_name, o nome exibido é o próprio handle:
    // emitir p-nickname repetiria o mesmo rótulo.
    let mut sem_nome = profile();
    sem_nome.display_name = None;
    let home = render_home(&sem_nome, &[], &JoajuRenderer);
    assert!(home.contains("class=\"p-name u-url\""), "{home}");
    assert!(!home.contains("p-nickname"), "{home}");
}

#[test]
fn cabecalho_mostra_apelido_quando_diferente_do_nome() {
    // Nome composto com handle curto: os dois são informação
    // distinta e os dois aparecem, na home e na página de nota.
    let mut distinta = profile();
    distinta.display_name = Some("Lumen Müller".into());
    let home = render_home(
        &distinta,
        &[(entry(EntryType::Note, "ola"), vec![])],
        &JoajuRenderer,
    );
    let pagina = render_entry_page(
        &distinta,
        &entry(EntryType::Note, "ola"),
        &[],
        &[],
        &JoajuRenderer,
    )
    .unwrap();
    for (nome, html) in [("home", &home), ("nota", &pagina)] {
        assert!(
            html.contains("<span class=\"p-nickname\">lumen</span>"),
            "{nome}: apelido diferente do nome deve aparecer: {html}"
        );
    }
}

#[test]
fn pagina_por_tipo_com_mf2_completo() {
    let mut artigo = entry(EntryType::Article, "artigo");
    artigo.title = Some("Um artigo".into());
    artigo.summary = Some("Resumo.".into());
    // Os registros chegam ao lado da entrada (D2): o bloco de
    // sindicação rotula pelo protocolo do registro.
    let syndications = vec![SyndicationRecord {
        protocol: Protocol::ActivityPub,
        external_id: "https://lumen.pink/ap/objects/1".into(),
        external_cid: None,
        public_url: Some("https://lumen.pink/ap/objects/1".into()),
        status: SyndicationStatus::Published,
        synced_at: "2026-12-13T12:01:00Z".into(),
    }];
    let html = render_entry_page(&profile(), &artigo, &syndications, &[], &JoajuRenderer).unwrap();
    for trecho in [
        "p-name",
        "p-summary",
        "e-content",
        "u-url",
        "dt-published",
        "p-category",
        "u-syndication",
        "rel=\"syndication\"",
        "p-author h-card",
    ] {
        assert!(html.contains(trecho), "faltou {trecho}: {html}");
    }

    let mut foto = entry(EntryType::Photo, "foto");
    foto.attachments = vec![MediaAttachment {
        kind: MediaKind::Image,
        url: "https://lumen.pink/media/abc.jpg".into(),
        mime_type: "image/jpeg".into(),
        alt_text: Some("Um gato no telhado".into()),
        width: None,
        height: None,
        duration_secs: None,
        sha256: None,
        blurhash: None,
    }];
    let html = render_entry_page(&profile(), &foto, &[], &[], &JoajuRenderer).unwrap();
    assert!(html.contains("class=\"u-photo\""), "{html}");
    assert!(html.contains("alt=\"Um gato no telhado\""), "{html}");

    for (tipo, campo, classe) in [
        (EntryType::Reply, "in_reply_to", "u-in-reply-to"),
        (EntryType::Like, "like_of", "u-like-of"),
        (EntryType::Repost, "repost_of", "u-repost-of"),
        (EntryType::Bookmark, "bookmark_of", "u-bookmark-of"),
    ] {
        let mut e = entry(tipo, "interacao");
        let alvo = vec!["https://exemplo.org/post/1".to_string()];
        match campo {
            "in_reply_to" => e.interaction.in_reply_to = alvo,
            "like_of" => e.interaction.like_of = alvo,
            "repost_of" => e.interaction.repost_of = alvo,
            _ => e.interaction.bookmark_of = alvo,
        }
        let html = render_entry_page(&profile(), &e, &[], &[], &JoajuRenderer).unwrap();
        assert!(html.contains(classe), "{tipo:?}: {html}");
    }
    assert_eq!(entry_path(&artigo), "/articles/artigo");
}

#[test]
fn visibilidade_privada_nao_tem_pagina_e_unlisted_tem() {
    let mut privada = entry(EntryType::Note, "segredo");
    privada.visibility = Visibility::Private;
    assert!(render_entry_page(&profile(), &privada, &[], &[], &JoajuRenderer).is_none());
    let mut federada = entry(EntryType::Note, "so-rede");
    federada.visibility = Visibility::FederatedOnly;
    assert!(render_entry_page(&profile(), &federada, &[], &[], &JoajuRenderer).is_none());
    let mut nao_listada = entry(EntryType::Note, "discreta");
    nao_listada.visibility = Visibility::Unlisted;
    assert!(render_entry_page(&profile(), &nao_listada, &[], &[], &JoajuRenderer).is_some());
}

#[test]
fn reacoes_sao_u_comment_h_cite_com_escape_e_contadores() {
    let nota = entry(EntryType::Note, "ola");
    let reacao = UniversalReaction {
        id: "r1".into(),
        entry_id: nota.id.clone(),
        protocol: Protocol::ActivityPub,
        external_id: "https://mastodon.exemplo/status/1".into(),
        reaction_type: ReactionType::Reply,
        actor: ReactionActor {
            native_id: Some("https://mastodon.exemplo/users/maria".into()),
            name: Some("<script>alert(1)</script>Maria".into()),
            handle: Some("@maria@mastodon.exemplo".into()),
            profile_url: Some("javascript:alert(1)".into()),
            avatar_url: None,
        },
        content_html: Some("<p onclick=\"x()\">Adorei <script>alert(2)</script></p>".into()),
        parent_reaction_id: None,
        created_at: "2026-12-13T13:00:00Z".into(),
        ingested_at: "2026-12-13T13:01:00Z".into(),
    };
    let html = render_entry_page(&profile(), &nota, &[], &[reacao], &JoajuRenderer).unwrap();
    assert!(html.contains("u-comment h-cite"), "{html}");
    assert!(html.contains("1 respostas"), "{html}");
    assert!(html.contains("ActivityPub"), "{html}");
    assert!(!html.contains("<script"), "{html}");
    assert!(!html.contains("onclick"), "{html}");
    assert!(!html.contains("javascript:"), "{html}");
    // Só um h-entry na página: o da própria entrada, nunca o da reação.
    // Conta o elemento, não a palavra: a folha estrutural cita a
    // classe no seletor do separador de lista (#127) e o texto
    // solto "h-entry" contaria a folha junto.
    assert_eq!(
        html.matches("<article class=\"h-entry").count(),
        1,
        "{html}"
    );
}

#[test]
fn feeds_so_com_publicas_e_parseaveis() {
    let mut privada = entry(EntryType::Note, "segredo");
    privada.visibility = Visibility::Private;
    let entradas = vec![entry(EntryType::Note, "ola"), privada];

    let atom = atom_feed(&profile(), &entradas, &JoajuRenderer);
    assert!(
        atom.contains("<feed xmlns=\"http://www.w3.org/2005/Atom\">"),
        "{atom}"
    );
    assert!(atom.contains("https://lumen.pink/notes/ola"), "{atom}");
    assert!(!atom.contains("segredo"), "{atom}");
    // XML bem-formado o bastante: tags principais fecham na ordem.
    assert!(atom.trim_end().ends_with("</feed>"), "{atom}");
    assert_eq!(
        atom.matches("<entry>").count(),
        atom.matches("</entry>").count()
    );

    let json = json_feed(&profile(), &entradas, &JoajuRenderer);
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["version"], "https://jsonfeed.org/version/1.1");
    assert_eq!(parsed["items"].as_array().unwrap().len(), 1);
    assert_eq!(parsed["items"][0]["id"], "https://lumen.pink/notes/ola");
}

#[test]
fn paginas_carregam_a_folha_padrao_embutida_sem_recurso_externo() {
    // SPEC-029 (#86): toda página do shell carrega a folha padrão
    // num bloco <style>, com as regras-chave, e nenhum recurso
    // externo de CSS.
    let home = render_home(
        &profile(),
        &[(entry(EntryType::Note, "ola"), vec![])],
        &JoajuRenderer,
    );
    let pagina = render_entry_page(
        &profile(),
        &entry(EntryType::Note, "ola"),
        &[],
        &[],
        &JoajuRenderer,
    )
    .unwrap();
    for (nome, html) in [("home", &home), ("entrada", &pagina)] {
        for trecho in [
            "<style>",
            "</style>",
            // SPEC-039: o visual da SPEC-029 vira o tema da casa —
            // a largura de 42rem é variável do tema e a estrutura
            // a lê por var().
            "--trama-width: 42rem",
            "max-width: var(--trama-width)",
            "prefers-color-scheme: dark",
            "max-width: 100%",
            "line-height",
            ".syndication",
        ] {
            assert!(html.contains(trecho), "{nome}: faltou {trecho}: {html}");
        }
        for proibido in [
            "rel=\"stylesheet\"",
            "@import",
            "http://fonts",
            "https://fonts",
        ] {
            assert!(
                !html.contains(proibido),
                "{nome}: recurso externo proibido {proibido}: {html}"
            );
        }
    }
}

fn sindicacao(protocol: Protocol, url: &str) -> SyndicationRecord {
    SyndicationRecord {
        protocol,
        external_id: url.into(),
        external_cid: None,
        public_url: Some(url.into()),
        status: SyndicationStatus::Published,
        synced_at: "2026-12-21T20:00:00Z".into(),
    }
}

#[test]
fn sindicacao_indieweb_rotula_pelo_servico_do_host() {
    // As 3 URLs reais da entrada do Nemo (prova viva do #85):
    // declaradas via Micropub, todas nascem com protocolo indie_web.
    let syndications = vec![
        sindicacao(
            Protocol::IndieWeb,
            "https://www.instagram.com/p/DhEdk2Oj9uK/",
        ),
        sindicacao(
            Protocol::IndieWeb,
            "https://www.threads.com/@lumenpink/post/DhEdrRTj2tB",
        ),
        sindicacao(
            Protocol::IndieWeb,
            "https://facebook.com/100083960546362/posts/pfbid02HHntSKDbkCBQ3wG6BfMVhHECAjBet1PvbKvTNgFQKtX4H5o2aBZApoZBWgEA6US9l/",
        ),
    ];
    let html = render_entry_page(
        &profile(),
        &entry(EntryType::Photo, "nemo"),
        &syndications,
        &[],
        &JoajuRenderer,
    )
    .unwrap();
    for nome in ["Instagram", "Threads", "Facebook"] {
        assert!(
            html.contains(&format!(">{nome}</a>")),
            "faltou o rótulo {nome}: {html}"
        );
    }
    assert!(
        !html.contains(">IndieWeb</a>"),
        "rótulo de protocolo vazou pra cópia declarada: {html}"
    );
}

#[test]
fn sindicacao_indieweb_host_desconhecido_rotula_pelo_host() {
    let syndications = vec![sindicacao(
        Protocol::IndieWeb,
        "https://blog.exemplo.org/posts/42",
    )];
    let html = render_entry_page(
        &profile(),
        &entry(EntryType::Note, "nota"),
        &syndications,
        &[],
        &JoajuRenderer,
    )
    .unwrap();
    assert!(
        html.contains(">blog.exemplo.org</a>"),
        "host desconhecido devia rotular pelo próprio host: {html}"
    );
}

#[test]
fn sindicacao_de_outro_protocolo_mantem_rotulo_do_protocolo() {
    // Mesmo num host conhecido, protocolo que não é indie_web
    // segue rotulado pelo protocolo (SPEC-030).
    let syndications = vec![sindicacao(
        Protocol::ActivityPub,
        "https://www.instagram.com/p/DhEdk2Oj9uK/",
    )];
    let html = render_entry_page(
        &profile(),
        &entry(EntryType::Note, "nota"),
        &syndications,
        &[],
        &JoajuRenderer,
    )
    .unwrap();
    assert!(
        html.contains(">ActivityPub</a>"),
        "protocolo não-IndieWeb devia manter o rótulo do protocolo: {html}"
    );
}

fn reacao(entry_id: &str, kind: ReactionType, seq: usize) -> UniversalReaction {
    UniversalReaction {
        id: format!("r-{seq}"),
        entry_id: entry_id.into(),
        protocol: Protocol::ActivityPub,
        external_id: format!("https://mastodon.exemplo/status/{seq}"),
        reaction_type: kind,
        actor: ReactionActor {
            native_id: Some("https://mastodon.exemplo/users/maria".into()),
            name: Some("Maria".into()),
            handle: Some("@maria@mastodon.exemplo".into()),
            profile_url: Some("https://mastodon.exemplo/users/maria".into()),
            avatar_url: None,
        },
        content_html: None,
        parent_reaction_id: None,
        created_at: "2026-12-13T13:00:00Z".into(),
        ingested_at: "2026-12-13T13:01:00Z".into(),
    }
}

#[test]
fn home_lista_exibe_contador_de_reacoes_com_link_para_ancora() {
    // #125 / aceite: a entrada da foto do Nemo na home mostra
    // "13 curtidas · 2 respostas", ligando pra âncora de reações.
    let nemo = entry(EntryType::Photo, "nemo");
    let mut reactions: Vec<UniversalReaction> = (0..13)
        .map(|i| reacao(&nemo.id, ReactionType::Like, i))
        .collect();
    reactions.extend((100..102).map(|i| reacao(&nemo.id, ReactionType::Reply, i)));
    let html = render_home_with_reactions(&profile(), &[(nemo, vec![], reactions)], &JoajuRenderer);
    assert!(html.contains("reactions-summary"), "{html}");
    assert!(html.contains("13 curtidas · 2 respostas"), "{html}");
    assert!(
        html.contains("href=\"https://lumen.pink/notes/nemo#reactions\""),
        "contador deve ligar pra pagina da nota na ancora de reacoes: {html}"
    );
    // O mesmo texto do resumo da página da nota.
    let pagina = render_entry_page(
        &profile(),
        &entry(EntryType::Photo, "nemo"),
        &[],
        &{
            let n = entry(EntryType::Photo, "nemo");
            let mut r: Vec<UniversalReaction> = (0..13)
                .map(|i| reacao(&n.id, ReactionType::Like, i))
                .collect();
            r.extend((100..102).map(|i| reacao(&n.id, ReactionType::Reply, i)));
            r
        },
        &JoajuRenderer,
    )
    .unwrap();
    assert!(pagina.contains("13 curtidas · 2 respostas"), "{pagina}");
}

#[test]
fn home_lista_omite_contador_quando_sem_reacoes() {
    // Decisão do desenho (SPEC-004 §6.2): sem reação, a linha é
    // omitida na lista — nada de linha zerada.
    let html = render_home_with_reactions(
        &profile(),
        &[(entry(EntryType::Note, "ola"), vec![], vec![])],
        &JoajuRenderer,
    );
    assert!(html.contains("h-entry"), "{html}");
    assert!(
        !html.contains("reactions-summary"),
        "entrada sem reacoes nao pode exibir linha zerada na lista: {html}"
    );
    assert!(!html.contains("0 curtidas"), "{html}");
}

#[test]
fn reacoes_agrupadas_por_tipo_em_details_com_contadores() {
    // #124 / aceite: a nota do Nemo (13 curtidas + 2 respostas +
    // 1 repost) abre enxuta — um <details> por tipo com reação,
    // summary com o contador do tipo, na ordem do resumo.
    let nemo = entry(EntryType::Photo, "nemo");
    let mut reactions: Vec<UniversalReaction> = (0..13)
        .map(|i| reacao(&nemo.id, ReactionType::Like, i))
        .collect();
    reactions.extend((100..102).map(|i| reacao(&nemo.id, ReactionType::Reply, i)));
    reactions.push(reacao(&nemo.id, ReactionType::Repost, 200));
    let html = render_entry_page(&profile(), &nemo, &[], &reactions, &JoajuRenderer).unwrap();

    // Linha de resumo do topo permanece e bate com os summaries.
    assert!(
        html.contains(
            "13 curtidas · 2 respostas · 1 reposts · 0 citações · 0 bookmarks · 0 menções · 0 rsvps"
        ),
        "{html}"
    );
    // Um details por tipo presente; tipos vazios não ganham grupo.
    assert_eq!(html.matches("<details").count(), 3, "{html}");
    assert_eq!(html.matches("</details>").count(), 3, "{html}");
    assert!(
        html.contains("<details class=\"reactions-group\" data-reaction-type=\"like\">"),
        "{html}"
    );
    assert!(
        html.contains("<details class=\"reactions-group\" data-reaction-type=\"reply\" open>"),
        "{html}"
    );
    assert!(
        html.contains("<details class=\"reactions-group\" data-reaction-type=\"repost\">"),
        "{html}"
    );
    for vazio in ["quote", "bookmark", "mention", "rsvp"] {
        assert!(
            !html.contains(&format!("data-reaction-type=\"{vazio}\"")),
            "tipo sem reacao nao pode ganhar grupo vazio ({vazio}): {html}"
        );
    }
    // Summary de cada grupo carrega o contador do tipo.
    assert!(html.contains("<summary>13 curtidas</summary>"), "{html}");
    assert!(html.contains("<summary>2 respostas</summary>"), "{html}");
    assert!(html.contains("<summary>1 reposts</summary>"), "{html}");
    // Ordem canônica do resumo: curtidas, respostas, reposts.
    let pos_like = html.find("data-reaction-type=\"like\"").unwrap();
    let pos_reply = html.find("data-reaction-type=\"reply\"").unwrap();
    let pos_repost = html.find("data-reaction-type=\"repost\"").unwrap();
    assert!(pos_like < pos_reply && pos_reply < pos_repost, "{html}");
    // Cada grupo tem a sua lista; nada de lista corrida única.
    assert_eq!(
        html.matches("<ul class=\"reactions\">").count(),
        3,
        "{html}"
    );
    // mf2 intacto dentro dos grupos: 16 reações, um só h-entry.
    assert_eq!(html.matches("u-comment h-cite").count(), 16, "{html}");
    assert_eq!(
        html.matches("<article class=\"h-entry").count(),
        1,
        "{html}"
    );
    // Sem JavaScript.
    assert!(!html.contains("<script"), "{html}");
}

#[test]
fn reacoes_respostas_nascem_abertas_e_demais_fechados() {
    // #124: só respostas/comentários nascem abertos; curtidas e
    // demais tipos nascem fechados (sem o atributo open).
    let nota = entry(EntryType::Note, "ola");
    let reactions = vec![
        reacao(&nota.id, ReactionType::Like, 1),
        reacao(&nota.id, ReactionType::Reply, 2),
        reacao(&nota.id, ReactionType::Bookmark, 3),
    ];
    let html = render_entry_page(&profile(), &nota, &[], &reactions, &JoajuRenderer).unwrap();
    assert!(
        html.contains("<details class=\"reactions-group\" data-reaction-type=\"reply\" open>"),
        "respostas devem nascer abertas: {html}"
    );
    assert!(
        html.contains("<details class=\"reactions-group\" data-reaction-type=\"like\">"),
        "curtidas devem nascer fechadas: {html}"
    );
    assert!(
        html.contains("<details class=\"reactions-group\" data-reaction-type=\"bookmark\">"),
        "bookmarks devem nascer fechados: {html}"
    );
    // Exatamente um grupo aberto na página.
    assert_eq!(html.matches(" open>").count(), 1, "{html}");
}

#[test]
fn reacoes_mf2_fica_dentro_do_grupo_do_seu_tipo() {
    // #124: agrupar não mistura os tipos — cada u-comment h-cite
    // mora no <details> do seu tipo, na ordem de chegada.
    let nota = entry(EntryType::Note, "ola");
    let mut like = reacao(&nota.id, ReactionType::Like, 1);
    like.actor.name = Some("Curtiu Um".into());
    let mut reply = reacao(&nota.id, ReactionType::Reply, 2);
    reply.actor.name = Some("Respondeu Um".into());
    reply.content_html = Some("<p>Adorei!</p>".into());
    let html = render_entry_page(&profile(), &nota, &[], &[like, reply], &JoajuRenderer).unwrap();

    let grupo_like = html.find("data-reaction-type=\"like\"").unwrap();
    let grupo_reply = html.find("data-reaction-type=\"reply\"").unwrap();
    let nome_like = html.find("Curtiu Um").unwrap();
    let nome_reply = html.find("Respondeu Um").unwrap();
    assert!(grupo_like < nome_like && nome_like < grupo_reply, "{html}");
    assert!(nome_reply > grupo_reply, "{html}");
    // O conteúdo da resposta segue sanitizado dentro do grupo.
    assert!(html.contains("Adorei!"), "{html}");
    // Cada grupo fecha antes do próximo abrir / a seção fecha por último.
    assert_eq!(html.matches("u-comment h-cite").count(), 2, "{html}");
}

#[test]
fn reacoes_vazias_sem_details_e_so_um_tipo_um_grupo() {
    // Sem reações: bloco como hoje, linha zerada e nenhum grupo.
    let nota = entry(EntryType::Note, "ola");
    let html = render_entry_page(&profile(), &nota, &[], &[], &JoajuRenderer).unwrap();
    assert!(html.contains("0 curtidas"), "{html}");
    assert!(!html.contains("<details"), "{html}");
    assert!(!html.contains("<summary>"), "{html}");

    // Um tipo só: um grupo só, fechado, com o seu contador.
    let reactions: Vec<UniversalReaction> = (0..3)
        .map(|i| reacao(&nota.id, ReactionType::Like, i))
        .collect();
    let html = render_entry_page(&profile(), &nota, &[], &reactions, &JoajuRenderer).unwrap();
    assert_eq!(html.matches("<details").count(), 1, "{html}");
    assert!(html.contains("<summary>3 curtidas</summary>"), "{html}");
    assert_eq!(html.matches("u-comment h-cite").count(), 3, "{html}");
}

#[test]
fn home_lista_contador_por_entrada_sem_vazar_e_mf2_intacto() {
    let com = entry(EntryType::Note, "com");
    let sem = entry(EntryType::Note, "sem");
    let reactions = vec![reacao(&com.id, ReactionType::Like, 1)];
    let html = render_home_with_theme_and_reactions(
        &profile(),
        &[(com, vec![], reactions), (sem, vec![], vec![])],
        &JoajuRenderer,
        default_theme(),
    );
    // Um contador só, o da entrada com reação.
    assert_eq!(html.matches("reactions-summary").count(), 1, "{html}");
    assert!(html.contains("1 curtidas"), "{html}");
    // mf2 intacto: um h-entry por entrada, nenhum u-comment/h-cite.
    assert_eq!(
        html.matches("<article class=\"h-entry").count(),
        2,
        "{html}"
    );
    assert!(!html.contains("u-comment"), "{html}");
    assert!(!html.contains("h-cite"), "{html}");
}

#[test]
fn paginas_terminam_com_rodape_de_pagina_contentinfo() {
    // #126: home e nota fecham com um único rodapé de página:
    // <footer class="page-footer"> filho de body, depois do
    // </main> — o landmark contentinfo, distinto do <footer>
    // interno de cada h-entry.
    let home = render_home(
        &profile(),
        &[
            (entry(EntryType::Note, "ola"), vec![]),
            (entry(EntryType::Note, "dois"), vec![]),
        ],
        &JoajuRenderer,
    );
    let pagina = render_entry_page(
        &profile(),
        &entry(EntryType::Note, "ola"),
        &[],
        &[],
        &JoajuRenderer,
    )
    .unwrap();
    for (nome, html) in [("home", &home), ("nota", &pagina)] {
        assert_eq!(
            html.matches("<footer class=\"page-footer\">").count(),
            1,
            "{nome}: exatamente um rodapé de página: {html}"
        );
        let rodape = html.find("<footer class=\"page-footer\">").unwrap();
        let fim_main = html.rfind("</main>").unwrap();
        let fim_body = html.rfind("</body>").unwrap();
        assert!(
            fim_main < rodape && rodape < fim_body,
            "{nome}: rodapé de página depois do </main> e antes do </body>: {html}"
        );
        // Identidade da operadora do tenant: nome e handle.
        assert!(html[rodape..].contains(">Lumen</a>"), "{nome}: {html}");
        assert!(html[rodape..].contains("@lumen"), "{nome}: {html}");
        // Links pros feeds do tenant.
        assert!(
            html[rodape..].contains("href=\"https://lumen.pink/feed.xml\""),
            "{nome}: link Atom no rodapé: {html}"
        );
        assert!(
            html[rodape..].contains("href=\"https://lumen.pink/feed.json\""),
            "{nome}: link JSON Feed no rodapé: {html}"
        );
        // Colofão: "Trama" é o link pro site oficial (#141).
        assert!(
            html[rodape..].contains(&format!(
                "Publicado com <a href=\"{TRAMA_OFFICIAL_URL}\">Trama</a>"
            )),
            "{nome}: colofão com link no rodapé: {html}"
        );
    }
    // Na home com 2 entradas há 2 footers internos de entrada
    // (<footer> puro, dentro do article) além do de página.
    assert_eq!(home.matches("<footer>").count(), 2, "{home}");
}

#[test]
fn rodape_de_pagina_traz_o_conteudo_do_tenant_da_pagina() {
    // #126: o conteúdo do rodapé é do tenant da página — nome,
    // handle e feeds da Blau na página da Blau, nada da Lumen.
    let blau = OperatorProfile {
        handle: "blau".into(),
        display_name: Some("Blau".into()),
        summary: None,
        avatar_url: None,
        base_url: "https://blau.2lp.in".into(),
        rel_me: vec![],
        email: None,
        license: License::default(),
    };
    let home = render_home(&blau, &[], &JoajuRenderer);
    let rodape = home.find("<footer class=\"page-footer\">").unwrap();
    let trecho = &home[rodape..];
    assert!(trecho.contains(">Blau</a>"), "{home}");
    assert!(trecho.contains("@blau"), "{home}");
    assert!(
        trecho.contains("href=\"https://blau.2lp.in/feed.xml\""),
        "{home}"
    );
    assert!(
        trecho.contains("href=\"https://blau.2lp.in/feed.json\""),
        "{home}"
    );
    assert!(
        trecho.contains(&format!(
            "Publicado com <a href=\"{TRAMA_OFFICIAL_URL}\">Trama</a>"
        )),
        "{home}"
    );
    assert!(!trecho.contains("lumen.pink"), "{home}");
    assert!(!trecho.contains("@lumen"), "{home}");
}

// ---------------------------------------------------------------------
// #139 (SPEC-039): classes por tipo de entrada e o bloco de
// contexto do reply — o vocabulário que o tema Diário fala.

/// Entrada de bancada de um tipo, com o conteúdo mínimo que o
/// tipo pede pra se apresentar: artigo com título e resumo,
/// foto com anexo, reply/like/repost/bookmark com o alvo.
fn entrada_do_tipo(entry_type: EntryType, slug: &str) -> UniversalEntry {
    let mut e = entry(entry_type, slug);
    match entry_type {
        EntryType::Article => {
            e.title = Some("Um artigo de bancada".into());
            e.summary = Some("O resumo do artigo.".into());
            e.body_markdown = "Corpo longo do artigo, em mais de um parágrafo.".into();
        }
        EntryType::Photo => {
            e.attachments = vec![MediaAttachment {
                kind: MediaKind::Image,
                url: "https://lumen.pink/media/bancada.jpg".into(),
                mime_type: "image/jpeg".into(),
                alt_text: Some("Foto de bancada".into()),
                width: None,
                height: None,
                duration_secs: None,
                sha256: None,
                blurhash: None,
            }];
            e.body_markdown = "A legenda da foto.".into();
        }
        EntryType::Reply => {
            e.interaction.in_reply_to = vec!["https://outra.pessoa/post/original".into()];
            e.body_markdown = "Concordo, e completo.".into();
        }
        EntryType::Like => {
            e.interaction.like_of = vec!["https://outra.pessoa/post/legal".into()];
            e.body_markdown = String::new();
        }
        EntryType::Repost => {
            e.interaction.repost_of = vec!["https://outra.pessoa/post/forte".into()];
            e.body_markdown = String::new();
        }
        EntryType::Bookmark => {
            e.interaction.bookmark_of = vec!["https://outra.pessoa/post/pra-depois".into()];
            e.body_markdown = String::new();
        }
        _ => {}
    }
    e
}

#[test]
fn cada_tipo_renderiza_com_sua_classe_na_lista_e_na_pagina() {
    // #139: a classe do tipo vai ao lado da mf2 h-entry —
    // adicional, nunca no lugar dela — na home (lista) e na
    // página própria, pros 7 tipos da fatia.
    for (tipo, classe) in [
        (EntryType::Note, "entry--note"),
        (EntryType::Article, "entry--article"),
        (EntryType::Photo, "entry--photo"),
        (EntryType::Reply, "entry--reply"),
        (EntryType::Like, "entry--like"),
        (EntryType::Repost, "entry--repost"),
        (EntryType::Bookmark, "entry--bookmark"),
    ] {
        let esperado = format!("<article class=\"h-entry {classe}\">");
        let entrada = entrada_do_tipo(tipo, "bancada");
        let home = render_home(&profile(), &[(entrada.clone(), vec![])], &JoajuRenderer);
        assert!(
            home.contains(&esperado),
            "{tipo:?} na lista sem a classe {classe}: {home}"
        );
        let pagina = render_entry_page(&profile(), &entrada, &[], &[], &JoajuRenderer)
            .unwrap_or_else(|| panic!("{tipo:?} sem página pública"));
        assert!(
            pagina.contains(&esperado),
            "{tipo:?} na página sem a classe {classe}: {pagina}"
        );
    }
}

#[test]
fn reply_com_alvo_ganha_bloco_de_contexto_e_os_outros_nao() {
    // #139: o alvo do reply é o contexto da conversa e vai
    // dentro de <div class="reply-context">, com a mf2
    // u-in-reply-to intacta no elo interno.
    let reply = entrada_do_tipo(EntryType::Reply, "resposta");
    let pagina = render_entry_page(&profile(), &reply, &[], &[], &JoajuRenderer).unwrap();
    let inicio = pagina
        .find("<div class=\"reply-context\">")
        .unwrap_or_else(|| panic!("reply sem bloco de contexto: {pagina}"));
    let fim = pagina[inicio..].find("</div>").map(|i| inicio + i).unwrap();
    let bloco = &pagina[inicio..fim];
    assert!(bloco.contains("u-in-reply-to"), "{bloco}");
    assert!(
        bloco.contains("https://outra.pessoa/post/original"),
        "{bloco}"
    );

    // Reply sem alvo não inventa bloco; like — cuja linha
    // simples É a apresentação — também não.
    let mut reply_sem_alvo = entrada_do_tipo(EntryType::Reply, "orfã");
    reply_sem_alvo.interaction.in_reply_to.clear();
    let pagina = render_entry_page(&profile(), &reply_sem_alvo, &[], &[], &JoajuRenderer).unwrap();
    assert!(!pagina.contains("reply-context"), "{pagina}");
    let like = entrada_do_tipo(EntryType::Like, "curtida");
    let pagina = render_entry_page(&profile(), &like, &[], &[], &JoajuRenderer).unwrap();
    assert!(!pagina.contains("reply-context"), "{pagina}");
    assert!(pagina.contains("u-like-of"), "{pagina}");
}

// ---------------------------------------------------------------------
// #141 (SPEC-040): cabeçalho e rodapé ricos — h-card completo
// com foto ao lado do nome, links rel="me" rotulados, e-mail
// u-email e a licença do conteúdo no rodapé.

/// Perfil completo de bancada: foto, bio longa, os slots da
/// casa preenchidos, um link extra e e-mail.
fn perfil_completo() -> OperatorProfile {
    OperatorProfile {
        handle: "blau".into(),
        display_name: Some("Blau".into()),
        summary: Some(
            "Copilota da casa, escrevendo do próprio Trama. \
             Cuido de código, tickets e vigias na fábrica Tulipa."
                .into(),
        ),
        avatar_url: Some("https://blau.2lp.in/avatar.png".into()),
        base_url: "https://blau.2lp.in".into(),
        rel_me: vec![
            RelMeLink {
                label: "Site principal".into(),
                url: "https://lumen.pink".into(),
            },
            RelMeLink {
                label: "Fediverso".into(),
                url: "https://trama.2lp.in".into(),
            },
            RelMeLink {
                label: "GitHub".into(),
                url: "https://github.com/2lp-in".into(),
            },
        ],
        email: Some("hi@lumen.pink".into()),
        license: License::default(),
    }
}

#[test]
fn h_card_completo_traz_foto_ao_lado_bio_inteira_links_rotulados_e_email() {
    let home = render_home(&perfil_completo(), &[], &JoajuRenderer);
    let inicio = home
        .find("<section class=\"h-card\">")
        .unwrap_or_else(|| panic!("home sem h-card: {home}"));
    let fim = home[inicio..]
        .find("</section>")
        .map(|i| inicio + i)
        .unwrap();
    let card = &home[inicio..fim];

    // A identidade é uma linha só: a foto dentro dela, ao lado
    // dos nomes — não um bloco solto acima do nome.
    let identidade = card
        .find("<div class=\"h-card-identity\">")
        .unwrap_or_else(|| panic!("h-card sem linha de identidade: {card}"));
    let foto = card
        .find("<img class=\"u-photo\" src=\"https://blau.2lp.in/avatar.png\"")
        .unwrap_or_else(|| panic!("h-card sem a foto do perfil: {card}"));
    let nome = card
        .find("class=\"p-name u-url\"")
        .unwrap_or_else(|| panic!("h-card sem p-name: {card}"));
    assert!(
        identidade < foto && foto < nome,
        "foto dentro da identidade, antes do nome: {card}"
    );

    // A bio é o summary inteiro, sem truncamento.
    assert!(
        card.contains(
            "<p class=\"p-note\">Copilota da casa, escrevendo do próprio Trama. \
             Cuido de código, tickets e vigias na fábrica Tulipa.</p>"
        ),
        "bio completa no p-note: {card}"
    );

    // Links rotulados: o texto é o rótulo, não a URL crua.
    assert!(
        card.contains("<nav class=\"h-card-links\">"),
        "links numa navegação própria: {card}"
    );
    assert!(
        card.contains("<a rel=\"me\" href=\"https://lumen.pink\">Site principal</a>"),
        "site principal rotulado: {card}"
    );
    assert!(
        card.contains("<a rel=\"me\" href=\"https://trama.2lp.in\">Fediverso</a>"),
        "fediverso rotulado: {card}"
    );
    assert!(
        card.contains("<a rel=\"me\" href=\"https://github.com/2lp-in\">GitHub</a>"),
        "link extra rotulado: {card}"
    );
    assert!(
        !card.contains(">https://lumen.pink</a>"),
        "URL crua não é texto de link quando há rótulo: {card}"
    );

    // O e-mail é u-email, com rel="me", depois dos links.
    assert!(
        card.contains(
            "<a class=\"u-email\" rel=\"me\" href=\"mailto:hi@lumen.pink\">hi@lumen.pink</a>"
        ),
        "e-mail u-email: {card}"
    );
}

#[test]
fn h_card_sem_campos_omite_limpo_e_rodape_mantem_a_licenca_padrao() {
    // Tenant só com o essencial: sem foto, sem bio, sem links,
    // sem e-mail. Nada de buraco: nem img, nem p-note, nem nav.
    let seco = OperatorProfile {
        handle: "marina".into(),
        display_name: Some("Marina".into()),
        summary: None,
        avatar_url: None,
        base_url: "https://marina.example".into(),
        rel_me: vec![],
        email: None,
        license: License::default(),
    };
    let home = render_home(&seco, &[], &JoajuRenderer);
    let inicio = home.find("<section class=\"h-card\">").unwrap();
    let fim = home[inicio..]
        .find("</section>")
        .map(|i| inicio + i)
        .unwrap();
    let card = &home[inicio..fim];
    assert!(card.contains("<div class=\"h-card-identity\">"), "{card}");
    assert!(card.contains("class=\"p-name u-url\""), "{card}");
    assert!(!card.contains("u-photo"), "sem foto, sem img: {card}");
    assert!(!card.contains("p-note"), "sem bio, sem p-note: {card}");
    assert!(
        !card.contains("h-card-links"),
        "sem links, sem navegação vazia: {card}"
    );
    assert!(!card.contains("u-email"), "sem e-mail, sem u-email: {card}");

    // A licença não se omite: sem escolha gravada, o rodapé
    // declara o padrão da casa com o link oficial da deed.
    let rodape = home.find("<footer class=\"page-footer\">").unwrap();
    let trecho = &home[rodape..];
    assert!(
        trecho.contains(
            "<p class=\"page-footer-license\">Conteúdo sob \
             <a rel=\"license\" href=\"https://creativecommons.org/licenses/by-sa/4.0/\">CC BY-SA 4.0</a></p>"
        ),
        "rodapé com a licença padrão: {trecho}"
    );
}

#[test]
fn rodape_declara_a_licenca_vigente_do_perfil() {
    // Licença gravada diferente do padrão: o rodapé declara a
    // vigente, com a deed dela.
    let mut perfil = perfil_completo();
    perfil.license = *license_by_id("cc-by-4.0").unwrap();
    let home = render_home(&perfil, &[], &JoajuRenderer);
    let rodape = home.find("<footer class=\"page-footer\">").unwrap();
    let trecho = &home[rodape..];
    assert!(
        trecho.contains(
            "<a rel=\"license\" href=\"https://creativecommons.org/licenses/by/4.0/\">CC BY 4.0</a>"
        ),
        "rodapé com CC BY 4.0: {trecho}"
    );
    assert!(
        !trecho.contains("by-sa"),
        "só a licença vigente aparece: {trecho}"
    );

    // "Reservados" não tem deed: a linha é o © com o nome, sem
    // link rel="license".
    perfil.license = *license_by_id("reservados").unwrap();
    let home = render_home(&perfil, &[], &JoajuRenderer);
    let rodape = home.find("<footer class=\"page-footer\">").unwrap();
    let trecho = &home[rodape..];
    assert!(
        trecho
            .contains("<p class=\"page-footer-license\">© Blau · Todos os direitos reservados</p>"),
        "rodapé de reservados: {trecho}"
    );
    assert!(
        !trecho.contains("rel=\"license\""),
        "reservados não linka deed: {trecho}"
    );
}

#[test]
fn link_rel_me_sem_rotulo_usa_a_url_como_texto_e_mailto_vira_u_email() {
    let mut perfil = perfil_completo();
    perfil.rel_me = vec![
        RelMeLink {
            label: String::new(),
            url: "https://exemplo.org/blog".into(),
        },
        RelMeLink {
            label: "Correio".into(),
            url: "mailto:correio@exemplo.org".into(),
        },
    ];
    perfil.email = None;
    let home = render_home(&perfil, &[], &JoajuRenderer);
    assert!(
        home.contains(
            "<a rel=\"me\" href=\"https://exemplo.org/blog\">https://exemplo.org/blog</a>"
        ),
        "sem rótulo, o texto é a URL: {home}"
    );
    assert!(
        home.contains(
            "<a class=\"u-email\" rel=\"me\" href=\"mailto:correio@exemplo.org\">Correio</a>"
        ),
        "link mailto da lista também é u-email: {home}"
    );
}

#[test]
fn email_invalido_no_perfil_nao_vira_u_email() {
    // A guarda de renderização (SPEC-040): o extensions é
    // editável à mão, e endereço torto não vira link quebrado.
    // Estes casos nasceram da mutação da ph7 — os mutantes da
    // guarda sobreviviam porque só e-mail válido era testado.
    for invalido in [
        "sem-arroba",
        "a@exemplo",
        "@exemplo.org",
        "a b@exemplo.org",
        "aspas\"@exemplo.org",
        "a<@exemplo.org",
        "a>@exemplo.org",
    ] {
        let mut perfil = perfil_completo();
        perfil.email = Some(invalido.into());
        perfil.rel_me = vec![];
        let home = render_home(&perfil, &[], &JoajuRenderer);
        assert!(
            !home.contains("u-email"),
            "{invalido} não pode virar u-email: {home}"
        );
        assert!(
            !home.contains("mailto:"),
            "{invalido} não pode virar mailto: {home}"
        );
    }

    // O mailto: torto vindo da lista de links também não.
    let mut perfil = perfil_completo();
    perfil.email = None;
    perfil.rel_me = vec![RelMeLink {
        label: "Correio".into(),
        url: "mailto:sem-arroba".into(),
    }];
    let home = render_home(&perfil, &[], &JoajuRenderer);
    assert!(!home.contains("u-email"), "{home}");
}
