# SPEC-037: Bloquear/desbloquear por API e emissão da atividade Block

Ticket #104. Até aqui bloquear existia só como formulário do
painel (`POST /admin/moderation/block`, sessão + CSRF, SPEC-011):
gravava a blocklist e aplicava os efeitos retroativos, mas não
havia rota de API e nenhum `Block` ActivityPub era **emitido** —
o Trama só recebia `Block` pelo inbox. A bancada de federação
(SPEC-001 dela) só pode exercer a operação `bloquear` "sempre
pela CLI/API do próprio software, nunca por clique em UI", logo
sem esta superfície o driver do Trama não declara `bloquear`.

## Decisões (Blau, 2026-12-28, sob a latitude do ticket)

1. **Superfície: Micropub, como o seguir (SPEC-035).** O Micropub
   já é a porta de API da operadora, com a régua compartilhada de
   Bearer e escopo (`api_auth`, SPEC-015). Bloquear é operação de
   API da operadora, não ato de identidade/tenancy da CLI.
2. **Escopo próprio: `moderation:write`**, no vocabulário
   `recurso:ação` do ADR-005, concedível via IndieAuth como os
   demais (entra em `SUPPORTED_SCOPES`, na metadata e no
   consentimento). Token sem ele recebe o `403
   insufficient_scope` de sempre; sem token, `401`.
3. **Paridade com o painel: ator E domínio.** O miolo é o mesmo
   (`block`/`unblock` da blocklist aceitam os dois tipos), então a
   API aceita os dois — bloquear domínio por API não enfileira
   atividade nenhuma (domínio não tem inbox); bloquear ator
   conhecido enfileira o `Block` (ver abaixo).
4. **Um miolo só.** O corpo de `block_submit`/`unblock_submit`
   do painel vira `apply_block`/`apply_unblock` em
   `moderation.rs` (blocklist + efeitos retroativos da SPEC-011
   + diário + emissão), e painel e API chamam o mesmo miolo —
   inclusive a emissão do `Block`, que o painel também passa a
   fazer: divergir seria duas moderações.
5. **Desbloquear ator conhecido emite `Undo(Block)`**, o espelho
   do `Undo(Follow)` da SPEC-035: quem foi bloqueado precisa
   saber que deixou de ser, na mesma inbox. Sem bloqueio
   existente, desbloquear não registra nem emite nada (a regra
   que o painel já tinha).

## Contrato — `POST /micropub` com `action=block` / `action=unblock`

A régua roda por ação, como no seguir: o nome da ação é lido só
para escolher o escopo (`moderation:write` para
`block`/`unblock`; os demais seguem os seus), e nenhuma operação
acontece antes de autenticar e conferir o escopo.

Form-encoded:

```
action=block&kind=actor&target=https://remoto.exemplo/users/maria&reason=spam
action=block&kind=domain&target=remoto.exemplo
action=unblock&kind=actor&target=https://remoto.exemplo/users/maria
action=unblock&kind=domain&target=remoto.exemplo
```

JSON: `{"action": "block", "kind": "actor", "target": "...",
"reason": "..."}` — `target` é o alvo (como nas ações de seguir
e de gestão), `kind` é `actor` ou `domain` (ausente = `actor`,
a forma que a bancada exerce), `reason` é opcional e vai ao
diário como no painel.

Respostas:

- `block` com sucesso: `200` JSON `{"status": "blocked",
  "kind": "<kind>", "target": "<alvo>"}`.
- `unblock` com sucesso: `204`, como o `unfollow` e o delete —
  inclusive quando não havia bloqueio (idempotente na porta; o
  diário só registra quando havia).
- Alvo vazio, `kind` fora de `actor`/`domain` ou falha de
  gravação: `400 invalid_request` nomeado, o erro da casa.

## O miolo compartilhado (`apply_block` / `apply_unblock`)

`apply_block(kind, value, reason)`:

1. Grava a blocklist (`store.block`).
2. Efeitos retroativos da SPEC-011, intactos: ator —
   tombstoneia as reações vivas dele, encerra a seguidora e
   limpa o Follow pendente; domínio — tombstoneia as reações
   do domínio e cancela as entregas pendentes para ele.
3. Registra `block_actor`/`block_domain` no diário.
4. Se `kind=actor` e o ator é **conhecido** — seguidora (qualquer
   estado), seguido ou ator remoto cacheado — enfileira o
   `Block` para a **inbox pessoal** dele, pela fila de sempre
   (`enqueue_activity`/`process_ap_due`). A inbox é capturada
   **antes** dos efeitos (bloquear encerra a seguidora, e é a
   relação que está sendo encerrada que diz para onde o `Block`
   vai). Ator desconhecido: nenhum `Block` sai — não se inventa
   inbox; o bloqueio local vale do mesmo jeito.

`apply_unblock(kind, value)`: só com bloqueio existente —
remove da blocklist, registra `unblock_actor`/`unblock_domain`
e, para ator conhecido, enfileira o `Undo(Block)`. Desbloquear
não ressuscita tombstone (SPEC-011).

## A atividade `Block` (adapter)

`block_activity(profile, actor_uri)`: `{"type": "Block",
"actor": <nós>, "object": <uri do ator>}`, com id
determinístico derivado da URI do alvo
(`{base}/ap/blocks/{digest}`), como o `Follow` da SPEC-035 —
repetir o bloqueio é a mesma atividade. `undo_block_activity`
embute o `Block` inteiro num `Undo` de id próprio
(`{base}/ap/undos/block-{digest}`), sem colidir com o
`Undo(Follow)`.

## Testes

- Adapter: forma do `Block` e do `Undo(Block)`, ids
  determinísticos e sem colisão entre si nem com o Undo(Follow).
- Servidor (molde do `micropub_follow`): sem token → 401; token
  sem `moderation:write` → 403 nomeando o escopo; bloquear ator
  seguidor por API grava blocklist, aplica os efeitos (reação
  tombstonada, seguidora encerrada), registra o diário e o
  `Block` chega à inbox remota capturada pela fixture, assinado
  pela fila; bloquear domínio grava e cancela sem atividade;
  desbloquear emite o `Undo(Block)` e limpa a blocklist; alvo
  vazio/kind inválido → 400 sem gravar.
- Painel: a suíte de moderação existente segue verde sem edição
  de comportamento esperado (o painel chama o mesmo miolo).
- Ponta a ponta de duas instâncias: na mesma prova, o `Block`
  entregue sai pela fila assinada de produção
  (`process_ap_due`) e pousa na inbox HTTP real da fixture
  remota — o caminho que uma segunda instância receberia.

## Validação (2026-12-28)

- Suíte completa do workspace verde: **337 testes, 0 falhas**,
  com 7 testes novos (6 da fatia em `micropub_block` — escopo
  401/403, efeitos e `Block` na inbox remota, actor desconhecido
  sem atividade, domínio sem atividade e `Undo(Block)` no
  desbloquear, inválido 400 sem gravar — e 1 da mutação, abaixo).
- Mutação restrita ao diff (`cargo mutants --in-diff` direto):
  42 mutantes — a primeira passada foi interrompida por restart
  do runtime com 29 avaliados (28 pegos, 1 escapado:
  `spawn_delivery -> ()` no painel, que nenhum teste exercia com
  worker ligado); o teste novo do painel com worker
  (`block_pelo_painel_com_worker_entrega_block_sem_bomba_manual`)
  mata esse mutante, e a passada complementar dos 14 restantes
  (o escapado + os 13 não avaliados) fechou 14/14 pegos. Saldo
  final: **42 pegos, 0 escapando, 0 inviáveis, 0 timeouts**.
- Higiene: `cargo fmt --check` e `clippy --all-targets
  -D warnings` limpos; `cccp check --strict` com só as 6 falhas
  pré-existentes conhecidas (GOSPLAN-007/008/009,
  KOLLONTAI-001/011/018), nenhuma nova.
- Laudo de fechamento (ph9) no corpo do commit de fechamento e
  postado na íntegra no ticket #104; merge pela forja após a CI
  do GitHub verde no head exato do PR.
- Registro lateral: o ciclo foi interrompido duas vezes por
  restart do runtime (a primeira deixou na árvore um mutante
  injetado pelo `cargo-mutants` em `moderation.rs`, descartado
  na auditoria da retomada — era artefato da ferramenta, não
  código; a segunda matou a passada complementar a 29/42, e o
  saldo foi fechado pela passada dirigida aos restantes, sem
  refazer os já avaliados).

## Fora de escopo

- Silenciar domínio por API (o painel tem; a bancada não pede
  e o ticket não pede — paridade aqui é só do bloquear).
- `Block` para domínio/instância inteira como atividade
  (não há forma ActivityPub corrente para isso; o bloqueio de
  domínio segue local).
- Resolver actor desconhecido por WebFinger só para entregar
  o `Block` (bloquear não vira fetch; relação conhecida é o
  gatilho declarado no aceite).
