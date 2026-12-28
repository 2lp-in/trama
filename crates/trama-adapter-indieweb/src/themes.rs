//! Galeria de temas embutidos (ticket #117, SPEC-039): tema é
//! só pele — variáveis CSS em duas variantes (clara e escura)
//! sobre a mesma estrutura HTML de sempre.
//!
//! O registro é fechado e mora no binário: tema novo é entrada
//! nova aqui, sem tocar em resolução, painel nem renderização.
//! Nenhum tema emite HTML, classe ou recurso externo; a folha
//! de um tema é o bloco de variáveis dele + a folha estrutural
//! compartilhada, que lê tudo por `var(--trama-*)`.

/// Um tema da galeria: identidade estável (é o que se grava por
/// tenant), nome e descrição pra operadora escolher no painel, e
/// as variáveis das variantes clara (`:root`) e escura
/// (`prefers-color-scheme: dark` de quem visita).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// Variáveis da variante clara, como pares (nome, valor).
    pub light: &'static [(&'static str, &'static str)],
    /// Variáveis da variante escura: só o que muda da clara.
    pub dark: &'static [(&'static str, &'static str)],
}

impl Theme {
    /// O valor de uma variável do tema, numa variante.
    pub fn variable(&self, dark: bool, name: &str) -> Option<&'static str> {
        let set = if dark { self.dark } else { self.light };
        set.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
    }

    /// A folha completa do tema: as variáveis das duas variantes
    /// e a folha estrutural compartilhada lendo as variáveis.
    pub fn css(&self) -> String {
        let mut out = String::from(":root {\n");
        for (name, value) in self.light {
            out.push_str(&format!("  {name}: {value};\n"));
        }
        out.push_str("}\n@media (prefers-color-scheme: dark) {\n  :root {\n");
        for (name, value) in self.dark {
            out.push_str(&format!("    {name}: {value};\n"));
        }
        out.push_str("  }\n}\n");
        out.push_str(STRUCTURAL_CSS);
        out
    }
}

/// Folha estrutural única (SPEC-039): layout e componentes,
/// iguais para todos os temas — só lê variáveis. Foco visível
/// mora aqui (R2): tema nenhum o desfaz, porque tema é só o
/// bloco de variáveis acima.
const STRUCTURAL_CSS: &str = "\
body { font-family: var(--trama-font); background: var(--trama-bg); \
color: var(--trama-fg); max-width: var(--trama-width); margin: 0 auto; \
padding: var(--trama-padding); line-height: var(--trama-line-height); }
img { max-width: 100%; height: auto; }
article, section { margin-block: var(--trama-block-gap); }
p { margin-block: var(--trama-paragraph-gap); }
.syndication { font-size: 0.875em; opacity: 0.75; }
a { color: var(--trama-link); }
:focus-visible { outline: 2px solid var(--trama-link); outline-offset: 2px; }
";

/// O tema da casa: o visual da SPEC-029 virando tema — pilha de
/// fontes do sistema, 42rem de leitura, entrelinha 1.6 e a
/// variante escura de sempre. Na clara, fundo/texto/link são as
/// cores de sistema do navegador (`Canvas`/`CanvasText`/
/// `LinkText`): os padrões que vigoravam sem regra nenhuma,
/// agora nomeados como variáveis.
const CASA: Theme = Theme {
    id: "casa",
    name: "Da casa",
    description: "O visual clássico do Trama: fonte do sistema, leitura \
                  confortável em 42rem e escuro pelo sistema de quem visita.",
    light: &[
        (
            "--trama-font",
            "system-ui, -apple-system, \"Segoe UI\", Roboto, sans-serif",
        ),
        ("--trama-width", "42rem"),
        ("--trama-line-height", "1.6"),
        ("--trama-padding", "1rem"),
        ("--trama-block-gap", "1.5rem"),
        ("--trama-paragraph-gap", "0.75rem"),
        ("--trama-bg", "Canvas"),
        ("--trama-fg", "CanvasText"),
        ("--trama-link", "LinkText"),
    ],
    dark: &[
        ("--trama-bg", "#16181d"),
        ("--trama-fg", "#e8e8e8"),
        ("--trama-link", "#8ab4f8"),
    ],
};

/// A galeria de temas embutidos, na ordem em que o painel a
/// lista. Neste ciclo, só o da casa; Maré e o terceiro tema
/// entram aqui no ciclo B do #117.
const GALLERY: &[Theme] = &[CASA];

/// A galeria de temas embutidos.
pub fn gallery() -> &'static [Theme] {
    GALLERY
}

/// O tema padrão de todo tenant sem escolha: o da casa.
pub fn default_theme() -> &'static Theme {
    &CASA
}

/// Um tema da galeria pelo id gravado; `None` se o id não é da
/// galeria.
pub fn theme_by_id(id: &str) -> Option<&'static Theme> {
    GALLERY.iter().find(|theme| theme.id == id)
}

/// Resolve o tema vigente de um tenant a partir do id
/// escolhido: sem escolha, ou com id que a galeria não conhece,
/// vale o tema da casa (SPEC-039 — a página pública nunca
/// quebra por causa da pele).
pub fn resolve_theme(id: Option<&str>) -> &'static Theme {
    id.and_then(theme_by_id).unwrap_or_else(default_theme)
}
