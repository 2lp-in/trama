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
