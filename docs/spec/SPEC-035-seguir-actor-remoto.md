# SPEC-035: Seguir actor remoto — Follow de saída, tabela de following e Accept/Reject

Ticket #101. Até aqui o Trama só era seguido: não havia tabela
nem modelo de `following` (`GET /ap/following` devolvia contagem
sempre zero), nenhuma superfície emitia um `Follow`, e o inbox
descartava o `Accept`/`Reject` de um Follow nosso. Esta spec
fecha o ciclo de saída do grafo social.

## Decisão — superfície: Micropub com escopo próprio (Blau, 2026-12-27)

O ticket deixava a escolha entre Micropub com escopo próprio e
CLI. Vale **Micropub**, registrada aqui:

- O Micropub já é a porta de API da operadora (SPEC-016/018),
  com a régua compartilhada de Bearer e escopo (`api_auth`,
  SPEC-015) e os tokens dos dois cofre/origens (API e IndieAuth).
  Seguir é uma operação de API como criar post — não um ato de
  identidade/tenancy, que é o domínio da CLI `trama-identity`
  (setup, senhas, tenants); ela não tem fetcher guardado nem
  signer de entrega, e duplicá-los lá criaria uma segunda porta
  de rede para a mesma fila.
- O servidor já reúne tudo que o Follow exige: fetcher guardado
  anti-SSRF, cache de atores remotos, signer da operadora e a
  fila `federation_queue` com `process_ap_due`. Nenhuma peça
  nova de transporte nasce.
- Escopo próprio: **`follow:write`**, no vocabulário
  `recurso:ação` do ADR-005, concedível via IndieAuth como os
  demais (entra em `SUPPORTED_SCOPES`, na metadata e no
  consentimento). Token sem ele recebe o `403
  insufficient_scope` de sempre.

## Contrato — `POST /micropub` com `action=follow` / `action=unfollow`

A régua roda por ação: o nome da ação é lido do pedido só para
escolher o escopo exigido (`follow:write` para
`follow`/`unfollow`; `post:write` para o resto), e nenhuma
operação acontece antes de autenticar e conferir o escopo.

Form-encoded:

```
action=follow&target=@alice@probe.local
action=follow&target=acct:alice@probe.local
action=follow&target=https://probe.local/ap/actor
action=unfollow&target=https://probe.local/ap/actor
```

JSON: `{"action": "follow", "target": "@alice@probe.local"}` —
o campo é `target`, o alvo da ação, como o `url` das ações de
gestão de post (SPEC-018).

Formas aceitas de `target`: handle `@usuario@domínio`, handle
sem a arroba inicial, `acct:usuario@domínio` ou a URI http(s)
do actor. Handle resolve por WebFinger (link `rel="self"`); URI
vai direto ao documento. Nos dois caminhos o documento do
actor é buscado pelo **fetcher guardado** (com fetch assinado
se a instância remota responder 401/403 ao anônimo, como no
inbox), destrinchado pelo `parse_actor_document` do adapter, e
o ator é cacheado em `ap_remote_actors`. Ator bloqueado (ou de
domínio bloqueado) é recusado antes de qualquer gravação.

`follow`:

1. Grava a relação em `ap_following` como **`pending`**
   (upsert: seguir de novo um `rejected` volta a `pending`;
   seguir quem já é `accepted` é idempotente — responde o
   estado atual sem reenviar Follow).
2. Enfileira o `Follow` assinado para a **inbox pessoal** do
   remoto, pela mesma fila e pelo mesmo `process_ap_due` de
   toda a entrega AP. O id do Follow é determinístico,
   derivado da URI do actor alvo (`{base}/ap/follows/{digest}`),
   então reenviar é a mesma atividade, nunca um segundo Follow.
3. Responde `202` com JSON `{"status": "pending", "actor":
   "<uri>", "state": "pending"}` — pendente é o estado honesto
   até o `Accept` voltar pelo inbox.

`unfollow`: remove a relação de `ap_following` e enfileira um
`Undo` do Follow (objeto é o Follow determinístico, embutido)
para a inbox do remoto. Alvo que não consta como seguido é
erro nomeado `invalid_request` (como post inexistente na
gestão). O `Undo` de saída é o espelho do de entrada: quem
recebe desfaz a relação de seguidora dele.

## Persistência — `ap_following` (migração 14)

Análoga a `ap_followers`, na direção contrária:

| coluna | sentido |
|---|---|
| `actor_uri` | PK, URI canônica do actor seguido |
| `inbox_url` | inbox pessoal do actor |
| `shared_inbox_url` | `endpoints.sharedInbox`, quando há |
| `state` | `pending`, `accepted` ou `rejected` (CHECK) |
| `followed_at` | quando o Follow foi pedido |
| `updated_at` | última mudança de estado |

## Coleção — `GET /ap/following`

Reflete a tabela: `totalItems` é a contagem das relações
**`accepted`** — a mesma leitura que `/ap/followers` já fazia
das seguidoras aceitas. E, como nas coleções existentes, só a
contagem é exposta, nunca os itens: grafo social não é vitrine
(decisão declarada do adapter, SPEC-006).

## Inbox — o fechamento do ciclo

Dispatch novo, com a idempotência de sempre (atividade com
`id` já processado devolve 202 sem tocar em nada):

- **`Accept` cujo objeto é um Follow nosso** (embutido, com
  `actor` = nossa URI e `object` = URI de quem assina; ou
  referenciado pelo id determinístico do nosso Follow para
  aquele actor): a relação vira `accepted`.
- **`Reject`** na mesma forma: a relação vira `rejected`.
- Accept/Reject de outra coisa (de Follow alheio, de objeto
  que não é Follow nosso) segue registrado e ignorado, como o
  resto do zoológico.
- **`Undo(Follow)`**: o de entrada já removia a seguidora
  quando quem desfaz é a seguidora; o `Delete` do próprio
  actor passa a encerrar também a relação de `following`
  com ele (a conta sumiu dos dois lados do grafo).
- Transição sobre relação inexistente é ignorada em silêncio:
  Accept atrasado de um Follow já desfeito não ressuscita
  relação nenhuma.

## Testes

No molde da casa (storage, inbox assinado e `release_e2e` com
duas instâncias reais):

- Storage: upsert/listagem por estado/remoção de
  `ap_following`, migração aplicada.
- Adapter: a forma do `Follow` e do `Undo(Follow)`, com id
  determinístico por alvo.
- Servidor: `action=follow` sem token → 401; com token sem
  `follow:write` → 403; com o escopo → relação `pending`,
  Follow na fila para a inbox certa; alvo bloqueado → recusa.
- Inbox: `Accept` assinado marca `accepted` (e `/ap/following`
  passa a contar), `Reject` marca `rejected`, replay do mesmo
  `Accept` não muda nada, `Accept` de Follow alheio é ignorado.
- Ponta a ponta (duas instâncias): A segue B pela superfície
  Micropub, o Follow sai assinado pela fila, B aceita pelo
  caminho real do inbox dela, o `Accept` volta e A consta
  seguindo (`following` = `accepted`, coleção conta 1); um post
  novo de B é então entregue a A pelo caminho de seguidoras
  existente (B entrega para a inbox da A, que o processa).

## Validação (2026-12-28)

- Suíte completa do workspace verde, 0 falhas, com 13 testes
  novos: storage da relação, forma do Follow/Undo no adapter,
  superfície Micropub (401/403/pending/entrega/bloqueado/
  unfollow), inbox (Accept/Reject/meio-caminho/replay/coleção)
  e a ponta a ponta de duas instâncias.
- Mutação restrita ao diff (`cargo mutants --in-diff`, em
  lotes por arquivo): 65 mutantes — saldo final **0 escapando,
  0 timeouts pendentes** (os escapados e os timeouts das
  primeiras rodadas caíram com os testes de meio-caminho do
  `follow_response`, da descrição de escopo do consentimento,
  do `now_unix` e do `parse_target`; re-verificação dos lotes
  corrigidos: 16/16 pegos).
- Higiene: `cargo fmt --check` e `clippy --all-targets
  -D warnings` limpos; `cccp check --strict` com só as 6
  falhas pré-existentes conhecidas (GOSPLAN-007/008/009,
  KOLLONTAI-001/011/018), nenhuma nova.
- Registro lateral: a prova de vermelho da ph4 capturou o nome
  de uma função ajudante como se fosse teste e a guarda da ph5
  travou no nome; defeito ticketado em lumen/cccp#254, ciclo
  destravado sem `--force` com um teste real do ajudante.

## Fora de escopo

- Tela/painel de seguir (o cliente é fatia própria; a porta de
  API é a superfície da operadora nesta fatia).
- Seguir em lote, importação de lista de seguidos e sugestões.
- `Move` (migração de conta remota) — segue no zoológico
  registrado-e-ignorado do inbox.
