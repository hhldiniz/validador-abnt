//! Modelo neutro de documento, independente do formato de origem
//! (.docx, .odt ou texto puro). As regras ABNT trabalham só sobre ele.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Docx,
    Odt,
    PlainText,
}

impl SourceKind {
    pub fn label(self) -> &'static str {
        match self {
            SourceKind::Docx => "Word (.docx)",
            SourceKind::Odt => "OpenDocument (.odt)",
            SourceKind::PlainText => "Texto puro",
        }
    }

    /// Texto puro não carrega fonte, margens, espaçamento etc.
    pub fn has_formatting(self) -> bool {
        !matches!(self, SourceKind::PlainText)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

impl Align {
    pub fn label(self) -> &'static str {
        match self {
            Align::Left => "à esquerda",
            Align::Center => "centralizado",
            Align::Right => "à direita",
            Align::Justify => "justificado",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LineSpacing {
    /// Múltiplo da altura da linha: 1.0 = simples, 1.5 = um e meio.
    Multiple(f32),
    /// Valor fixo, em pontos.
    Exact(f32),
    /// "Pelo menos", em pontos.
    AtLeast(f32),
    #[default]
    Unknown,
}

impl LineSpacing {
    pub fn describe(self) -> String {
        match self {
            LineSpacing::Multiple(m) => format!("{}", fmt_num(m)),
            LineSpacing::Exact(p) => format!("exatamente {} pt", fmt_num(p)),
            LineSpacing::AtLeast(p) => format!("pelo menos {} pt", fmt_num(p)),
            LineSpacing::Unknown => "desconhecido".into(),
        }
    }

    pub fn is_one_and_half(self) -> bool {
        matches!(self, LineSpacing::Multiple(m) if (m - 1.5).abs() < 0.06)
    }

    pub fn is_single(self) -> bool {
        match self {
            LineSpacing::Multiple(m) => m <= 1.16,
            // Espaçamento fixo de até ~14pt equivale a simples para fonte 10–12.
            LineSpacing::Exact(p) | LineSpacing::AtLeast(p) => p <= 14.5,
            LineSpacing::Unknown => true,
        }
    }
}

pub fn fmt_num(v: f32) -> String {
    let r = (v * 100.0).round() / 100.0;
    let s = format!("{r:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}

#[derive(Debug, Clone, Default)]
pub struct Paragraph {
    /// Posição (1-based) do parágrafo no documento, para referência na interface.
    pub number: usize,
    pub text: String,
    pub style_name: String,
    /// Fonte predominante (por número de caracteres) nas partes do parágrafo.
    pub font: Option<String>,
    /// Tamanho predominante em pontos.
    pub size_pt: Option<f32>,
    pub bold: bool,
    pub caps: bool,
    pub line_spacing: LineSpacing,
    pub align: Align,
    pub indent_left_cm: f32,
    /// Recuo da primeira linha (negativo = deslocamento/hanging).
    pub indent_first_cm: f32,
    pub space_before_pt: f32,
    pub space_after_pt: f32,
    /// Nível de estrutura de tópicos (1 = seção primária), quando o editor informa.
    pub outline_level: Option<u8>,
    /// Numeração automática (lista/estrutura de tópicos) aplicada ao parágrafo.
    pub auto_number: Option<String>,
    /// Item de lista (com marcador ou numeração automática).
    pub list_item: bool,
    pub in_table: bool,
    pub has_drawing: bool,
    /// O parágrafo começa numa nova página (quebra de página/seção).
    pub starts_new_page: bool,
    /// Faz parte de um sumário gerado automaticamente.
    pub is_toc: bool,
    /// Índice em `Document::pages` do estilo de página/seção onde o parágrafo está.
    pub page_style: usize,
}

impl Paragraph {
    pub fn trimmed(&self) -> &str {
        self.text.trim()
    }

    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && !self.has_drawing
    }

    pub fn excerpt(&self) -> String {
        excerpt(&self.text, 90)
    }
}

pub fn excerpt(text: &str, max: usize) -> String {
    let t: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() <= max {
        t
    } else {
        let mut s: String = t.chars().take(max).collect();
        s.push('…');
        s
    }
}

#[derive(Debug, Clone, Default)]
pub struct PageSetup {
    pub name: String,
    pub width_cm: f32,
    pub height_cm: f32,
    pub margin_top_cm: f32,
    pub margin_bottom_cm: f32,
    pub margin_left_cm: f32,
    pub margin_right_cm: f32,
    /// Distância do cabeçalho até a borda superior, se conhecida.
    pub header_distance_cm: Option<f32>,
    pub landscape: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageNumberPlace {
    Header,
    Footer,
}

#[derive(Debug, Clone)]
pub struct PageNumberField {
    pub place: PageNumberPlace,
    pub align: Align,
    pub size_pt: Option<f32>,
    /// Campo condicional (ex.: `IF PAGE > 3`), comum para ocultar a numeração na capa.
    pub conditional: bool,
    /// Índice em `Document::pages` do estilo de página/seção que exibe este número.
    pub page_style: usize,
    /// Vale só para a primeira página da seção/estilo.
    pub first_page_only: bool,
}

#[derive(Debug, Clone)]
pub struct Document {
    pub kind: SourceKind,
    pub file_name: String,
    pub paragraphs: Vec<Paragraph>,
    pub pages: Vec<PageSetup>,
    pub page_numbers: Vec<PageNumberField>,
    pub footnotes: Vec<Paragraph>,
    /// O documento usa estilos de título (Título 1, Heading 1...) ou nível de tópico.
    pub uses_heading_styles: bool,
}
