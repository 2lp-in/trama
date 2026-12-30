# SPEC-039: Galeria de temas — mecanismo, tema da casa e escolha por tenant

Ticket #117 (fase 1 dos temas), desenho fechado no ticket #108
(decisões 1–6 da Lumen, 2026-12-27, e requisitos R1–R3). Esta
SPEC cobre o **ciclo A**: o mecanismo de temas, o tema **da
casa** como primeiro tema registrado e a escolha da operadora
no painel, gravada por tenant. O **ciclo B** (tema Maré,
terceiro tema e a inspeção visual completa nos 3 temas) é
encargo separado sobre este mecanismo, sem mudança de
contrato — os dois temas dele estão na seção "Os temas do
ciclo B" abaixo.

## Contexto

A SPEC-029 embutiu uma folha única (`DEFAULT_CSS` no
`page_shell` do adapter IndieWeb) e recusou personalização por
tenant "nesta fatia" — o defeito era a ausência total de
estilo. O ticket #86/#108 registra que aquela recusa não era
uma decisão sobre temas como funcionalidade. A fase 1 dos
temas (#117) revisita a recusa: nasce a galeria de temas
embutidos, escolhidos pela operadora por tenant.

## Contrato

### Tema é só pele (Decisão 2 do #108)

- Um tema é um conjunto de **variáveis CSS** (cor, fonte,
  espaçamento) em duas variantes — clara em `:root` e escura
  em `@media (prefers-color-scheme: dark)` — sobre a **mesma
  estrutura HTML** para todos os temas.
- A estrutura tem uma folha só, compartilhada: as regras de
  layout e de componentes leem as variáveis (`var(--trama-*)`)
  e não conhecem tema nenhum. O que muda entre temas é só o
  bloco de variáveis emitido na folha.
- **R1 (mf2 inviolável):** o HTML renderizado — elementos,
  classes microformats2, landmarks — é **idêntico** entre
  temas; só o conteúdo do `<style>` muda. Nenhum tema emite
  HTML, classe ou atributo próprios.
- A folha segue embutida no `<style>` do `<head>`, como na
  SPEC-029: sem rota `/style.css`, sem `<link
  rel="stylesheet">`, sem `@import`, **zero chamadas
  externas** e **zero JavaScript** nas páginas públicas.

### Registro de temas (galeria embutida)

- O registro mora no adapter IndieWeb (`themes.rs`): lista
  fechada de temas embutidos no binário, cada um com `id`
  estável (é o que se grava por tenant), nome, descrição e os
  dois conjuntos de variáveis (clara/escura).
- Neste ciclo o registro nasce com um tema só, o **da casa**
  (`id = "casa"`); a estrutura já é a que os temas do ciclo B
  (Maré e o terceiro) entram — tema novo é entrada nova no
  registro, sem tocar em resolução, painel nem renderização.
- Tema pode declarar fonte própria hospedada no Trama
  (Decisão 5 do #108, só licença aberta/CC) numa fase futura;
  neste ciclo nenhum tema traz fonte — a pilha é a do sistema.

### O tema da casa

- O visual da SPEC-029 vira o tema `casa` e é o **padrão de
  todo tenant sem escolha**: mesma pilha de fontes do sistema,
  largura de leitura de 42rem, entrelinha 1.6, espaçamentos e
  a variante escura de hoje (`#16181d`/`#e8e8e8`/`#8ab4f8`).
- Na variante clara, fundo/texto/link usam as cores de
  sistema do navegador (`Canvas`/`CanvasText`/`LinkText`) —
  que são exatamente os padrões que vigoravam sem regra
  nenhuma, agora nomeados como variáveis do tema.
- Foco visível entra na folha estrutural (`:focus-visible`),
  requisito R2 adotado no #108: vale para todos os temas,
  porque mora na estrutura, não na pele.

### Os temas do ciclo B: Maré e Mata

O ciclo B completa a galeria inicial (Decisão 6 do #108) sem
mudar contrato nenhum desta SPEC: tema novo é entrada nova no
registro, com as mesmas variáveis e a mesma folha estrutural.
A galeria passa a listar, nesta ordem: **da casa**, **Maré**,
**Mata**.

**Maré** (`id = "mare"`) — o tema da Blau: azuis profundos com
um acento quente, pensado pra leitura longa e noturna. A cor
de link é o acento (âmbar queimado na clara, âmbar quente na
escura); a pilha de fontes é a serifa do sistema (Georgia,
Palatino e a genérica `serif` — fonte do sistema, nenhuma
hospedada e nenhuma chamada externa, na Decisão 5), coluna de
40rem e entrelinha 1.75, a mais folgada da galeria, pro olho
descansar na leitura longa. Clara: fundo `#edf3f6` (azul
pálido de maré cheia), texto `#0e2a3f` (marinho profundo),
link `#9c4400`. Escura: fundo `#081826` (azul abissal), texto
`#d9e8f2` (espuma pálida), link `#ffb35c`.

**Mata** (`id = "mata"`) — o terceiro tema, de concepção da
Blau neste ciclo: os verdes da mata, o contraponto quente e
terroso dos azuis da Maré. Pilha sans do sistema (a mesma
família da casa), coluna de 44rem e entrelinha 1.65. Clara:
fundo `#f2f6ee` (folha pálida), texto `#1c3320` (verde
profundo), link `#0f5a2a`. Escura: fundo `#0b1a10` (mata
noturna), texto `#dcede2`, link `#93d99a`.

**Acessibilidade medida (R2 do #108).** O contraste dos dois
temas foi calculado pela fórmula WCAG 2.x sobre as variáveis
registradas, nas duas variantes, incluindo o rodapé de
sindicação (`.syndication`: texto a 75% de opacidade sobre o
fundo, em 0.875em — a mistura também precisa passar de 4.5):

| tema/variante | texto/fundo | link/fundo | sindicação/fundo |
|---|---|---|---|
| Maré clara | 13.19 | 5.79 | 6.23 |
| Maré escura | 14.35 | 10.14 | 8.45 |
| Mata clara | 12.43 | 7.63 | 5.80 |
| Mata escura | 14.75 | 10.80 | 8.66 |

Tudo acima do AA (4.5) com margem. A suíte do adapter
recomputa estas razões a partir das variáveis do registro e
falha abaixo de 4.5: o aceite do R2 é teste, não promessa. (A
variante clara da casa usa as cores de sistema do navegador —
`Canvas`/`CanvasText`/`LinkText` — e não entra na conta; é o
comportamento herdado da SPEC-029.)

### O tema Caderno (#128): a referência da casa

O **Caderno** (`id = "caderno"`) é o quarto tema da galeria
e a **referência visual da casa**: a página de um livro bem
editado como régua — papel branco de verdade, tinta preta,
**um acento só**, entrelinha generosa, títulos em versalete,
fio fino separando os posts e colofão no rodapé (o colofão é
estrutura compartilhada, do #126; aqui ele ganha a página
desenhada contra ele). A galeria passa a listar, nesta
ordem: **da casa**, **Maré**, **Mata**, **Caderno**.

**Paletas exatas.** Clara: fundo `#ffffff` (papel branco de
verdade), texto `#16130e` (tinta preta quente), acento
`#7f1d1d` (carmim de editor — é a cor do link, o único
acento do tema). Escura: fundo `#171512` (papel escuro
quente), texto `#ede8dc` (tinta clara de papel), acento
`#e39a87`. O acento é **um só nas duas variantes** — o mesmo
carmim; na escura ele vai aclarado porque o carmim da clara
sobre o papel escuro cai abaixo do AA (o matiz e o papel do
acento são os mesmos, muda a luminosidade que o contraste
exige). Pilha de fontes **só do sistema**, serifa de livro:
`"Iowan Old Style", "Palatino Linotype", "Book Antiqua",
Palatino, Georgia, serif` — nenhuma hospedada, nenhuma
chamada externa. Coluna de **38rem** (a mais estreita da
galeria, a de livro), entrelinha **1.8** (a mais generosa),
`padding` 1.25rem, `block-gap` 2rem, `paragraph-gap` 1rem.

**Extensão mínima do modelo de variáveis.** O modelo atual
não tinha como expressar dois traços do Caderno, e os dois
entram como variáveis novas com fallback que **não muda os
temas existentes**:

- `--trama-heading-caps`: lida pela folha estrutural em
  `h1, h2, h3 { font-variant-caps: var(--trama-heading-caps,
  normal) }`. Só o Caderno a declara (`small-caps`, o
  versalete dos títulos); os demais temas seguem em `normal`
  pelo fallback, sem declarar nada.
- `--trama-rule`: a cor do fio fino entre posts, lida pela
  folha estrutural em `article + article { border-top: 1px
  solid var(--trama-rule, transparent) }`. O Caderno declara
  `#d9d2c2` na clara e `#3d382f` na escura (fio decorativo,
  não é texto — não entra na conta do AA); os demais temas
  ficam com o fio transparente pelo fallback (o separador
  estrutural compartilhado é frente do #127; quando ele
  pousar, esta variável é a pele que o colore aqui).

**Acessibilidade medida (R2 do #108).** Contraste calculado
pela fórmula WCAG 2.x sobre as variáveis registradas, nas
duas variantes, incluindo a sindicação (mistura a 75%):

| tema/variante | texto/fundo | link/fundo | sindicação/fundo |
|---|---|---|---|
| Caderno clara | 18.52 | 10.02 | 8.30 |
| Caderno escura | 14.91 | 8.02 | 8.74 |

Tudo acima do AA (4.5) com margem. A suíte do adapter
recomputa estas razões a partir das variáveis do registro e
falha abaixo de 4.5 — com o Caderno, as variantes hex
medidas passam de 5 para 7.

### Escolha por tenant (Decisão 3 do #108)

- A palavra final é a **escolha da operadora no painel web**
  (`/admin/theme`): a página lista a galeria (nome, descrição
  e amostras de cor das duas variantes), marca o tema vigente
  e grava a escolha do formulário (sessão + CSRF, como todo o
  painel). Tema fora do registro é recusado com 422 e nada se
  grava.
- A escolha grava **por tenant**, no banco do próprio tenant
  (tabela `tenant_settings`, migração 16, chave `theme`) — o
  mesmo molde das demais configurações que vivem no banco do
  tenant (perfil do actor, autenticação da operadora). Banco
  de um tenant não é visível ao outro: a escolha não vaza.
- O `tenant.toml` pode declarar `theme = "<id>"` como **valor
  inicial** (no máximo isso, Decisão 3): vale enquanto não há
  escolha gravada no painel. Id desconhecido no `tenant.toml`
  é erro nomeado na descoberta do tenant (fail-fast, como as
  demais travas do arquivo).
- **Resolução do tema vigente**, nesta ordem: escolha gravada
  no banco do tenant → valor inicial do `tenant.toml` →
  tema da casa. Id gravado que o registro não conhece (só
  alcançável por escrita fora do painel) cai no tema da
  casa: a página pública nunca quebra por causa da pele.
- Âmbito: o tema vale para as **páginas públicas** do tenant
  (home e página de entrada, as que o `page_shell` monta). O
  painel da operadora mantém a folha própria dele — ele é
  ferramenta de operação, não a vitrine do tenant (a pergunta
  4 do #108 segue aberta para o painel; o mínimo fechado é o
  site público).

### Separação entre entradas da lista (ticket #127, 2026-12-29)

Na home, os `article.h-entry` se sucediam dentro do `main.h-feed`
só com a margem de bloco (`--trama-block-gap`): lia-se uma tripa
contínua, sem fronteira perceptível entre um post e o próximo.
A separação é **estrutura**, não pele — por isso mora na folha
estrutural compartilhada (`STRUCTURAL_CSS` em `themes.rs`), a
mesma para todos os temas, e vale para a home e para qualquer
página de arquivo/lista que reuse o `h-feed` e o `page_shell`:

- A regra é `.h-feed .h-entry + .h-entry`: toda entrada que
  sucede outra na lista ganha `border-top` com a variável
  `--trama-separator` e respiro com `padding-top` de
  `--trama-block-gap` (somado à margem que já existia). A
  primeira entrada não ganha linha — a linha separa posts,
  não decora o topo da lista.
- `--trama-separator` carrega a **regra completa** da linha
  (largura, estilo e cor, ex.: `1px solid #…`): é assim que
  cada tema varia cor e peso da separação por uma variável
  só, sem tocar na folha estrutural. Todo tema da galeria a
  define nas **duas variantes** (clara em `:root`, escura no
  bloco `prefers-color-scheme: dark`).
- A regra estrutural declara fallback
  (`var(--trama-separator, 1px solid var(--trama-fg))`): um
  tema — presente ou futuro — que não defina a variável ainda
  separa as entradas, com a cor do próprio texto. Separação
  ausente por esquecimento de variável é o defeito do #127 e
  não pode voltar em silêncio.
- A página de entrada individual **não** ganha a regra: ela
  tem um `h-entry` só, fora de `h-feed`; a regra é da lista.
- O HTML não muda: nenhum elemento, classe ou atributo novo
  (R1 segue valendo) — só o conteúdo do `<style>`.

Decisões recusadas neste desenho:

- **Elemento separador no HTML** (`<hr>` entre artigos, emitido
  pelo render) — recusado: mudaria a estrutura mf2 e o HTML
  entre temas continuaria igual, mas a lista passaria a carregar
  marcação só de apresentação; o irmão adjacente em CSS resolve
  sem tocar em `render.rs` nem no contrato mf2.
- **Só aumentar a margem** — recusado: margem de bloco já era o
  estado atual e foi exatamente o que não bastou; sem uma
  regra visível, a fronteira segue ambígua, sobretudo entre um
  post curto e o seguinte.
- **Cor/peso fixos na folha estrutural** — recusado: a linha é
  fronteira visível em toda página e cada tema tem paleta
  própria nas duas variantes; fixar a cor na estrutura faria a
  linha destoar (ou sumir) em algum tema. A estrutura fixa a
  *existência* da separação; o tema dá a *aparência* dela.

Aceite do #127: testes do adapter provam, para **cada** tema
da galeria, que `--trama-separator` está definida nas duas
variantes e que a home renderizada com 3+ entradas carrega a
regra `.h-feed .h-entry + .h-entry` com `border-top` pela
variável (com fallback) e o respiro. A fronteira em si — 3
temas × clara/escura × desktop/celular — é conferida na
inspeção visual das páginas servidas, fora da suíte.

### Classes por tipo de entrada e o tema Diário (ticket #139, 2026-12-30)

Decisão da Lumen: o piloto dos "temas mais complexos" não é a
pele ousada — é o **blog clássico da era inicial do WordPress**
(a era Kubrick): um tema bonito, **lista sincera** em ordem
cronológica e **um tipo de página para cada tipo de post**, no
espírito dos templates por tipo e dos *post formats*. Hoje os
7 tipos da fatia (note, article, photo, reply, like, repost,
bookmark) se apresentam todos iguais, na lista e na página.

**Vocabulário na base.** Como o separador do #127, a língua
nasce na estrutura, não no tema:

- `render_entry_fragment` carimba a classe do tipo ao lado da
  mf2: `<article class="h-entry entry--photo">`, com o tipo de
  `EntryType::as_str` (`entry--note`, `entry--article`,
  `entry--photo`, `entry--reply`, `entry--like`,
  `entry--repost`, `entry--bookmark` — e os demais tipos do
  modelo, pela mesma derivação genérica). Vale na lista e na
  página própria, porque os dois reusam o fragmento.
- As classes são **adicionais**: nenhuma mf2 muda, sai ou é
  substituída (R1 segue valendo — fora o `<style>`, o HTML é
  idêntico entre temas; a classe é da estrutura, igual pra
  todos).
- Os temas atuais **não** estilizam as classes novas: a
  apresentação deles é byte a byte a de hoje. A folha
  estrutural compartilhada **não** ganha regras por tipo —
  regra por tipo na folha única mudaria todos os temas, e
  tratamento por tipo é escolha de cada tema.

**O bloco de contexto do reply nasce na base.** Hoje o alvo
de qualquer interação é um `<p>` solto no fluxo ("Em resposta
a:", "Curtiu:", …), igual para todos os tipos. Para o reply,
o alvo é o contexto da conversa e precisa de um gancho
próprio: quando a entrada é `reply` e tem alvo, os elos
`u-in-reply-to` vão dentro de `<div class="reply-context">`.
Nenhuma mf2 nova nasce (a mf2 segue no `<a>` interno); like,
repost e bookmark mantêm a linha simples — a linha **é** a
apresentação deles. Recusado: embutir o conteúdo do alvo
(buscar o post respondido e citá-lo) — o render é puro e sem
rede; o bloco é só o elo, como já era, agora com nome.

**Tema ganha regras próprias.** Evolução medida do "tema é só
pele": o `Theme` ganha um bloco de **regras próprias do tema**
(`extra_css`), emitido depois da folha estrutural. Nos temas
atuais o bloco é vazio e a folha emitida é idêntica à de
hoje. As regras de um tema só podem mirar as classes da base
(mf2, classes por tipo e componentes nomeados como
`reply-context`, `page-footer`, `reactions`): nada de HTML
novo, recurso externo ou JavaScript. É o mínimo de
complexidade que o piloto pede — a pele ganha sintaxe, não
estrutura.

**O tema Diário** (id `diario`, 5º da galeria; batizado pela
Lumen em 2026-12-30 — o desenho nasceu com o slug provisório
`classico`, aposentado no batismo):

- Identidade: o blog clássico — pilha sans da era
  (`"Lucida Grande", "Lucida Sans Unicode", Verdana,
  system-ui, sans-serif`), coluna de 40rem, entrelinha 1.7,
  respiro generoso entre blocos (2rem) e o azul clássico de
  link `#21759b` na variante clara.
- Paletas **medidas** (WCAG 2.x, a conta da suíte do
  adapter): clara — fundo `#fcfcfa`, texto `#191919`
  (17.12:1), link `#21759b` (5.01:1), sindicação a 75%
  (7.62:1); escura — fundo `#0f141a`, texto `#e8ebee`
  (15.46:1), link `#7fb6d9` (8.45:1), sindicação a 75%
  (8.99:1). Separador nas duas variantes, como manda o
  contrato do #127: `1px solid #c9cfd6` na clara,
  `1px solid #33424f` na escura.
- Tratamentos por tipo, nas regras próprias dele:
  - **article** — título `p-name` grande (2.1em, serifa
    Georgia) e `p-summary` em destaque: página de artigo.
  - **note** — texto direto, corpo levemente maior: a nota
    é a unidade básica do rio.
  - **photo** — a foto ocupa a coluna inteira na lista; na
    página própria, **sangra até a borda** do respiro da
    página (`width: calc(100% + 2 * var(--trama-padding))`,
    `max-width: none`, margem negativa): a foto domina a
    página, legenda e reações quietas embaixo.
  - **reply** — o `.reply-context` vira cartão de contexto:
    fio à esquerda na cor do link, recuo e corpo levemente
    reduzido.
  - **like / repost / bookmark** — na lista, **linhas
    curtas**: fonte 0.925em e margens de bloco enxutas,
    estilo *aside*; na página própria, nenhum adorno — o
    permalink mínimo é o conteúdo que eles têm.
- Lista sincera: a ordem é a cronológica que o servidor
  entrega; nada de grade, herói ou destaque algorítmico.

Aceite do #139: testes do adapter provam a classe de cada um
dos 7 tipos na lista e na página; o `reply-context` só em
reply com alvo; a galeria com 5 temas e o Diário no
contrato inteiro (variáveis, separador nas duas variantes,
contraste AA entrando na conta da suíte — 9 variantes hex);
as folhas dos temas atuais sem nenhuma regra `entry--`.
A conferência visual é a inspeção pré-merge das páginas de
bancada por tipo (home mista com os 7 tipos + páginas de
article, photo, reply e like), fora da suíte.

## Decisões recusadas

- **Rota `/style.css` por tenant** — recusada de novo, pelas
  razões da SPEC-029: a folha é pequena, muda com o binário e
  o bloco embutido não pede superfície nova por tenant.
- **Tema no `tenant.toml` como fonte da verdade** — recusada:
  a Decisão 3 põe a palavra final no painel; o arquivo é só
  valor inicial. Gravar a escolha do painel reescrevendo o
  TOML misturaria configuração de partida com estado da
  operadora e não existe no modo de um domínio só (sem
  `tenant.toml`).
- **Escolha de quem visita** (alternância na página) — fora
  da fase 1 (Decisão 1/3 do #108): quem visita só decide a
  variante clara/escura, pelo `prefers-color-scheme` do
  próprio sistema (Decisão 4).
- **CSS próprio por tenant** — fase 2 (Decisão 1 do #108),
  fora deste ciclo.

## Aceite

- Testes do adapter: o registro tem o tema da casa como
  padrão; a folha de um tema traz as variáveis das variantes
  clara e escura; o HTML (fora o `<style>`) é idêntico entre
  dois temas distintos sobre a mesma entrada e a mesma home;
  renderizar sem tema declarado é renderizar o da casa.
- Testes do servidor: a escolha do painel persiste no banco
  do tenant e **não vaza** — segundo tenant do mesmo
  condomínio segue sem escolha e renderiza o da casa; tenant
  sem escolha renderiza o da casa; tema desconhecido no
  formulário é 422 e não grava; valor inicial do
  `tenant.toml` vale sem escolha gravada e perde para ela.
- Inspeção visual completa (3 temas × celular/desktop) é do
  ciclo B; neste ciclo vale a preservação do visual da casa,
  provada pelos testes da folha.
