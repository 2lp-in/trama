//! Seguir actor remoto (ticket #101, SPEC-035): a metade de
//! rede/gravação do `action=follow`/`action=unfollow` do
//! Micropub. A tradução do pedido e das respostas é do
//! `micropub`; aqui mora resolver o alvo (WebFinger → documento
//! do actor pelo fetcher guardado), gravar a relação em
//! `ap_following` e enfileirar o `Follow`/`Undo` para a fila de
//! entrega assinada de sempre (`process_ap_due`).

use serde_json::Value;
use trama_adapter_activitypub::{
    follow_activity, parse_actor_document, undo_follow_activity, webfinger_self_href, ApProfile,
    RemoteActorDoc,
};
use trama_storage_sqlite::{ApFollowing, RemoteActor};
use url::Url;

use crate::ap_delivery::{enqueue_activity, fetch_remote_document};
use crate::AppState;

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

/// O alvo normalizado: `acct:` para resolver por WebFinger, ou a
/// URI do actor para buscar direto. Handle com ou sem a arroba
/// inicial vira `acct:`; qualquer outra forma é erro nomeado.
enum Target {
    Acct(String),
    Uri(String),
}

fn parse_target(target: &str) -> Result<Target, String> {
    let target = target.trim();
    if target.is_empty() {
        return Err("campo target ausente".to_string());
    }
    if let Some(acct) = target.strip_prefix("acct:") {
        if acct
            .split_once('@')
            .is_some_and(|(user, host)| !user.is_empty() && !host.is_empty())
        {
            return Ok(Target::Acct(acct.to_string()));
        }
        return Err(format!("acct inválido: {target}"));
    }
    if target.starts_with("http://") || target.starts_with("https://") {
        Url::parse(target).map_err(|_| format!("URI de actor inválida: {target}"))?;
        return Ok(Target::Uri(target.to_string()));
    }
    let handle = target.strip_prefix('@').unwrap_or(target);
    match handle.split_once('@') {
        Some((user, host)) if !user.is_empty() && !host.is_empty() && !host.contains('@') => {
            Ok(Target::Acct(handle.to_string()))
        }
        _ => Err(format!(
            "target não é handle (@usuario@domínio), acct: nem URI de actor: {target}"
        )),
    }
}

/// Resolve o `acct:` por WebFinger e devolve a URI do actor (o
/// `href` do link `rel="self"`), como o inbox faz com ator que
/// chega como `acct:`.
async fn webfinger_actor_uri(state: &AppState, acct: &str, unix: i64) -> Result<String, String> {
    let host = acct
        .rsplit('@')
        .next()
        .filter(|host| !host.is_empty())
        .ok_or("acct sem domínio")?;
    let mut wf_url = Url::parse(&format!("https://{host}/.well-known/webfinger"))
        .map_err(|error| error.to_string())?;
    wf_url
        .query_pairs_mut()
        .append_pair("resource", &format!("acct:{acct}"));
    let response = fetch_remote_document(&state.fetcher, state.signer.as_ref(), &wf_url, unix)
        .await
        .map_err(|error| error.to_string())?;
    if response.status != 200 {
        return Err(format!("webfinger respondeu {}", response.status));
    }
    let document: Value =
        serde_json::from_slice(&response.body).map_err(|error| error.to_string())?;
    webfinger_self_href(&document).ok_or_else(|| "webfinger sem link self".to_string())
}

/// A URI do actor de um alvo, sem buscar o documento: é o que o
/// `unfollow` precisa para achar a relação já gravada.
async fn target_actor_uri(state: &AppState, target: &str) -> Result<String, String> {
    match parse_target(target)? {
        Target::Uri(uri) => Ok(uri),
        Target::Acct(acct) => webfinger_actor_uri(state, &acct, now_unix()).await,
    }
}

/// Busca o documento do actor pela guarda anti-SSRF (com fetch
/// assinado se preciso), confere que o `id` é o pedido e atualiza
/// o cache de atores remotos — o mesmo contrato do inbox.
async fn fetch_actor_doc(
    state: &AppState,
    actor_url: &str,
    unix: i64,
    now: &str,
) -> Result<RemoteActorDoc, String> {
    let url = Url::parse(actor_url).map_err(|error| error.to_string())?;
    let response = fetch_remote_document(&state.fetcher, state.signer.as_ref(), &url, unix)
        .await
        .map_err(|error| error.to_string())?;
    if response.status != 200 {
        return Err(format!("actor respondeu {}", response.status));
    }
    let document: Value =
        serde_json::from_slice(&response.body).map_err(|error| error.to_string())?;
    let doc = parse_actor_document(&document).ok_or("documento de actor incompleto")?;
    if doc.id.trim_end_matches('/') != actor_url.trim_end_matches('/') {
        return Err(format!("documento é de {}, não de {actor_url}", doc.id));
    }
    let _ = state.store.upsert_remote_actor(&RemoteActor {
        actor_uri: doc.id.clone(),
        inbox_url: doc.inbox.clone(),
        shared_inbox_url: doc.shared_inbox.clone(),
        public_key_pem: doc.public_key_pem.clone(),
        public_key_id: doc.public_key_id.clone(),
        name: doc.name.clone(),
        handle: doc.handle(),
        profile_url: doc.url.clone().or_else(|| Some(doc.id.clone())),
        avatar_url: doc.icon_url.clone(),
        fetched_at: now.to_string(),
        updated_at: now.to_string(),
    });
    Ok(doc)
}

/// Segue o alvo: resolve, recusa bloqueado, grava `pending` e
/// enfileira o `Follow` para a inbox pessoal do remoto. Quem já
/// é `accepted` devolve a relação como está, sem reenviar —
/// seguir é idempotente, como o resto das portas da casa.
pub(crate) async fn follow_remote(
    state: &AppState,
    profile: &ApProfile,
    target: &str,
) -> Result<ApFollowing, String> {
    let actor_uri = target_actor_uri(state, target).await?;
    if state.store.is_blocked(&actor_uri).unwrap_or(false) {
        return Err(format!("ator bloqueado: {actor_uri}"));
    }
    let now = trama_storage_sqlite::now_rfc3339();
    let doc = fetch_actor_doc(state, &actor_uri, now_unix(), &now).await?;
    if state.store.is_blocked(&doc.id).unwrap_or(false) {
        return Err(format!("ator bloqueado: {}", doc.id));
    }
    if let Some(existing) = state
        .store
        .following_one(&doc.id)
        .map_err(|error| error.to_string())?
    {
        if existing.state == "accepted" {
            return Ok(existing);
        }
    }
    let relacao = ApFollowing {
        actor_uri: doc.id.clone(),
        inbox_url: doc.inbox.clone(),
        shared_inbox_url: doc.shared_inbox.clone(),
        state: "pending".to_string(),
        followed_at: state
            .store
            .following_one(&doc.id)
            .map_err(|error| error.to_string())?
            .map(|existing| existing.followed_at)
            .unwrap_or_else(|| now.clone()),
        updated_at: now.clone(),
    };
    state
        .store
        .upsert_following(&relacao)
        .map_err(|error| error.to_string())?;
    let follow = follow_activity(profile, &doc.id);
    enqueue_activity(&state.store, &doc.inbox, &follow, &now)?;
    Ok(relacao)
}

/// Desfaz o seguir: remove a relação e enfileira o `Undo` do
/// Follow para a inbox de quem era seguido. Alvo sem relação é
/// erro nomeado de quem chama (a porta traduz para 400).
pub(crate) async fn unfollow_remote(
    state: &AppState,
    profile: &ApProfile,
    target: &str,
) -> Result<ApFollowing, String> {
    let actor_uri = target_actor_uri(state, target).await?;
    let relacao = state
        .store
        .following_one(&actor_uri)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("não consta como seguido: {actor_uri}"))?;
    state
        .store
        .remove_following(&relacao.actor_uri)
        .map_err(|error| error.to_string())?;
    let now = trama_storage_sqlite::now_rfc3339();
    let undo = undo_follow_activity(profile, &relacao.actor_uri);
    enqueue_activity(&state.store, &relacao.inbox_url, &undo, &now)?;
    Ok(relacao)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_unix_eh_o_agora_de_verdade() {
        // É dele que saem a data do fetch assinado e a janela de
        // assinatura: um valor fixo ou zerado quebraria o
        // authorized fetch contra instância em modo seguro.
        let real = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        assert!((now_unix() - real).abs() < 60);
    }

    #[test]
    fn alvo_aceita_handle_acct_e_uri_e_recusa_o_resto() {
        assert!(matches!(
            parse_target("@maria@x.exemplo"),
            Ok(Target::Acct(_))
        ));
        assert!(matches!(
            parse_target("maria@x.exemplo"),
            Ok(Target::Acct(_))
        ));
        assert!(matches!(
            parse_target("acct:maria@x.exemplo"),
            Ok(Target::Acct(_))
        ));
        assert!(matches!(
            parse_target("https://x.exemplo/users/maria"),
            Ok(Target::Uri(_))
        ));
        assert!(parse_target("").is_err());
        assert!(parse_target("maria").is_err());
        assert!(parse_target("acct:@x.exemplo").is_err());
        assert!(parse_target("acct:maria@").is_err());
        assert!(parse_target("@maria@").is_err());
        assert!(parse_target("maria@@x.exemplo").is_err());
    }
}
