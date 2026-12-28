# SPEC-036: Posts remotos de quem se segue — ingestão, caixa própria e resolução por id

Ticket #102. Até aqui um `Create` remoto avulso (post novo de actor
remoto, sem `inReplyTo` ancorado em entrada local) era descartado em
silêncio (ADR-004): não havia onde um post remoto morasse nem
superfície de leitura dele. A bancada de federação precisa observar
o post do par (`recebeu? <referência>` e resolução corpus→post)
para curtir/responder mirando nele como fato recebido.

## Decisões (Blau, sob a latitude do ticket, 2026-12-28)

1. **Caixa própria, não reação.** Post remoto avulso mora na tabela
   nova `ap_remote_posts` (migração 15), não na tabela de reações:
   reação exige entrada local como alvo (é o contrato do pipeline
   único, SPEC-008) e um post avulso não tem alvo — forçá-lo a
   reação criaria uma entrada falsa ou um alvo sintético. A caixa
   própria guarda o post como fato recebido, endereçável pelo id
   canônico.
2. **Sanitização é a do pipeline único.** O conteúdo passa pela
   mesma função que o pipeline de reações usa
   (`trama_adapter_indieweb::sanitize_html`, allowlist via ammonia)
   com o mesmo teto de 10 000 caracteres do ingestor. Uma só
   allowlist na casa; o que muda é só onde o resultado mora.
3. **Gate é following `accepted`.** Só persiste post de actor com
   relação em `ap_following` no estado `accepted` (SPEC-035).
   `pending` ainda não é seguir (o remoto não aceitou) e
   `rejected` é um não explícito: nos dois casos, e sem relação
   nenhuma, vale o descarte silencioso atual do ADR-004.
4. **Leitura mínima bem-feita, sem timeline.** A superfície é a
   resolução por referência que a bancada pede, na porta que a
   operadora já usa autenticada: `GET /micropub?q=source&url=<id
   canônico ou URL do post>` (escopo `post:write`, a régua de
   sempre). Post remoto vivo responde o objeto mf2 `h-entry` com
   `content` (HTML sanitizado), `published`, `url`, `author` e
   `name` quando há. Post local continua resolvendo como antes
   (local tem precedência); remoto apagado ou inexistente é o
   `post não encontrado` de sempre. **Fora desta fatia:** timeline
   cronológica de seguidos, lista de remotos no `q=source` sem
   URL e tela no painel — são superfície de leitura em lote, com
   desenho próprio (ordenação, paginação, moderação), e a bancada
   só exige a resolução unitária.

## Ingestão — o que muda no inbox

Em `create_or_update` (`ap_inbox.rs`), depois das barreiras de
sempre (blocklist, assinatura, idempotência, autoria conferida):

- Objeto já ingerido como **reação** (Update de reply conhecido):
  caminho atual, intocado.
- Objeto já presente como **post remoto vivo**: atualiza a linha
  (conteúdo, nome, URL, `published`) — é o `Update` do post
  seguido, mesmo se a relação tiver mudado depois da ingestão.
- Sem `inReplyTo` e sem reação existente, com following
  `accepted` do autor: persiste o post remoto (dedup por id
  canônico — replay com outra atividade atualiza, nunca duplica;
  post tombstonado **não ressuscita**: o upsert não toca linha
  com `deleted_at`).
- Sem `inReplyTo` e sem following `accepted`: descarte silencioso
  de sempre.

`Delete` remoto de objeto que é post remoto (por id ou pela URL
canônica) vira **tombstone** do post remoto (`deleted_at`), antes
do tombstone de reação. `Delete` do próprio actor segue
encerrando as relações dos dois lados, como no #101.

## Persistência — `ap_remote_posts` (migração 15)

| coluna | sentido |
|---|---|
| `id` | PK, id canônico do objeto remoto |
| `actor_uri` | URI do actor autor (quem assinou) |
| `object_type` | `Note` ou `Article` |
| `name` | título/nome do objeto, quando há |
| `content_html` | conteúdo sanitizado (allowlist + teto) |
| `url` | URL canônica/pública do objeto, quando há |
| `published_at` | `published` do objeto (ou da atividade) |
| `ingested_at` | quando chegou |
| `updated_at` | última atualização |
| `deleted_at` | tombstone do `Delete` remoto; NULL = vivo |
| `raw_payload` | a atividade original, para auditoria |

Índice por `(actor_uri, published_at)`.

## Testes

No molde da casa (storage + inbox assinado com fixture remota):

- Storage: upsert/dedup por id, leitura por id e por URL,
  tombstone, e upsert sobre tombstone não ressuscita.
- Inbox: post avulso de seguido `accepted` chega, é persistido
  sanitizado (script não sobrevive) e resolve pelo `q=source`
  com token `post:write`; de não-seguido continua descartado e
  não resolve; de following `pending` também é descartado;
  replay do mesmo post não duplica; `Delete` remoto tombstona
  e a resolução passa a não encontrar.

## Validação (2026-12-28)

- Suíte completa do workspace verde: **328 testes, 0 falhas**,
  com 7 testes novos (storage da caixa; inbox assinado: seguido
  `accepted` chega sanitizado e resolve, não-seguido e `pending`
  descartam, replay atualiza sem duplicar, `Delete` some com o
  post, Article com nome resolve com `name`).
- Mutação restrita ao diff (`cargo mutants --in-diff` direto):
  22 mutantes — 16 pegos, 5 inviáveis, 1 escapado de início
  (`delete !` no filtro de nome da resolução), que caiu com o
  teste do Article com nome; reverificação focada na função:
  3/3 pegos. Saldo final: **0 escapando, 0 timeouts**.
- Higiene: `cargo fmt --check` e `clippy --all-targets
  -D warnings` limpos; `cccp check --strict` com só as 6 falhas
  pré-existentes conhecidas (GOSPLAN-007/008/009,
  KOLLONTAI-001/011/018), nenhuma nova.
- Laudo de fechamento (ph9) no corpo do commit de fechamento e
  postado na íntegra no ticket #102; merge pela forja após a CI
  do GitHub verde no head exato do PR.
- Registro lateral: a primeira baseline da mutação expôs dois
  testes legados de migração (12/13) que não derrubavam a tabela
  nova ao montar o estado legado — corrigidos na mesma fatia
  (a simulação passa a derrubar `ap_remote_posts`).

## Fora de escopo

- Timeline/lista de posts remotos e tela no painel (ver decisão 4).
- Ingerir post avulso de não-seguido, de `pending`/`rejected`, ou
  por menção (`inReplyTo` para fora segue no pipeline de reações).
- Anexos/mídia do post remoto: só nome, conteúdo e URL nesta fatia.
