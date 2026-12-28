# SPEC-038: Leitura de reações por entrada via API (`reactions:read`)

Ticket #105. O escopo `reactions:read` existe desde o ADR-005:
`api_auth.rs` o define (`SCOPE_REACTIONS_READ`), o IndieAuth o
anuncia e o consente — mas nenhuma rota o exigia nem devolvia
reações. A única leitura fora do painel era raspar o HTML
público da página canônica da entrada (a linha-resumo de
`render_reactions`), que é o que o driver da bancada de
federação fazia para as sondas `curtidas`/`reposts`. Este ciclo
entrega a leitura estruturada que o escopo já prometia.

## Decisões (Blau, 2026-12-28, sob a latitude do ticket)

1. **Superfície: `GET /micropub?q=reactions&url=<canônica>`.**
   O Micropub já é a porta de API da operadora e já tem o
   despacho de consultas `q=` (`config`, `source`) sobre a
   régua compartilhada de Bearer + escopo (`api_auth`,
   SPEC-015). Uma rota própria nova criaria uma segunda porta
   para a mesma régua; a consulta nova entra onde as consultas
   moram. O ticket sugeria exatamente esta forma como primeira
   opção.
2. **Escopo próprio: `reactions:read`**, o que o ticket pede —
   não o `post:write` do `q=source`. Ler reações é leitura de
   caixa de entrada, não gestão de post: token só com
   `post:write` recebe `403 insufficient_scope` nomeando
   `reactions:read`, e token com `reactions:read` não ganha
   gestão de post por tabela.
3. **`url` é obrigatória.** Reação é sempre de uma entrada;
   sem `url` não há consulta definida (listar reações de todas
   as entradas não é o aceite nem a sonda da bancada) — `400
   invalid_request`, no molde da casa.
4. **Um miolo só de leitura: a caixa unificada**
   (`trama_reactions::unified_inbox`, SPEC-008) — a mesma
   consulta que a página canônica e o painel consomem, com
   filtro padrão: só reações **vivas** (tombstone fora, retida
   de moderação fora, domínio silenciado fora). A API não
   inventa uma segunda noção de "reação visível": o que a
   página mostra é o que a API devolve.
5. **Contagem explícita na resposta** (aceite item 2, forma
   explícita): além da lista, `counts` por tipo derivado dos
   contadores da própria caixa unificada, mais `total` — a
   sonda da bancada lê a contagem sem varrer a lista, e os
   dois nunca divergem porque nascem da mesma consulta.
6. **Entrada excluída ou inexistente é erro, não lista vazia.**
   Como no `q=source` (SPEC-018): post excluído → `400
   invalid_request` nomeado; URL sem post → o `400` de post
   não encontrado da casa. Lista vazia é só de post vivo sem
   reações.

## Contrato — `GET /micropub?q=reactions&url=<canônica>`

A régua roda antes de qualquer leitura: sem Bearer válido →
`401 {"error": "invalid_token"}`; Bearer válido sem
`reactions:read` → `403 {"error": "insufficient_scope",
"scope": "reactions:read"}` com o `WWW-Authenticate` da régua
(RFC 6750 §3).

Resposta `200`, JSON:

```json
{
  "url": "https://lumen.pink/notes/nota",
  "reactions": [
    {
      "id": "reacao-…",
      "type": "like",
      "protocol": "activity_pub",
      "actor": {
        "native_id": "https://remoto.exemplo/users/maria",
        "handle": "@maria@remoto.exemplo",
        "name": "Maria",
        "profile_url": "https://remoto.exemplo/@maria"
      },
      "target": "https://lumen.pink/notes/nota",
      "url": "https://remoto.exemplo/users/maria/statuses/1",
      "published": "2026-12-28T12:00:00Z"
    }
  ],
  "counts": { "like": 1, "total": 1 }
}
```

- Cada reação traz: `id` local, `type` (o `as_str` canônico do
  `ReactionType`: `like`, `reply`, `repost`, `quote`,
  `bookmark`, `mention`, `rsvp`), `protocol` (o `as_str` do
  `Protocol`), `actor` (o `ReactionActor` serializado — campos
  ausentes são omitidos, como no modelo: `native_id` é a URI
  estável do ator, `handle`/`name`/`profile_url`/`avatar_url`
  quando o protocolo os dá), `target` (a URL canônica da
  entrada — o alvo), `url` (o `external_id`: a URI da reação
  na origem), `published` (o `created_at` da origem, RFC
  3339) e, quando presentes, `content` (o HTML já sanitizado
  pelo ingestor) e `parent` (o id local da reação pai).
- `counts`: um contador por tipo **presente** (tipo sem reação
  viva não entra — a lista é a verdade completa) e `total`
  com o total de vivas. Contadores e lista vêm da mesma
  passada da caixa unificada.
- Ordem da lista: a ordem de conversa da caixa unificada
  (`created_at`, `id`), a mesma da página canônica.

Erros:

- Sem `url` (ou `url` vazia): `400 invalid_request` nomeado.
- Post excluído: `400 invalid_request` nomeado.
- Post inexistente para a URL: `400 invalid_request` ("post
  não encontrado para a URL informada", o erro da casa).
- Falha de leitura do banco: `500 server_error` nomeado, sem
  detalhe interno — como no `q=source`.

## Testes

Servidor, no molde de `indieauth_api.rs`/`micropub_*`
(`micropub_reactions_read.rs`): com `reactions:read` lê as
reações vivas com tipo, actor, alvo e data, e as contagens
batem com a lista; sem o escopo (só `post:write`) → `403
insufficient_scope` nomeando `reactions:read`; token inválido
→ `401`; sem token → `401`; reação tombstonada não aparece
nem conta; post vivo sem reações → lista vazia e `total` 0;
sem `url` → `400`; post inexistente → `400`; post excluído →
`400`.

## Validação (2026-12-28)

- Suíte completa do workspace verde: **346 testes, 0 falhas**
  (337 do ciclo anterior + 9 novos em
  `micropub_reactions_read`).
- Mutação restrita ao diff (`cargo mutants --in-diff`
  direto): 7 mutantes — 6 pegos de primeira; o escapado
  (`> 0` → `>= 0` no filtro de contagens, que incluiria
  tipos com zero em `counts`) morreu com o teste
  fortalecido (o objeto `counts` tem exatamente as chaves
  dos tipos presentes + `total`), provado por injeção
  manual idêntica à do cargo-mutants: o teste de leitura
  falha com o mutante e passa sem ele. Saldo: **7 pegos, 0
  escapando, 0 inviáveis, 0 timeouts**. Árvore auditada
  limpa depois das passadas, sem resíduo de mutante.
- Higiene: `cargo fmt --check` e `clippy --all-targets
  -D warnings` limpos; `cccp check --strict` com só as 6
  falhas pré-existentes conhecidas (GOSPLAN-007/008/009,
  KOLLONTAI-001/011/018), nenhuma nova.
- Laudo de fechamento (ph9) no corpo do commit de
  fechamento e postado na íntegra no ticket #105; merge
  pela forja após a CI do GitHub verde no head exato do PR.
- Registro lateral: a primeira tentativa de commit da ph5
  foi barrada pela guarda de prova de vermelho com os 9
  testes "ainda vermelhos" — a causa era ambiental, não de
  código nem da guarda: o `target/` do repo tinha inchado
  a ~79G e estourado a cota de disco da VM (EDQUOT), e
  qualquer compilação nova falhava, inclusive as da guarda.
  Removido o `target/` (artefato de build) e reconstruído,
  a guarda leu os testes verdes e o ciclo seguiu. Sem
  defeito de ferramenta: nada a ticketar no cccp.

## Fechamento

Ciclo fechado na ph9 com o laudo completo no commit de
fechamento e postado na íntegra no ticket #105; merge pela
forja após a CI do GitHub verde no head exato do PR.

## Fora de escopo

- Listar reações de várias entradas de uma vez ou paginar a
  lista (a sonda é por entrada; a caixa da casa não pagina).
- Incluir tombstones/retidas por parâmetro (visão de
  operadora é do painel; a API promete as vivas).
- Escrever reação por esta consulta (escrita é o POST do
  Micropub, SPEC-019, e o backfeed, SPEC-032).
