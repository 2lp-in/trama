SPEC-004: Adapter IndieWeb (crates/trama-adapter-indieweb)
Status: Especificado
Crate: crates/trama-adapter-indieweb
Dependência única interna: trama-core
1. Modelo Mental da IndieWeb (Web Aberta, Microformats2 e POSSE)
A IndieWeb parte da premissa de que seu próprio domínio (https://lumen.pink) é a sua identidade e o seu lugar principal de publicação (POSSE: Publish on Own Site, Syndicate Elsewhere):

Microformats2 (mf2): em vez de depender de APIs proprietárias ou schemas pesados em JSON-LD para leitura pública, o HTML das páginas usa classes semânticas simples (h-entry, h-card, h-event, h-cite, p-name, p-summary, e-content, u-url, u-in-reply-to, u-like-of, u-repost-of, u-bookmark-of, p-rsvp, p-location, p-category, u-syndication).
Micropub: protocolo HTTP padrão (W3C) para clientes externos (apps móveis, scripts CLI, editores) criarem, atualizar ou excluírem posts no seu site enviando JSON ou multipart/form-data com token Bearer (ADR-005).
Webmention: protocolo HTTP padrão (W3C) de notificação entre URLs na web. Quando um post seu cita, responde, curte ou reposta uma URL externa, seu servidor envia um POST para o endpoint de Webmention da URL de destino. Quando alguém na web publica algo apontando para uma URL sua, o servidor dessa pessoa envia um POST (source e target) para o seu endpoint /webmention.
2. Post Type Discovery (Localizado no Adapter IndieWeb)
Conforme o ADR-003, o algoritmo de Post Type Discovery fica dentro de crates/trama-adapter-indieweb (nunca no trama-core), convertendo payloads de entrada (Micropub ou h-entry parseado) para o enum EntryType já tipado do UniversalEntry:

Presença de rsvp (p-rsvp): se houver valor yes, no, maybe ou interested (e geralmente in-reply-to) -> EntryType::Rsvp (rsvpStatus preenchido).
Presença de in-reply-to (u-in-reply-to): se não for rsvp -> EntryType::Reply (inReplyTo preenchido).
Presença de like-of (u-like-of): se não houver corpo textual relevante e houver like-of -> EntryType::Like (likeOf preenchido).
Presença de repost-of (u-repost-of): se houver repost-of -> EntryType::Repost (repostOf preenchido).
Presença de bookmark-of (u-bookmark-of): se houver bookmark-of -> EntryType::Bookmark (bookmarkOf preenchido).
Presença de read-of / listen-of / watch-of / checkin: mapeia respectivamente para EntryType::Read, EntryType::Listen, EntryType::Watch ou EntryType::Checkin.
Presença de name (p-name) sem ser nota curta: se tiver título explícito distinto do início do conteúdo e corpo longo -> EntryType::Article (ou EntryType::Event se contiver start / dt-start).
Fallback padrão: micro-postagem sem título formal -> EntryType::Note.
3. Mapeamento de Saída (UniversalEntry -> Micropub JSON e HTML mf2)
Campo UniversalEntry
Propriedade Micropub (JSON)
Classe HTML Microformats2 (mf2)
Raiz da entrada
type: ["h-entry"]
class="h-entry"
title
properties.name: ["..."]
class="p-name"
summary
properties.summary: ["..."]
class="p-summary"
body (convertido de Markdown)
properties.content: [{ "html": "..." }]
class="e-content"
published_at
properties.published: ["..."]
<time class="dt-published" datetime="...">
canonical_url
properties.url: ["..."]
<a class="u-url" href="...">
attachments (photo / audio / video)
properties.photo / audio / video
<img class="u-photo" src="..." alt="..."> / <audio class="u-audio" ...>
taxonomy.tags
properties.category: ["..."]
<a class="p-category" href="/tags/...">
interaction.in_reply_to
properties["in-reply-to"]: ["..."]
<a class="u-in-reply-to" href="...">
interaction.like_of
properties["like-of"]: ["..."]
<a class="u-like-of" href="...">
interaction.repost_of
properties["repost-of"]: ["..."]
<a class="u-repost-of" href="...">
interaction.bookmark_of
properties["bookmark-of"]: ["..."]
<a class="u-bookmark-of" href="...">
interaction.rsvp_status
properties["rsvp"]: ["yes|no|maybe|interested"]
<data class="p-rsvp" value="...">
location
properties.location: [{ "type": ["h-card"], ... }]
<span class="p-location h-card">
taxonomy.syndication
properties.syndication: ["..."]
<a class="u-syndication" rel="syndication" href="...">
4. Fluxo de Webmentions (Saída e Entrada -> UniversalReaction)
Webmention de Saída (Outbound)
Quando uma entrada local é publicada/sindicalizada, o adapter extrai URLs de destino de interaction (in_reply_to, like_of, repost_of, bookmark_of, read_of, listen_of, watch_of) e links relevantes no corpo.
Para cada URL alvo (respeitando anti-SSRF do ADR-004):
Faz GET ou HEAD na URL alvo para descobrir o endpoint de Webmention via cabeçalho HTTP Link: <...>; rel="webmention" ou tag HTML <link rel="webmention" href="..."> / <a rel="webmention" href="...">.
Se encontrado, envia POST (application/x-www-form-urlencoded) com source={entry.canonical_url} e target={alvo_url}.
Webmention de Entrada (Inbound -> UniversalReaction)
Endpoint POST /webmention recebe source e target (validando que ambos são URLs http/https válidas e que target pertence ao domínio da instância).
Enfileira verificação assíncrona (respeitando limite de 512 KB, timeout de 5s e bloqueio de IPs privados/loopback conforme ADR-004).
Faz GET em source e parseia microformats2 (mf2):
Verifica se há referência explícita a target (em u-in-reply-to, u-like-of, u-repost-of, u-bookmark-of ou a[href]). Se não houver link real para target, descarta.
Mapeia para ReactionType:
u-like-of -> ReactionType::Like
u-repost-of -> ReactionType::Repost
u-in-reply-to -> ReactionType::Reply
u-bookmark-of -> ReactionType::Bookmark
Menção/citação genérica -> ReactionType::Reply (ou Quote).
Persiste via ReactionIngestor com protocol = "webmention" e external_id = source_url (permitindo re-verificação e remoção em caso de 410 Gone).
5. Armadilhas e Decisões para a Natasha
Não confiar cegamente no POST /webmention: qualquer pessoa pode mandar um POST apontando um source falso para o seu endpoint. A reação só é válida após o servidor buscar source por fora e confirmar o link para target.
Evitar eco de comentários na página pública: ao renderizar reactions no HTML da postagem, usar marcação de comentário (u-comment h-cite), nunca repetir h-entry de nível superior para reações de terceiros (ADR-004).
Resolução de URLs relativas em source: ao inspecionar o HTML de source em uma Webmention, resolver href relativo contra a URL base de source antes de comparar com target.

## 6.1. Cabeçalho h-card da operadora (ticket #123, 2026-12-29)

O cartão do topo (`render_h_card`) mostra o nome da operadora uma única
vez: o `p-name` (com `u-url` para a home) é sempre emitido. O apelido
(`p-nickname`, o handle) só entra no markup quando for diferente do
nome exibido — comparação após aparar espaços, sem distinguir
maiúsculas de minúsculas (ex.: nome "Blau" e handle "blau" são o mesmo
rótulo e não se repetem; nome "Lumen Müller" e handle "lumen" são
distintos e os dois aparecem). Sem `display_name`, o nome exibido é o
próprio handle, logo o `p-nickname` nunca é emitido nesse caso. A
regra vale para a home e para as páginas de entrada, que compartilham
o mesmo `render_h_card`. O mf2 segue válido: `p-name` presente sempre;
`p-nickname` presente apenas quando exibido.

## 6.2. Contador de reações na lista de posts (ticket #125, 2026-12-29)

A home (`h-feed`) exibe, dentro de cada `h-entry` listável, a sua linha
de contadores de reações — a mesma linha `reactions-summary` da página
da entrada, com o mesmo texto e a mesma ordem de contagem (curtidas,
respostas, reposts, citações, bookmarks, menções, rsvps). A formatação
do texto nasce de uma única função compartilhada
(`reactions_summary_text`), usada tanto pelo bloco completo de
reações da página da entrada (`render_reactions`) quanto pela linha
da lista: nada de duplicar a formatação dos contadores.

Na lista, a linha é um elo para a âncora de reações da página da
entrada: `<p class="reactions-summary"><a href="{canônica}#reactions">`
`{texto}</a></p>`, emitida dentro do `h-entry`, depois do `<footer>`
da entrada. Ela não carrega a lista de reações (`u-comment h-cite`)
nem cria um segundo `h-entry` — o mf2 da lista segue intacto, com um
`h-entry` por entrada listável.

**Decisão sobre entrada sem reações: a linha é omitida.** Entrada sem
nenhuma reação viva não exibe linha zerada na lista. Motivo: a linha
zerada em toda entrada sem reação é ruído visual na leitura da home
e não informa nada além da ausência, que a própria omissão já
comunica; a página da entrada continua exibindo o bloco completo,
com a linha zerada, porque lá o bloco é o destino da âncora. A regra
vale para os três temas (Casa, Maré e Mata), porque a linha nasce na
renderização compartilhada, não na folha de cada tema.

Fluxo de dados: o servidor, no handler da home, busca as reações de
cada entrada pela mesma caixa unificada (`unified_inbox`) que a
página da entrada consome — mesma consulta, mesmos critérios de
visibilidade pública — e entrega as reações ao lado da entrada e dos
seus registros de sindicação. As variantes novas da renderização são
`render_home_with_reactions` e
`render_home_with_theme_and_reactions`; `render_home` e
`render_home_with_theme` seguem como atalhos sem reações (lista
vazia por entrada), preservando os chamadores existentes.

## 6.3. Rodapé de página — colofão (ticket #126, 2026-12-29)

Toda página pública fecha com um rodapé de página, emitido pelo
`page_shell` — a estrutura compartilhada da home, das páginas de
entrada e de qualquer página futura montada no shell (arquivo
incluído). O rodapé é um `<footer class="page-footer">` filho direto
de `<body>`, depois do `</main>`: por estar fora de qualquer
`<article>`/`<section>`, ele é o landmark `contentinfo` da página.
Ele se distingue dos rodapés internos de entrada — `<footer>` sem
classe dentro de cada `<article class="h-entry">`, com
`dt-published`/`p-author` daquela entrada — que são escopo do artigo
e nunca viram `contentinfo`. Há exatamente um rodapé de página por
página, mesmo com várias entradas na home.

Conteúdo, sempre do tenant da página (do `OperatorProfile`):

- identidade da operadora: o nome exibido (a mesma regra do §6.1 —
  `display_name` ou, na falta, o handle) ligando para a home do
  tenant, seguido do handle como `@<handle>`;
- links pros feeds do tenant: `{base}/feed.xml` (Atom) e
  `{base}/feed.json` (JSON Feed), os mesmos destinos que o `<head>`
  anuncia com `rel="alternate"`;
- a linha de colofão: `Publicado com Trama`.

O rodapé não é `h-card` nem `h-entry`: nenhuma classe mf2 nova, e o
mf2 existente (h-card do cabeçalho, h-feed/h-entry do miolo) não
muda. A pele vem das variáveis do tema: a folha estrutural
compartilhada ganha a regra `.page-footer`, que só lê
`var(--trama-*)` (espaçamento de bloco e a cor do elo), igual para
todos os temas — tema nenhum emite HTML.

## 6.4. Reações da página da entrada agrupadas por tipo (ticket #124, 2026-12-29)

O bloco de reações da página da entrada (`render_reactions`, dentro de
`<section id="reactions">`) deixa de despejar todas as reações numa
`<ul class="reactions">` única. Em seu lugar, um `<details>` por tipo
de reação **com ao menos uma reação viva**, na mesma ordem canônica
da linha de resumo (§6.2): curtidas, respostas, reposts, citações,
bookmarks, menções, rsvps. Tipo sem reação não ganha grupo vazio —
mesmo critério de omissão da linha zerada na lista (§6.2): grupo vazio
é ruído e a ausência já comunica.

Estrutura de cada grupo:

```html
<details class="reactions-group" data-reaction-type="like">
<summary>13 curtidas</summary>
<ul class="reactions">
<li class="u-comment h-cite">…</li>
</ul>
</details>
```

- `data-reaction-type` é o `ReactionType::as_str()` do tipo
  (`like`, `reply`, `repost`, `quote`, `bookmark`, `mention`, `rsvp`).
- O texto do `<summary>` é `{contador} {rótulo plural}` — ex.:
  "13 curtidas", "2 respostas", "1 reposts". Contador e rótulo saem
  da **mesma fonte** da linha de resumo: a contagem por tipo e os
  rótulos plurais vivem num único lugar (`reaction_counts` /
  `reaction_plural_label`), do qual tanto `reactions_summary_text`
  (a linha inteira, §6.2) quanto cada `<summary>` derivam. Nenhuma
  formatação de contador é duplicada.
- **Abertura inicial:** só o grupo de respostas (`reply`) nasce
  aberto, com o atributo `open` no `<details>` — comentários e
  respostas são conversa e a página os mostra de imediato. Curtidas
  e todos os demais tipos nascem fechados: a nota com muitas
  reações abre enxuta e cada tipo expande no clique.
- Sem JavaScript: `<details>`/`<summary>` são HTML puro, coerentes
  com a regra de zero JS obrigatório nas páginas públicas. A regra
  vale para os três temas (Casa, Maré e Mata), porque os grupos
  nascem na renderização compartilhada, não na folha de cada tema.

A linha de resumo no topo do bloco
(`<p class="reactions-summary">`) **permanece**, com o texto
compartilhado de sempre: ela é o panorama que os contadores dos
`<summary>` detalham, e os dois têm de bater — mesma contagem, mesma
ordem, mesmos rótulos. Sem nenhuma reação, o bloco segue como hoje:
só a linha zerada, sem nenhum `<details>`.

O mf2 das reações se mantém **dentro** dos grupos: cada reação segue
como `<li class="u-comment h-cite">`, com autor `p-author h-card`,
`reaction-kind`, `reaction-origin`, conteúdo sanitizado e
`dt-published` inalterados — nunca `h-entry`. Agrupar não reordena
dentro do tipo: a ordem de chegada das reações de um mesmo tipo é
preservada. A home/lista (§6.2) não muda: ela só exibe a linha de
contadores com elo para a âncora, sem grupos.

## 6. Estado de implementação (ticket #7, 2026-12-13)

Webmention entrada e saída implementados. Divergências conscientes desta
spec, registradas para a Natasha: o protocolo gravado é `indie_web` (nome
canônico do core), não `webmention`; menção genérica vira
`ReactionType::Mention` e `p-rsvp` vira `ReactionType::Rsvp`, em vez de
achatar tudo em reply/quote; timeout de fetch é 10s (spec dizia 5s) com o
mesmo teto de 512 KB. Anti-SSRF: conexão pinada no IP validado, todos os
IPs do DNS validados, redirect revalidado salto a salto, proxy de ambiente
desligado. Tombstone de menção removida é permanente: link de volta não
ressuscita a reação (decisão herdada do ticket #4).
