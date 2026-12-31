//! Registro de licenças de conteúdo (ticket #141, SPEC-040):
//! a licença que o rodapé declara, escolhida pela operadora
//! no painel e gravada por tenant.
//!
//! O registro é fechado e mora no binário, no molde da galeria
//! de temas (SPEC-039): licença nova é entrada nova aqui, sem
//! tocar em resolução, painel nem renderização. Cada entrada
//! tem `id` estável (é o que se grava por tenant), nome curto
//! (é o que o rodapé e o painel mostram) e a URL oficial da
//! deed — `None` só em "todos os direitos reservados", que não
//! tem deed.

/// Uma licença do registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct License {
    pub id: &'static str,
    pub name: &'static str,
    pub url: Option<&'static str>,
}

/// O padrão da casa (padrão nº 1 da sabatina do #141, comentário
/// 33186 do ticket): sem escolha gravada, o conteúdo é
/// CC BY-SA 4.0 — a mesma licença do satélite `LICENSE-MEDIA`
/// da fábrica.
pub const DEFAULT_LICENSE_ID: &str = "cc-by-sa-4.0";

const CC0_1_0: License = License {
    id: "cc0-1.0",
    name: "CC0 1.0",
    url: Some("https://creativecommons.org/publicdomain/zero/1.0/"),
};

const CC_BY_4_0: License = License {
    id: "cc-by-4.0",
    name: "CC BY 4.0",
    url: Some("https://creativecommons.org/licenses/by/4.0/"),
};

const CC_BY_SA_4_0: License = License {
    id: "cc-by-sa-4.0",
    name: "CC BY-SA 4.0",
    url: Some("https://creativecommons.org/licenses/by-sa/4.0/"),
};

const CC_BY_NC_4_0: License = License {
    id: "cc-by-nc-4.0",
    name: "CC BY-NC 4.0",
    url: Some("https://creativecommons.org/licenses/by-nc/4.0/"),
};

const CC_BY_NC_SA_4_0: License = License {
    id: "cc-by-nc-sa-4.0",
    name: "CC BY-NC-SA 4.0",
    url: Some("https://creativecommons.org/licenses/by-nc-sa/4.0/"),
};

const CC_BY_ND_4_0: License = License {
    id: "cc-by-nd-4.0",
    name: "CC BY-ND 4.0",
    url: Some("https://creativecommons.org/licenses/by-nd/4.0/"),
};

const CC_BY_NC_ND_4_0: License = License {
    id: "cc-by-nc-nd-4.0",
    name: "CC BY-NC-ND 4.0",
    url: Some("https://creativecommons.org/licenses/by-nc-nd/4.0/"),
};

const RESERVADOS: License = License {
    id: "reservados",
    name: "Todos os direitos reservados",
    url: None,
};

/// O registro fechado, na ordem em que o painel o lista: o
/// padrão da casa primeiro, a família CC 4.0, o CC0 e, por
/// último, o silêncio licenciado de "reservados".
const LICENSES: &[License] = &[
    CC_BY_SA_4_0,
    CC_BY_4_0,
    CC_BY_NC_4_0,
    CC_BY_NC_SA_4_0,
    CC_BY_ND_4_0,
    CC_BY_NC_ND_4_0,
    CC0_1_0,
    RESERVADOS,
];

impl Default for License {
    fn default() -> Self {
        CC_BY_SA_4_0
    }
}

/// O registro inteiro, pra quem lista (o painel).
pub fn license_registry() -> &'static [License] {
    LICENSES
}

/// Uma licença do registro pelo id gravado; `None` se o id
/// não é do registro.
pub fn license_by_id(id: &str) -> Option<&'static License> {
    LICENSES.iter().find(|license| license.id == id)
}

/// A licença vigente de um tenant a partir do id gravado:
/// sem gravação — ou com id fora do registro — vale o padrão
/// da casa (SPEC-040: a página pública nunca quebra por causa
/// de configuração; a escrita estrita é no painel).
pub fn resolve_license(id: Option<&str>) -> License {
    id.and_then(license_by_id).copied().unwrap_or_default()
}
