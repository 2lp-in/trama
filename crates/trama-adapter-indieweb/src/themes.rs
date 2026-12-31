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
    /// Regras próprias do tema (#139, SPEC-039): bloco CSS do
    /// próprio tema, emitido depois da folha estrutural. Vazio
    /// nos temas de pura pele; o Diário o usa pro tratamento
    /// por tipo de entrada. As regras só miram as classes da
    /// base (mf2, `entry--*` e componentes nomeados) — tema
    /// nenhum emite HTML nem recurso externo.
    pub extra_css: &'static str,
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
        out.push_str(self.extra_css);
        out
    }
}

/// Folha estrutural única (SPEC-039): layout e componentes,
/// iguais para todos os temas — só lê variáveis. Foco visível
/// mora aqui (R2): tema nenhum o desfaz, porque tema é só o
/// bloco de variáveis acima. A separação entre entradas da
/// lista (`h-feed`, ticket #127) também mora aqui: a regra do
/// irmão adjacente lê `--trama-separator` do tema, com
/// fallback pra cor do texto — tema sem a variável ainda
/// separa, porque a fronteira é estrutura, não pele. O layout
/// da identidade do h-card rico (foto ao lado dos nomes,
/// ticket #141, SPEC-040) mora aqui pelo mesmo motivo.
const STRUCTURAL_CSS: &str = "\
body { font-family: var(--trama-font); background: var(--trama-bg); \
color: var(--trama-fg); max-width: var(--trama-width); margin: 0 auto; \
padding: var(--trama-padding); line-height: var(--trama-line-height); }
img { max-width: 100%; height: auto; }
article, section { margin-block: var(--trama-block-gap); }
.h-feed .h-entry + .h-entry { border-top: var(--trama-separator, 1px solid var(--trama-fg)); padding-top: var(--trama-block-gap); }
p { margin-block: var(--trama-paragraph-gap); }
.h-card-identity { display: flex; align-items: center; gap: 1rem; }
.h-card-identity .u-photo { width: 4rem; height: 4rem; object-fit: cover; \
border-radius: 50%; flex: none; }
.h-card-names { margin-block: 0; }
.h-card-links a { margin-right: 1em; }
.syndication { font-size: 0.875em; opacity: 0.75; }
.page-footer { margin-block: var(--trama-block-gap); border-top: 1px solid \
color-mix(in srgb, var(--trama-fg) 40%, transparent); \
padding-top: var(--trama-paragraph-gap); font-size: 0.875em; }
a { color: var(--trama-link); }
:focus-visible { outline: 2px solid var(--trama-link); outline-offset: 2px; }
h1, h2, h3 { font-variant-caps: var(--trama-heading-caps, normal); }
article + article { border-top: 1px solid var(--trama-rule, transparent); }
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
        ("--trama-separator", "1px solid #9aa3ad"),
    ],
    dark: &[
        ("--trama-bg", "#16181d"),
        ("--trama-fg", "#e8e8e8"),
        ("--trama-link", "#8ab4f8"),
        ("--trama-separator", "1px solid #4a505c"),
    ],
    extra_css: "",
};

/// Maré: o tema da Blau (SPEC-039, ciclo B do #117) — azuis
/// profundos com um acento quente, pensado pra leitura longa
/// e noturna. O acento é a cor do link (âmbar queimado na
/// clara, âmbar quente na escura); a pilha é a serifa do
/// sistema (fonte do sistema, nada hospedado nem externo) e a
/// entrelinha 1.75 é a mais folgada da galeria.
const MARE: Theme = Theme {
    id: "mare",
    name: "Maré",
    description: "Azuis profundos com um acento quente: serifa do sistema, \
                  coluna de 40rem e entrelinha folgada pra leitura longa, \
                  de dia ou de noite.",
    light: &[
        (
            "--trama-font",
            "Georgia, \"Palatino Linotype\", \"Book Antiqua\", Palatino, serif",
        ),
        ("--trama-width", "40rem"),
        ("--trama-line-height", "1.75"),
        ("--trama-padding", "1.25rem"),
        ("--trama-block-gap", "1.75rem"),
        ("--trama-paragraph-gap", "0.9rem"),
        ("--trama-bg", "#edf3f6"),
        ("--trama-fg", "#0e2a3f"),
        ("--trama-link", "#9c4400"),
        ("--trama-separator", "1px solid #7fa6ba"),
    ],
    dark: &[
        ("--trama-bg", "#081826"),
        ("--trama-fg", "#d9e8f2"),
        ("--trama-link", "#ffb35c"),
        ("--trama-separator", "1px solid #2e5a7a"),
    ],
    extra_css: "",
};

/// Mata: o terceiro tema da galeria (SPEC-039, ciclo B do
/// #117) — os verdes da mata, contraponto dos azuis da Maré.
/// Pilha sans do sistema, coluna mais larga (44rem) e
/// entrelinha 1.65.
const MATA: Theme = Theme {
    id: "mata",
    name: "Mata",
    description: "Os verdes da mata: fonte do sistema, coluna larga de \
                  44rem e um verde profundo que descansa a vista.",
    light: &[
        (
            "--trama-font",
            "system-ui, -apple-system, \"Segoe UI\", Roboto, sans-serif",
        ),
        ("--trama-width", "44rem"),
        ("--trama-line-height", "1.65"),
        ("--trama-padding", "1rem"),
        ("--trama-block-gap", "1.5rem"),
        ("--trama-paragraph-gap", "0.8rem"),
        ("--trama-bg", "#f2f6ee"),
        ("--trama-fg", "#1c3320"),
        ("--trama-link", "#0f5a2a"),
        ("--trama-separator", "1px solid #7aa982"),
    ],
    dark: &[
        ("--trama-bg", "#0b1a10"),
        ("--trama-fg", "#dcede2"),
        ("--trama-link", "#93d99a"),
        ("--trama-separator", "1px solid #356b45"),
    ],
    extra_css: "",
};

/// Caderno: o quarto tema da galeria (SPEC-039, #128) — a
/// página de um livro bem editado como referência da casa.
/// Papel branco de verdade, tinta preta, um acento só (o
/// carmim de editor, que é a cor do link; na escura, o mesmo
/// carmim aclarado pelo contraste), serifa de livro só do
/// sistema, coluna de 38rem, entrelinha 1.8 — a mais generosa
/// da galeria —, títulos em versalete e fio fino entre posts
/// (as variáveis `--trama-heading-caps` e `--trama-rule`, que
/// só ele declara; os demais temas seguem nos fallbacks da
/// folha estrutural). Como todo tema da galeria (#127), ele
/// também declara `--trama-separator` nas duas variantes —
/// o fio fino, na cor do seu `--trama-rule`.
const CADERNO: Theme = Theme {
    id: "caderno",
    name: "Caderno",
    description: "A página de um livro bem editado: papel branco, tinta \
                  preta, um acento carmim, versalete nos títulos e a \
                  entrelinha mais generosa da galeria.",
    light: &[
        (
            "--trama-font",
            "\"Iowan Old Style\", \"Palatino Linotype\", \"Book Antiqua\", \
             Palatino, Georgia, serif",
        ),
        ("--trama-width", "38rem"),
        ("--trama-line-height", "1.8"),
        ("--trama-padding", "1.25rem"),
        ("--trama-block-gap", "2rem"),
        ("--trama-paragraph-gap", "1rem"),
        ("--trama-bg", "#ffffff"),
        ("--trama-fg", "#16130e"),
        ("--trama-link", "#7f1d1d"),
        ("--trama-heading-caps", "small-caps"),
        ("--trama-rule", "#d9d2c2"),
        ("--trama-separator", "1px solid #d9d2c2"),
    ],
    dark: &[
        ("--trama-bg", "#171512"),
        ("--trama-fg", "#ede8dc"),
        ("--trama-link", "#e39a87"),
        ("--trama-rule", "#3d382f"),
        ("--trama-separator", "1px solid #3d382f"),
    ],
    extra_css: "",
};

/// As regras próprias do Diário (#139): o tratamento por
/// tipo de entrada, sobre as classes que a base carimba
/// (`entry--*`) e o bloco de contexto do reply. A lista segue
/// sincera — ordem cronológica, sem grade nem destaque —; o
/// que muda é a apresentação de cada tipo: artigo com título
/// de artigo, foto que domina a página, reply com o contexto
/// em destaque e like/repost/bookmark como linhas curtas.
const DIARIO_CSS: &str = "\
.entry--article h1.p-name { font-family: Georgia, \"Times New Roman\", serif; \
font-size: 2.1em; line-height: 1.15; }
.entry--article .p-summary { font-size: 1.12em; }
.entry--note .e-content { font-size: 1.06em; }
.entry--photo img.u-photo { width: 100%; }
main:not(.h-feed) .entry--photo img.u-photo { \
width: calc(100% + 2 * var(--trama-padding)); max-width: none; \
margin-left: calc(-1 * var(--trama-padding)); }
.reply-context { border-left: 3px solid var(--trama-link); \
padding-left: var(--trama-paragraph-gap); font-size: 0.95em; opacity: 0.9; }
.h-feed .entry--like, .h-feed .entry--repost, .h-feed .entry--bookmark { \
font-size: 0.925em; margin-block: 0.75rem; }
";

/// Diário: o quinto tema da galeria (#139, SPEC-039),
/// batizado pela Lumen — o blog clássico por tipo de post,
/// piloto dos temas complexos. Pilha sans da era (Lucida
/// Grande/Verdana), coluna de 40rem, entrelinha 1.7, respiro
/// generoso entre blocos e o azul clássico de link `#21759b`
/// na clara (5.01:1 sobre o fundo); na escura, fundo azulado
/// profundo e o link aclarado `#7fb6d9` (8.45:1) — paletas
/// medidas registradas na SPEC-039. É o primeiro tema a
/// falar a língua por tipo (`extra_css`), sem tocar na
/// estrutura: a pele ganhou sintaxe, não estrutura.
const DIARIO: Theme = Theme {
    id: "diario",
    name: "Diário",
    description: "O blog clássico por tipo de post: lista sincera em \
                  ordem cronológica, artigo com título de artigo, foto \
                  que domina a página e curtidas como linhas curtas.",
    light: &[
        (
            "--trama-font",
            "\"Lucida Grande\", \"Lucida Sans Unicode\", Verdana, system-ui, sans-serif",
        ),
        ("--trama-width", "40rem"),
        ("--trama-line-height", "1.7"),
        ("--trama-padding", "1.25rem"),
        ("--trama-block-gap", "2rem"),
        ("--trama-paragraph-gap", "0.9rem"),
        ("--trama-bg", "#fcfcfa"),
        ("--trama-fg", "#191919"),
        ("--trama-link", "#21759b"),
        ("--trama-separator", "1px solid #c9cfd6"),
    ],
    dark: &[
        ("--trama-bg", "#0f141a"),
        ("--trama-fg", "#e8ebee"),
        ("--trama-link", "#7fb6d9"),
        ("--trama-separator", "1px solid #33424f"),
    ],
    extra_css: DIARIO_CSS,
};

/// A galeria de temas embutidos, na ordem em que o painel a
/// lista: da casa, Maré, Mata, Caderno e Diário (Decisão 6 do
/// #108, o #128 e o #139).
const GALLERY: &[Theme] = &[CASA, MARE, MATA, CADERNO, DIARIO];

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
