# SPEC-040: Cabeçalho e rodapé ricos — h-card completo, rel=me rotulado, e-mail e licença

Ticket #141. Os três padrões da casa foram definidos pela Lumen
na sabatina do ticket (comentários 33186, 33187 e 33189) e
entram nesta SPEC como **dados, não perguntas**:

1. **Licença padrão do conteúdo: CC BY-SA 4.0** (33186).
2. **Slots sugeridos do `rel="me"`: Site principal, Fediverso
   e E-mail** (33187).
3. **Rodapé: nome/handle · Atom · JSON Feed · licença vigente
   · "Publicado com Trama" — sem "desde"** (33189). Acréscimo
   dela no mesmo despacho: o "Trama" do colofão é **link pro
   site oficial** do Trama.

## Contexto

O #126 deu rodapé às páginas e o #123 limpou a duplicação do
nome no cabeçalho, mas cabeçalho e rodapé seguiram "pobrinhos"
(palavra da Lumen): a foto do perfil sai como bloco solto acima
do nome, sem layout de identidade; os links `rel="me"` — quando
existem — saem como URLs cruas, sem rótulo; não há e-mail no
h-card; e o rodapé não declara a licença do conteúdo.

Pior: nenhum desses campos é cadastrável. O `extensions.rel_me`
do perfil é lido por dois consumidores (o h-card web e os
attachments do actor ActivityPub), mas nenhum caminho do
produto o escreve — o comentário no servidor registra: "o
setup ainda não as grava". Identidade pública que só existe se
alguém editar o banco na mão não é funcionalidade.

O princípio é o **server first** (registrado no #137): a
estrutura e a semântica são do servidor; o tema é apresentação.
Este ciclo enriquece a **base compartilhada** — os cinco temas
ganham o cabeçalho e o rodapé novos sem mudar uma variável.

## Contrato

### Onde cada campo mora (decisão desta SPEC)

- **Links `rel="me"` rotulados e e-mail: no perfil do actor**
  (`actor_profile.extensions`), onde o `rel_me` já morava. É
  identidade pública da operadora, e a fonte é única pros dois
  consumidores (web e fediverso). `tenant_settings` guarda
  configuração de operação/apresentação (o tema é o molde),
  não identidade.
- **Licença do conteúdo: em `tenant_settings`**, chave
  `license`, no molde do tema. É preferência de publicação do
  site, gravada por tenant, sem migração de esquema (a tabela
  existe desde a migração 16; o nível segue 16).

### rel_me rotulado (`extensions.rel_me`)

- **Forma nova: array de objetos** `{"label": "...", "url":
  "..."}`, na ordem de exibição. A forma antiga (array de
  strings) **nunca foi gravável pelo produto** — setup não
  grava, painel não existia; só fixtures de teste a usavam.
  Não há legado de produção a carregar: os leitores leem
  objetos, e item sem `url` http(s) válida é ignorado na
  leitura (o `extensions` é um saco JSON sem esquema; item
  malformado não derruba a página — a escrita, essa sim, é
  estrita, no painel).
- Rótulo vazio ou ausente: o texto do link é a própria URL.
- **E-mail: `extensions.email`** (string). No h-card vira
  `<a class="u-email" rel="me" href="mailto:...">endereço</a>`.
  Um link da lista cuja URL seja `mailto:` também renderiza
  como `u-email` — as duas portas convergem na renderização.
- **O documento do actor ActivityPub não muda**: os
  attachments seguem um por URL, com a URL como nome, como
  hoje. O rótulo é apresentação da web; mudar o documento
  federado é outra conversa, fora deste ticket (decisão
  registrada).

### Licença do conteúdo (`tenant_settings` chave `license`)

- **Registro fechado no adapter IndieWeb** (`licenses.rs`),
  no molde da galeria de temas: `id` estável (é o que se
  grava), nome curto e URL oficial da deed. Licença nova é
  entrada nova no registro, sem tocar em resolução, painel
  nem renderização.
- Registro inicial: `cc0-1.0` (CC0 1.0), `cc-by-4.0`,
  `cc-by-sa-4.0`, `cc-by-nc-4.0`, `cc-by-nc-sa-4.0`,
  `cc-by-nd-4.0`, `cc-by-nc-nd-4.0` e `reservados` ("Todos os
  direitos reservados", sem URL).
- URLs oficiais: `https://creativecommons.org/licenses/<slug>/4.0/`
  pras seis CC 4.0 e `https://creativecommons.org/publicdomain/zero/1.0/`
  pro CC0.
- **Sem escolha gravada, vale `cc-by-sa-4.0`** (padrão nº 1).
  Id gravado fora do registro resolve pro padrão na leitura —
  a página pública nunca quebra por causa de configuração,
  como em `resolve_theme` (SPEC-039). A escrita no painel é
  estrita: id fora do registro é 422 e nada se grava.

### O h-card (cabeçalho da home)

Estrutura nova, emitida pela base pra todos os temas:

```html
<section class="h-card">
  <div class="h-card-identity">
    <img class="u-photo" src="..." alt="">
    <p class="h-card-names"><a class="p-name u-url" href="...">Nome</a>
    <span class="p-nickname">apelido</span></p>
  </div>
  <p class="p-note">bio completa</p>
  <nav class="h-card-links">
    <a rel="me" href="...">Rótulo</a>
    <a class="u-email" rel="me" href="mailto:...">nome@exemplo.org</a>
  </nav>
</section>
```

- A linha de identidade (`h-card-identity`) é emitida sempre,
  com ou sem foto: estrutura estável é contrato pros temas.
- Regras herdadas: `p-nickname` só quando distinto do nome
  (#123); foto só com URL http(s) segura; a bio é o `summary`
  inteiro, escapado — sem truncamento.
- **Omissão limpa**: sem foto, a identidade traz só os nomes;
  sem bio, nada de `p-note` vazio; sem links nem e-mail, nada
  de `nav` vazia. Nenhum buraco visual, nenhuma marcação
  quebrada.
- A folha estrutural compartilhada ganha o layout: identidade
  em linha flexível (foto ao lado dos nomes), foto em 4rem
  com `object-fit: cover` e canto totalmente redondo, links
  com respiro entre si. Layout é estrutura — mora na folha
  compartilhada e lê as variáveis de espaçamento do tema,
  como o resto (SPEC-039).

### O rodapé (todas as páginas, via `page_shell`)

Composição do padrão nº 3, nesta ordem:

```html
<footer class="page-footer">
  <p class="page-footer-operator"><a href="...">Nome</a> <span>@handle</span></p>
  <nav class="page-footer-feeds"><a href=".../feed.xml">Atom</a> ·
  <a href=".../feed.json">JSON Feed</a></nav>
  <p class="page-footer-license">Conteúdo sob
  <a rel="license" href="...">CC BY-SA 4.0</a></p>
  <p class="colophon">Publicado com <a href="TRAMA_OFFICIAL_URL">Trama</a></p>
</footer>
```

- Licença CC: a linha é "Conteúdo sob" + link `rel="license"`
  pra deed oficial. `reservados`: a linha é `© Nome · Todos
  os direitos reservados`, sem link.
- **A licença aparece sempre**: há sempre uma vigente (a
  gravada ou o padrão da casa) — diferente dos campos do
  cabeçalho, ela não se omite.
- **`TRAMA_OFFICIAL_URL`**: constante nomeada no adapter
  (`render.rs`), o destino do link do colofão. **O valor está
  PENDENTE de confirmação da Lumen**; até lá a constante vale
  `https://trama.2lp.in/` como placeholder marcado no código
  e aqui. Confirmado o destino, a troca é de uma linha —
  nenhum outro ponto do código conhece a URL.

### O painel: `/admin/profile` ("Perfil")

- Página nova no painel, no molde da do tema (a navegação
  ganha "Perfil"), GET + POST com sessão e CSRF.
- Campos: **Site principal** (URL), **Fediverso** (URL),
  **E-mail**, **Outros links** (textarea, um por linha:
  `Rótulo | URL` ou só a URL) e **Licença do conteúdo**
  (select do registro, com a origem nomeada como na página
  do tema: "escolha gravada no painel" ou "padrão da casa").
- Na abertura, o formulário **decompõe** o que está gravado:
  a entrada de rótulo "Site principal" volta pro campo Site
  principal, a de rótulo "Fediverso" pro campo Fediverso, o
  e-mail pro campo E-mail, e o restante pro textarea, na
  ordem. Round-trip fiel: abrir e salvar sem tocar devolve o
  mesmo perfil.
- **Validação estrita (fail-fast)**: URL fora de http(s),
  e-mail malformado, linha de "outros" sem URL válida ou
  licença fora do registro → **422 nomeando o problema, e
  nada se grava**. Ou o formulário inteiro é válido, ou nada
  muda — nada de gravação pela metade nem descarte silencioso.
- Gravação: a lista `rel_me` é reconstruída na ordem
  [site, fediverso, outros…]; o e-mail vai pra
  `extensions.email` (a chave some quando o campo esvazia);
  os demais campos do perfil e do `extensions` são
  preservados (leitura–modificação–escrita sobre o
  `ActorProfile` inteiro, via `save_actor_profile`); a
  licença vai pra `tenant_settings`.

### A fronteira de renderização

- `OperatorProfile` (adapter) passa a carregar tudo resolvido:
  `rel_me: Vec<RelMeLink>` (rótulo + URL), `email:
  Option<String>` e `license: License` (a vigente, com o
  padrão já aplicado por quem monta — o servidor). O render
  segue puro: sem HTTP, sem banco, sem decisão de padrão.
- Quem monta (o servidor) lê `extensions.rel_me`/
  `extensions.email` do perfil e resolve a licença de
  `tenant_settings` pelo registro.

### O que NÃO muda

- O `p-author h-card` das páginas de entrada (a assinatura de
  cada post) segue como está.
- O documento do actor ActivityPub não muda.
- Nenhuma migração de esquema: o nível segue 16.
- Zero JavaScript novo — nem nas páginas públicas, nem no
  painel.

## Aceite (do ticket)

- Testes: h-card com foto/bio/links/e-mail quando preenchidos;
  omissão limpa do que estiver vazio; licença no rodapé
  (padrão, gravada e "reservados"); colofão com o link da
  constante; painel em round-trip, com decomposição e os
  422; leitura da forma nova pelo `operator_profile` e pelo
  actor AP.
- Inspeção visual pré-merge nas duas variantes, com um
  tenant de bancada com todos os campos preenchidos e outro
  com tudo no padrão.
- PR atribuído a `lumen`, CI verde no head exato, laudo ph9
  (o laudo e o merge são de depois da inspeção, como nos
  ciclos anteriores).

## Registro lateral (execução)

- **A guarda de prova de vermelho e o nome `profile`:** o alvo
  de testes do painel chama-se `profile` (arquivo
  `crates/trama-server/tests/profile.rs`) e a guarda da ph5
  capturou o nome do alvo como se fosse um teste, recusando a
  fase — a mesma classe do defeito já ticketado em
  lumen/cccp#254. Sem `--force`: o helper de fixture foi
  renomeado (`profile()` → `perfil()`) e o nome cobrado virou
  um teste de verdade, a jornada `profile()` (cadastra no
  painel → a home pública reflete rótulos, `u-email` e
  licença), no precedente da SPEC-035/#105.
- **A mutação da ph7 neste host:** 73 mutantes no diff. O
  `cccp mutate` segue montando `cargo mutants --in-diff` sem o
  arquivo; a mutação manual rodou em shards (`--shard k/5`,
  0-indexado) porque restarts da VM mataram três rodadas
  longas no meio — os trechos não alcançados foram verificados
  manualmente, mutante a mutante, com a suíte do alvo.
  Resultado final: **72 pegos, 1 inviável** (o `Some(Default)`
  de `ProfileValues`, que não compila — a struct não tem
  `Default`), **0 sobreviventes**. Os sobreviventes das
  primeiras rodadas eram todos de cobertura, não de desenho:
  o registro de licenças e a resolução não tinham teste no
  próprio pacote, o render não exercitava e-mail inválido, a
  decomposição do painel só era testada com o site primeiro
  na lista e o `selected` da licença vigente não era
  asserido — todos ganharam testes dedicados na ph7.
