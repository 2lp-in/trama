//! Registro de licenças de conteúdo (ticket #141, SPEC-040):
//! registro fechado com ids estáveis, URLs oficiais das deeds
//! e a resolução com o padrão da casa — CC BY-SA 4.0 — pra
//! ausência e pra id desconhecido. Estes testes nasceram da
//! mutação da ph7: os mutantes de `licenses.rs` sobreviviam
//! porque só o servidor exercitava a resolução, e a mutação
//! de um pacote roda os testes do próprio pacote.

use trama_adapter_indieweb::{
    license_by_id, license_registry, resolve_license, DEFAULT_LICENSE_ID,
};

#[test]
fn registro_tem_a_familia_cc_o_cc0_e_reservados_com_ids_unicos() {
    let registro = license_registry();
    assert_eq!(registro.len(), 8, "{registro:?}");
    let mut ids: Vec<&str> = registro.iter().map(|license| license.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 8, "ids únicos no registro: {ids:?}");
    for esperado in [
        "cc0-1.0",
        "cc-by-4.0",
        "cc-by-sa-4.0",
        "cc-by-nc-4.0",
        "cc-by-nc-sa-4.0",
        "cc-by-nd-4.0",
        "cc-by-nc-nd-4.0",
        "reservados",
    ] {
        assert!(
            license_by_id(esperado).is_some(),
            "o registro tem {esperado}"
        );
    }
    assert!(license_by_id("cc-by-9.9").is_none());
    assert!(license_by_id("").is_none());
}

#[test]
fn deeds_sao_as_urls_oficiais_da_creative_commons() {
    for (id, url) in [
        (
            "cc0-1.0",
            "https://creativecommons.org/publicdomain/zero/1.0/",
        ),
        ("cc-by-4.0", "https://creativecommons.org/licenses/by/4.0/"),
        (
            "cc-by-sa-4.0",
            "https://creativecommons.org/licenses/by-sa/4.0/",
        ),
        (
            "cc-by-nc-4.0",
            "https://creativecommons.org/licenses/by-nc/4.0/",
        ),
        (
            "cc-by-nc-sa-4.0",
            "https://creativecommons.org/licenses/by-nc-sa/4.0/",
        ),
        (
            "cc-by-nd-4.0",
            "https://creativecommons.org/licenses/by-nd/4.0/",
        ),
        (
            "cc-by-nc-nd-4.0",
            "https://creativecommons.org/licenses/by-nc-nd/4.0/",
        ),
    ] {
        let license = license_by_id(id).unwrap();
        assert_eq!(license.url, Some(url), "{id}");
    }
    assert_eq!(license_by_id("reservados").unwrap().url, None);
    assert_eq!(
        license_by_id("reservados").unwrap().name,
        "Todos os direitos reservados"
    );
}

#[test]
fn resolucao_sem_escolha_ou_com_id_desconhecido_cai_no_padrao_da_casa() {
    assert_eq!(DEFAULT_LICENSE_ID, "cc-by-sa-4.0");
    assert_eq!(resolve_license(None).id, "cc-by-sa-4.0");
    assert_eq!(resolve_license(Some("cc-by-9.9")).id, "cc-by-sa-4.0");
    assert_eq!(resolve_license(Some("")).id, "cc-by-sa-4.0");
    assert_eq!(resolve_license(Some("cc-by-4.0")).id, "cc-by-4.0");
    assert_eq!(resolve_license(Some("cc-by-4.0")).name, "CC BY 4.0");
    assert_eq!(resolve_license(Some("reservados")).url, None);
}
