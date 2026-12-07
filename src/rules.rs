//! Regras de validação ABNT para Trabalhos de Conclusão de Curso.
//!
//! Normas consideradas:
//! - NBR 14724:2011 — Trabalhos acadêmicos (estrutura e apresentação)
//! - NBR 6024:2012  — Numeração progressiva das seções
//! - NBR 6027:2012  — Sumário
//! - NBR 6028:2021  — Resumo
//! - NBR 10520:2023 — Citações
//! - NBR 6023:2018  — Referências

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::model::*;

// ---------------------------------------------------------------------------
// Resultado
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Erro,
    Aviso,
    Info,
    Ok,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Erro => "Erro",
            Severity::Aviso => "Aviso",
            Severity::Info => "Info",
            Severity::Ok => "Conforme",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Estrutura,
    Pagina,
    Texto,
    Titulos,
    Resumo,
    Sumario,
    Citacoes,
    Referencias,
    Ilustracoes,
    Paginacao,
    Notas,
}

impl Category {
    pub const ALL: [Category; 11] = [
        Category::Estrutura,
        Category::Pagina,
        Category::Texto,
        Category::Titulos,
        Category::Resumo,
        Category::Sumario,
        Category::Citacoes,
        Category::Referencias,
        Category::Ilustracoes,
        Category::Paginacao,
        Category::Notas,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Estrutura => "Estrutura do trabalho",
            Category::Pagina => "Papel e margens",
            Category::Texto => "Formatação do texto",
            Category::Titulos => "Títulos e seções",
            Category::Resumo => "Resumo e palavras-chave",
            Category::Sumario => "Sumário",
            Category::Citacoes => "Citações",
            Category::Referencias => "Referências",
            Category::Ilustracoes => "Ilustrações e tabelas",
            Category::Paginacao => "Paginação",
            Category::Notas => "Notas de rodapé",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Occurrence {
    /// Número do parágrafo (1-based), quando aplicável.
    pub para: Option<usize>,
    pub excerpt: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub category: Category,
    pub severity: Severity,
    pub title: String,
    pub message: String,
    pub norm: &'static str,
    pub occurrences: Vec<Occurrence>,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub file_name: String,
    pub kind: SourceKind,
    pub paragraphs: usize,
    pub words: usize,
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn count(&self, s: Severity) -> usize {
        self.findings.iter().filter(|f| f.severity == s).count()
    }

    /// Percentual de verificações conformes entre as que deram resultado conclusivo.
    pub fn score(&self) -> f32 {
        let ok = self.count(Severity::Ok) as f32;
        let err = self.count(Severity::Erro) as f32;
        let warn = self.count(Severity::Aviso) as f32;
        let total = ok + err + warn * 0.5;
        if total == 0.0 { 0.0 } else { ok / total * 100.0 }
    }

    pub fn to_text(&self) -> String {
        let mut s = String::new();
        s.push_str("RELATÓRIO DE VALIDAÇÃO ABNT — TCC\n");
        s.push_str(&format!("Arquivo: {} ({})\n", self.file_name, self.kind.label()));
        s.push_str(&format!(
            "Parágrafos: {} | Palavras: {}\nErros: {} | Avisos: {} | Conformes: {} | Informativos: {}\n",
            self.paragraphs,
            self.words,
            self.count(Severity::Erro),
            self.count(Severity::Aviso),
            self.count(Severity::Ok),
            self.count(Severity::Info)
        ));
        s.push_str(&format!("Índice de conformidade: {:.0}%\n", self.score()));
        for cat in Category::ALL {
            let items: Vec<_> = self.findings.iter().filter(|f| f.category == cat).collect();
            if items.is_empty() {
                continue;
            }
            s.push_str(&format!("\n== {} ==\n", cat.label()));
            for f in items {
                s.push_str(&format!("\n[{}] {}\n", f.severity.label().to_uppercase(), f.title));
                s.push_str(&format!("  {}\n", f.message));
                if !f.norm.is_empty() {
                    s.push_str(&format!("  Norma: {}\n", f.norm));
                }
                for o in &f.occurrences {
                    let loc = o.para.map(|p| format!("§{p}: ")).unwrap_or_default();
                    let det = if o.detail.is_empty() { String::new() } else { format!(" — {}", o.detail) };
                    s.push_str(&format!("    • {loc}{}{det}\n", o.excerpt));
                }
            }
        }
        s
    }
}

// ---------------------------------------------------------------------------
// Utilidades de texto
// ---------------------------------------------------------------------------

/// Maiúsculas, sem acentos e com espaços normalizados — para comparar títulos.
pub fn fold(s: &str) -> String {
    let mapped: String = s
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'E',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
            'ç' | 'Ç' => 'C',
            'ñ' | 'Ñ' => 'N',
            '\u{a0}' | '\t' => ' ',
            c => c.to_uppercase().next().unwrap_or(c),
        })
        .collect();
    mapped.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn word_count(s: &str) -> usize {
    s.split_whitespace()
        .filter(|w| w.chars().any(|c| c.is_alphanumeric()))
        .count()
}

fn approx(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

fn occ(p: &Paragraph, detail: impl Into<String>) -> Occurrence {
    Occurrence {
        para: Some(p.number),
        excerpt: p.excerpt(),
        detail: detail.into(),
    }
}

fn occ_text(excerpt: impl Into<String>, detail: impl Into<String>) -> Occurrence {
    Occurrence {
        para: None,
        excerpt: excerpt.into(),
        detail: detail.into(),
    }
}

static RE_HEAD_NUM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\d{1,2}(?:\.\d{1,2}){0,7})(\.)?(\))?\s*([-–—:])?\s*(\p{L}.*)$").unwrap()
});
static RE_TOC_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\S.*?(?:\.{2,}|…+|_{2,}|\t|\s)\s*\d{1,4}\s*$").unwrap());
static RE_TOC_TAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\s\.…_\t]*\d{1,4}\s*$").unwrap());
static RE_CAPTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(Figura|Quadro|Tabela|Gráfico|Grafico|Fotografia|Mapa|Desenho|Esquema|Fluxograma|Organograma|Planta|Retrato|Ilustração|Imagem|Diagrama|Lâmina|Prancha)\s+(\d+(?:[.\-]\d+)?)\s*([–—\-:.])?\s*(.*)$").unwrap()
});
static RE_QUOTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"[“"]([^”"]{12,}?)[”"]"#).unwrap());
static RE_PAREN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(([^()]{3,250})\)").unwrap());
static RE_YEAR_TAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.+?),\s*((?:1[5-9]\d{2}|20\d{2})[a-z]?|\[(?:1[5-9]|20)[\d\-]{2}\??\]|s\.\s?d\.)\s*(?:,\s*(.*))?$").unwrap()
});
static RE_NARRATIVE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[^\p{L}])(\p{Lu}[\p{L}'’\-]+(?:,\s+\p{Lu}[\p{L}'’\-]+)*(?:\s+(?:e|and|&)\s+\p{Lu}[\p{L}'’\-]+)?(?:\s+et\s+al\.?)?)\s+\(((?:1[5-9]\d{2}|20\d{2})[a-z]?)(?:\s*,\s*([^)]*))?\)").unwrap()
});
static RE_PAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bp\.\s*\d|\bp\.\s*[ivxlc]+\b|\bn\.\s?p\.|\bs\.\s?p\.|\bf\.\s*\d|\bpos\.|\bposição").unwrap()
});
static RE_YEAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(1[5-9]\d{2}|20\d{2})\b|\[(?:1[5-9]|20)[\d\-]{2}\??\]|\[s\.\s?d\.\]").unwrap());
static RE_REF_NUMBERED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(\[\d{1,3}\]|\d{1,3}[.)])\s+").unwrap());
static RE_ET_AL_BAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bet\.?\s?al\b(?:[^.]|$)").unwrap());

// ---------------------------------------------------------------------------
// Classificação dos parágrafos
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Pre,
    Text,
    Post,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Known {
    Errata,
    Aprovacao,
    Dedicatoria,
    Agradecimentos,
    Epigrafe,
    Resumo,
    Abstract,
    ListaIlustracoes,
    ListaTabelas,
    ListaAbreviaturas,
    ListaSimbolos,
    ListaOutra,
    Sumario,
    Referencias,
    Glossario,
    Apendice,
    Anexo,
    Indice,
}

impl Known {
    fn label(self) -> &'static str {
        match self {
            Known::Errata => "Errata",
            Known::Aprovacao => "Folha de aprovação",
            Known::Dedicatoria => "Dedicatória",
            Known::Agradecimentos => "Agradecimentos",
            Known::Epigrafe => "Epígrafe",
            Known::Resumo => "Resumo",
            Known::Abstract => "Resumo em língua estrangeira",
            Known::ListaIlustracoes => "Lista de ilustrações",
            Known::ListaTabelas => "Lista de tabelas",
            Known::ListaAbreviaturas => "Lista de abreviaturas e siglas",
            Known::ListaSimbolos => "Lista de símbolos",
            Known::ListaOutra => "Lista",
            Known::Sumario => "Sumário",
            Known::Referencias => "Referências",
            Known::Glossario => "Glossário",
            Known::Apendice => "Apêndice",
            Known::Anexo => "Anexo",
            Known::Indice => "Índice",
        }
    }

    fn is_pre(self) -> bool {
        !matches!(
            self,
            Known::Referencias | Known::Glossario | Known::Apendice | Known::Anexo | Known::Indice
        )
    }

    /// Ordem prevista na NBR 14724:2011, 4.
    fn rank(self) -> u32 {
        match self {
            Known::Errata => 20,
            Known::Aprovacao => 30,
            Known::Dedicatoria => 40,
            Known::Agradecimentos => 50,
            Known::Epigrafe => 60,
            Known::Resumo => 70,
            Known::Abstract => 80,
            Known::ListaIlustracoes => 90,
            Known::ListaTabelas => 91,
            Known::ListaAbreviaturas => 92,
            Known::ListaSimbolos => 93,
            Known::ListaOutra => 94,
            Known::Sumario => 100,
            Known::Referencias => 200,
            Known::Glossario => 210,
            Known::Apendice => 220,
            Known::Anexo => 230,
            Known::Indice => 240,
        }
    }
}

fn known_title(folded: &str) -> Option<Known> {
    let t = folded.trim_end_matches([':', '.']).trim();
    let k = match t {
        "ERRATA" => Known::Errata,
        "FOLHA DE APROVACAO" => Known::Aprovacao,
        "DEDICATORIA" => Known::Dedicatoria,
        "AGRADECIMENTOS" | "AGRADECIMENTO" => Known::Agradecimentos,
        "EPIGRAFE" => Known::Epigrafe,
        "RESUMO" => Known::Resumo,
        "ABSTRACT" | "RESUMEN" | "RESUME" | "RIASSUNTO" | "ZUSAMMENFASSUNG" => Known::Abstract,
        "SUMARIO" => Known::Sumario,
        "REFERENCIAS" | "REFERENCIAS BIBLIOGRAFICAS" | "BIBLIOGRAFIA" => Known::Referencias,
        "GLOSSARIO" => Known::Glossario,
        "INDICE" | "INDICE REMISSIVO" => Known::Indice,
        _ => {
            if let Some(rest) = t.strip_prefix("LISTA DE ") {
                if rest.contains("ILUSTRA") || rest.contains("FIGURA") || rest.contains("QUADRO") || rest.contains("GRAFICO") {
                    Known::ListaIlustracoes
                } else if rest.contains("TABELA") {
                    Known::ListaTabelas
                } else if rest.contains("ABREVIATURA") || rest.contains("SIGLA") {
                    Known::ListaAbreviaturas
                } else if rest.contains("SIMBOLO") {
                    Known::ListaSimbolos
                } else {
                    Known::ListaOutra
                }
            } else if t.starts_with("APENDICE") && t.len() < 160 {
                Known::Apendice
            } else if t.starts_with("ANEXO") && t.len() < 160 {
                Known::Anexo
            } else {
                return None;
            }
        }
    };
    Some(k)
}

#[derive(Debug, Clone)]
struct Heading {
    idx: usize,
    level: u8,
    /// Indicativo numérico (textual ou automático), ex.: "2.1".
    number: Option<String>,
    /// Problema de grafia no indicativo (ponto, hífen, travessão...).
    number_issue: Option<String>,
    title: String,
    known: Option<Known>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Empty,
    Heading,
    Toc,
    Caption,
    Source,
    LongQuote,
    ListItem,
    Table,
    Drawing,
    Body,
}

struct Analyzer<'a> {
    doc: &'a Document,
    p: &'a [Paragraph],
    fmt: bool,
    roles: Vec<Role>,
    parts: Vec<Part>,
    headings: Vec<Heading>,
    heading_at: HashMap<usize, usize>,
    toc_entries: Vec<usize>,
    text_start: usize,
    post_start: usize,
    findings: Vec<Finding>,
}

pub fn analyze(doc: &Document) -> Report {
    let mut a = Analyzer {
        doc,
        p: &doc.paragraphs,
        fmt: doc.kind.has_formatting(),
        roles: vec![Role::Body; doc.paragraphs.len()],
        parts: vec![Part::Text; doc.paragraphs.len()],
        headings: Vec::new(),
        heading_at: HashMap::new(),
        toc_entries: Vec::new(),
        text_start: 0,
        post_start: doc.paragraphs.len(),
        findings: Vec::new(),
    };
    a.classify();

    a.check_structure();
    if a.fmt {
        a.check_page_setup();
        a.check_body_text();
        a.check_long_quotes();
        a.check_pagination();
        a.check_footnotes();
        a.check_small_sizes();
    } else {
        a.push(
            Category::Texto,
            Severity::Info,
            "Arquivo sem formatação",
            "Arquivos de texto puro não guardam fonte, margens, espaçamento, alinhamento nem paginação. Essas verificações foram ignoradas; para validá-las, use o arquivo .docx ou .odt.",
            "",
            vec![],
        );
    }
    a.check_headings();
    a.check_abstracts();
    a.check_toc();
    a.check_citations();
    a.check_references();
    a.check_illustrations();

    let words = doc.paragraphs.iter().map(|p| word_count(&p.text)).sum();
    let mut findings = a.findings;
    findings.sort_by_key(|f| (f.category, f.severity));
    Report {
        file_name: doc.file_name.clone(),
        kind: doc.kind,
        paragraphs: doc.paragraphs.iter().filter(|p| !p.is_empty()).count(),
        words,
        findings,
    }
}

impl<'a> Analyzer<'a> {
    fn push(
        &mut self,
        category: Category,
        severity: Severity,
        title: impl Into<String>,
        message: impl Into<String>,
        norm: &'static str,
        occurrences: Vec<Occurrence>,
    ) {
        self.findings.push(Finding {
            category,
            severity,
            title: title.into(),
            message: message.into(),
            norm,
            occurrences,
        });
    }

    /// Registra o resultado de uma verificação aplicada a vários parágrafos:
    /// conforme se não houver ocorrências, ou a severidade indicada caso contrário.
    #[allow(clippy::too_many_arguments)]
    fn result(
        &mut self,
        category: Category,
        fail: Severity,
        title: &str,
        ok_msg: String,
        fail_msg: String,
        norm: &'static str,
        occurrences: Vec<Occurrence>,
    ) {
        if occurrences.is_empty() {
            self.push(category, Severity::Ok, title, ok_msg, norm, vec![]);
        } else {
            self.push(category, fail, title, fail_msg, norm, occurrences);
        }
    }

    fn next_nonempty(&self, i: usize) -> Option<usize> {
        (i + 1..self.p.len()).find(|&j| !self.p[j].is_empty())
    }

    fn prev_nonempty(&self, i: usize) -> Option<usize> {
        (0..i).rev().find(|&j| !self.p[j].is_empty())
    }

    fn heading_known(&self, k: Known) -> Option<&Heading> {
        self.headings.iter().find(|h| h.known == Some(k))
    }

    /// Parágrafos (não vazios) do bloco que segue um título, até o próximo título.
    fn section_body(&self, h: &Heading) -> Vec<usize> {
        let mut out = Vec::new();
        for j in h.idx + 1..self.p.len() {
            if self.roles[j] == Role::Heading {
                break;
            }
            if !self.p[j].is_empty() {
                out.push(j);
            }
        }
        out
    }

    // -----------------------------------------------------------------------
    // Classificação
    // -----------------------------------------------------------------------

    fn classify(&mut self) {
        let n = self.p.len();
        // 1) Títulos conhecidos (Resumo, Sumário, Referências...) e blocos de sumário/listas.
        let mut toc_block = vec![false; n];
        for i in 0..n {
            let p = &self.p[i];
            let f = fold(p.trimmed());
            if f.is_empty() {
                continue;
            }
            let k = known_title(&strip_number(&f));
            if matches!(k, Some(Known::Sumario) | Some(Known::ListaIlustracoes) | Some(Known::ListaTabelas) | Some(Known::ListaAbreviaturas) | Some(Known::ListaSimbolos) | Some(Known::ListaOutra)) {
                // Entradas do sumário/lista: linhas com número de página no fim, ou geradas automaticamente.
                let mut j = i + 1;
                while j < n {
                    let q = &self.p[j];
                    if q.is_empty() {
                        j += 1;
                        continue;
                    }
                    let qt = q.trimmed();
                    let qk = known_title(&strip_number(&fold(qt)));
                    let abbreviation_list = matches!(k, Some(Known::ListaAbreviaturas) | Some(Known::ListaSimbolos));
                    if (q.is_toc || RE_TOC_LINE.is_match(qt) || (abbreviation_list && qt.len() < 160 && !q.starts_new_page)) && qk.is_none() {
                        toc_block[j] = true;
                        j += 1;
                    } else {
                        break;
                    }
                }
            }
        }

        // 2) Títulos.
        let allow_heuristic = !self.doc.uses_heading_styles;
        for i in 0..n {
            let p = &self.p[i];
            let text = p.trimmed();
            if text.is_empty() {
                self.roles[i] = if p.has_drawing { Role::Drawing } else { Role::Empty };
                continue;
            }
            let numbered_text = match &p.auto_number {
                Some(num) if p.outline_level.is_some() => format!("{} {}", num.trim(), text),
                _ => text.to_string(),
            };
            let caps_num = RE_HEAD_NUM.captures(&numbered_text);
            let title_part = caps_num
                .as_ref()
                .map(|c| c.get(5).unwrap().as_str().to_string())
                .unwrap_or_else(|| text.to_string());
            let folded_title = fold(&title_part);
            let known = known_title(&folded_title).filter(|_| text.chars().count() < 160);
            let in_toc = (p.is_toc || toc_block[i]) && known.is_none();

            let structural_core = {
                let t = folded_title.trim_end_matches([':', '.']);
                t == "INTRODUCAO" || t == "CONCLUSAO" || t == "CONCLUSOES" || t == "CONSIDERACOES FINAIS" || t == "DESENVOLVIMENTO"
            };

            let looks_like_title = text.chars().count() <= 140
                && word_count(text) <= 18
                && !text.ends_with(['.', ';', ',', ':'])
                && !p.in_table;

            let is_heading = !in_toc
                && !p.in_table
                && (known.is_some()
                    || (p.outline_level.is_some() && text.chars().count() <= 250)
                    || (structural_core && looks_like_title)
                    || (allow_heuristic
                        && looks_like_title
                        && caps_num
                            .as_ref()
                            .map(|c| {
                                let t = c.get(5).unwrap().as_str();
                                t.chars().next().map(|ch| ch.is_uppercase()).unwrap_or(false)
                            })
                            .unwrap_or(false)));

            if in_toc {
                self.roles[i] = Role::Toc;
                self.toc_entries.push(i);
                continue;
            }
            if is_heading {
                let (number, number_issue, level) = if let Some(c) = &caps_num {
                    let num = c.get(1).unwrap().as_str().to_string();
                    let mut issue = None;
                    if c.get(2).is_some() {
                        issue = Some("ponto após o indicativo numérico".to_string());
                    } else if c.get(3).is_some() {
                        issue = Some("parêntese após o indicativo numérico".to_string());
                    }
                    if let Some(sep) = c.get(4) {
                        issue = Some(format!("sinal \"{}\" entre o indicativo e o título", sep.as_str()));
                    }
                    let lvl = num.split('.').count() as u8;
                    (Some(num), issue, lvl)
                } else if let Some(an) = p.auto_number.as_ref().filter(|_| p.outline_level.is_some()) {
                    (
                        Some(an.trim().to_string()),
                        Some(format!("indicativo \"{}\" não está em algarismos arábicos", an.trim())),
                        p.outline_level.unwrap_or(1),
                    )
                } else {
                    (None, None, p.outline_level.unwrap_or(1))
                };
                let level = if known.is_some() && number.is_none() { 1 } else { level };
                self.heading_at.insert(i, self.headings.len());
                self.headings.push(Heading {
                    idx: i,
                    level,
                    number,
                    number_issue,
                    title: title_part.clone(),
                    known,
                });
                self.roles[i] = Role::Heading;
                continue;
            }

            let f = fold(text);
            self.roles[i] = if p.in_table {
                Role::Table
            } else if is_caption(text) {
                Role::Caption
            } else if f.starts_with("FONTE") && (f.starts_with("FONTE:") || f.starts_with("FONTES:") || f.starts_with("FONTE -") || f.starts_with("FONTE –")) {
                Role::Source
            } else if f.starts_with("NOTA:") || f.starts_with("NOTAS:") || f.starts_with("LEGENDA:") {
                Role::Source
            } else if p.list_item || starts_like_list(text) {
                Role::ListItem
            } else if self.fmt && text.chars().count() >= 40 && (p.indent_left_cm >= 2.5 || {
                let st = fold(&p.style_name);
                st.contains("CITAC") || st.contains("QUOTE")
            }) {
                Role::LongQuote
            } else {
                Role::Body
            };
        }

        // 3) Partes: pré-textual, textual e pós-textual.
        let sumario_idx = self.heading_known(Known::Sumario).map(|h| h.idx);
        let start = self
            .headings
            .iter()
            .find(|h| {
                h.known.is_none()
                    && sumario_idx.map(|s| h.idx > s).unwrap_or(true)
                    && (fold(&h.title).starts_with("INTRODU") || (h.number.is_some() && h.level == 1))
            })
            .or_else(|| self.headings.iter().find(|h| h.known.is_none() && h.number.is_some()))
            .map(|h| h.idx);
        // Sem introdução identificável: tudo depois do último elemento pré-textual.
        let start = start.unwrap_or_else(|| {
            self.headings
                .iter()
                .filter(|h| h.known.map(|k| k.is_pre()).unwrap_or(false))
                .map(|h| self.section_body(h).last().map(|x| x + 1).unwrap_or(h.idx + 1))
                .max()
                .unwrap_or(0)
        });
        self.text_start = start;
        self.post_start = self
            .headings
            .iter()
            .find(|h| h.idx > start && h.known.map(|k| !k.is_pre()).unwrap_or(false))
            .map(|h| h.idx)
            .unwrap_or(n);
        for i in 0..n {
            self.parts[i] = if i < self.text_start {
                Part::Pre
            } else if i < self.post_start {
                Part::Text
            } else {
                Part::Post
            };
        }
    }

    // -----------------------------------------------------------------------
    // Estrutura
    // -----------------------------------------------------------------------

    fn natureza_idx(&self) -> Option<usize> {
        (0..self.text_start.min(self.p.len())).find(|&i| {
            let f = fold(&self.p[i].text);
            (f.contains("TRABALHO DE CONCLUSAO") || f.contains("MONOGRAFIA") || f.contains("APRESENTAD") || f.contains("SUBMETID"))
                && (f.contains("REQUISITO") || f.contains("OBTENCAO") || f.contains("GRAU") || f.contains("TITULO DE") || f.contains("BACHAREL") || f.contains("LICENCIA") || f.contains("TECNOLOGO") || f.contains("ESPECIALISTA"))
        })
    }

    fn conclusion_heading(&self) -> Option<&Heading> {
        self.headings.iter().find(|h| {
            let f = fold(&h.title);
            h.known.is_none() && (f.starts_with("CONCLUS") || f.contains("CONSIDERACOES FINAIS"))
        })
    }

    fn check_structure(&mut self) {
        let cat = Category::Estrutura;
        let natureza = self.natureza_idx();
        let intro = self.headings.iter().find(|h| fold(&h.title).starts_with("INTRODU")).map(|h| h.idx);
        let concl = self.conclusion_heading().map(|h| h.idx);

        let required: Vec<(&str, bool)> = vec![
            ("Folha de rosto (com a natureza do trabalho)", natureza.is_some()),
            ("Resumo na língua vernácula", self.heading_known(Known::Resumo).is_some()),
            ("Resumo em língua estrangeira (Abstract)", self.heading_known(Known::Abstract).is_some()),
            ("Sumário", self.heading_known(Known::Sumario).is_some()),
            ("Introdução", intro.is_some()),
            ("Conclusão / Considerações finais", concl.is_some()),
            ("Referências", self.heading_known(Known::Referencias).is_some()),
        ];
        let missing: Vec<Occurrence> = required
            .iter()
            .filter(|(_, ok)| !ok)
            .map(|(n, _)| occ_text(*n, "não encontrado"))
            .collect();
        let found: Vec<&str> = required.iter().filter(|(_, ok)| *ok).map(|(n, _)| *n).collect();
        self.result(
            cat,
            Severity::Erro,
            "Elementos obrigatórios",
            format!("Todos os elementos obrigatórios foram encontrados: {}.", found.join("; ")),
            "Faltam elementos obrigatórios do TCC (ou seus títulos não seguem a grafia da norma, ex.: \"RESUMO\", \"ABSTRACT\", \"SUMÁRIO\", \"REFERÊNCIAS\").".into(),
            "NBR 14724:2011, 4.1 e 4.2",
            missing,
        );

        // Capa: o primeiro bloco de página deve conter o ano de entrega.
        if self.fmt {
            let first_page_end = (1..self.p.len()).find(|&i| self.p[i].starts_new_page).unwrap_or(self.p.len());
            let first_page_end = first_page_end.min(self.text_start.max(1));
            let cover_has_year = (0..first_page_end).any(|i| RE_YEAR.is_match(&self.p[i].text));
            let cover_is_rosto = natureza.map(|n| n < first_page_end).unwrap_or(false);
            if !cover_has_year || cover_is_rosto {
                self.push(
                    cat,
                    Severity::Aviso,
                    "Capa",
                    if cover_is_rosto {
                        "A primeira página já contém a natureza do trabalho (texto da folha de rosto). Verifique se a capa existe e se há quebra de página entre capa e folha de rosto."
                    } else {
                        "Não foi possível identificar o ano de depósito na primeira página. A capa deve conter: instituição (opcional), autor, título, subtítulo (se houver), número do volume (se houver), local e ano."
                    },
                    "NBR 14724:2011, 4.1.1",
                    vec![],
                );
            } else {
                self.push(cat, Severity::Ok, "Capa", "A primeira página contém o ano de depósito, como esperado na capa.", "NBR 14724:2011, 4.1.1", vec![]);
            }
        }

        // Folha de rosto: local e ano na mesma página da natureza.
        if let (Some(n), true) = (natureza, self.fmt) {
            let start = (0..=n).rev().find(|&i| self.p[i].starts_new_page).unwrap_or(0);
            let end = (n + 1..self.p.len()).find(|&i| self.p[i].starts_new_page).unwrap_or(self.p.len());
            let has_year = (start..end).filter(|&i| i != n).any(|i| RE_YEAR.is_match(&self.p[i].text));
            if has_year {
                self.push(cat, Severity::Ok, "Folha de rosto: local e ano", "A folha de rosto traz o ano de depósito.", "NBR 14724:2011, 4.2.1.1.1", vec![]);
            } else {
                self.push(cat, Severity::Aviso, "Folha de rosto: local e ano", "Não foi encontrado o ano na folha de rosto. Ela deve terminar com o local (cidade) e o ano de depósito.", "NBR 14724:2011, 4.2.1.1.1", vec![occ(&self.p[n], "página da natureza do trabalho sem ano")]);
            }
        }

        // Folha de aprovação.
        let has_approval = (0..self.text_start).any(|i| {
            let f = fold(&self.p[i].text);
            f.contains("BANCA EXAMINADORA") || f.contains("APROVAD")
        });
        if has_approval {
            self.push(cat, Severity::Ok, "Folha de aprovação", "Folha de aprovação identificada (banca examinadora / data de aprovação).", "NBR 14724:2011, 4.2.1.3", vec![]);
        } else {
            self.push(cat, Severity::Aviso, "Folha de aprovação", "Não foi encontrada a folha de aprovação (nome do autor, título, natureza, data de aprovação e banca examinadora). Ela é obrigatória na versão final.", "NBR 14724:2011, 4.2.1.3", vec![]);
        }

        // Natureza na folha de rosto: recuada do meio da mancha para a direita, espaço simples.
        if let (Some(n), true) = (natureza, self.fmt) {
            let p = &self.p[n];
            let mut o = Vec::new();
            if p.indent_left_cm < 6.0 && p.align != Align::Right {
                o.push(occ(p, format!("recuo esquerdo de {} cm; o texto deve ir do meio da mancha gráfica (~8 cm) para a margem direita", fmt_num(p.indent_left_cm))));
            }
            if !p.line_spacing.is_single() {
                o.push(occ(p, format!("espaçamento {} (deve ser simples)", p.line_spacing.describe())));
            }
            self.result(
                cat,
                Severity::Aviso,
                "Natureza do trabalho na folha de rosto",
                "O texto da natureza está recuado para a metade direita e em espaço simples.".into(),
                "O texto da natureza do trabalho deve ficar alinhado do meio da mancha gráfica para a margem direita, em espaço simples.".into(),
                "NBR 14724:2011, 4.2.1.1.1 e 5.2",
                o,
            );
        }

        // Elementos que não têm título.
        let untitled: Vec<Occurrence> = self
            .headings
            .iter()
            .filter(|h| matches!(h.known, Some(Known::Dedicatoria) | Some(Known::Epigrafe) | Some(Known::Aprovacao)))
            .map(|h| occ(&self.p[h.idx], format!("{} é elemento sem título", h.known.unwrap().label())))
            .collect();
        if !untitled.is_empty() {
            self.push(cat, Severity::Aviso, "Elementos sem título", "Folha de aprovação, dedicatória e epígrafe são elementos sem título e sem indicativo numérico.", "NBR 14724:2011, 5.2.4", untitled);
        }

        // Ordem dos elementos.
        let mut seq: Vec<(usize, u32, String)> = Vec::new();
        if let Some(n) = natureza {
            seq.push((n, 10, "Folha de rosto".into()));
        }
        for h in &self.headings {
            if let Some(k) = h.known {
                seq.push((h.idx, k.rank(), k.label().into()));
            }
        }
        if let Some(i) = intro {
            seq.push((i, 150, "Introdução".into()));
        }
        if let Some(c) = concl {
            seq.push((c, 160, "Conclusão".into()));
        }
        seq.sort_by_key(|(i, _, _)| *i);
        let mut max_seen: Option<(u32, String)> = None;
        let mut out_of_order = Vec::new();
        for (i, rank, label) in &seq {
            if let Some((mr, ml)) = &max_seen {
                if rank < mr {
                    out_of_order.push(occ(&self.p[*i], format!("{label} aparece depois de {ml}")));
                    continue;
                }
            }
            max_seen = Some((*rank, label.clone()));
        }
        self.result(
            cat,
            Severity::Erro,
            "Ordem dos elementos",
            "Os elementos identificados estão na ordem prevista (capa, folha de rosto, errata, folha de aprovação, dedicatória, agradecimentos, epígrafe, resumos, listas, sumário, texto, referências, glossário, apêndices, anexos, índice).".into(),
            "Há elementos fora da ordem prevista. O sumário deve ser o último elemento pré-textual.".into(),
            "NBR 14724:2011, 4 e NBR 6027:2012, 5.2",
            out_of_order,
        );

        // Lista de ilustrações recomendada quando há muitas figuras.
        let figures = (self.text_start..self.p.len()).filter(|&i| self.roles[i] == Role::Caption).count();
        if figures >= 5 && self.heading_known(Known::ListaIlustracoes).is_none() && self.heading_known(Known::ListaTabelas).is_none() {
            self.push(cat, Severity::Info, "Lista de ilustrações", format!("O trabalho tem {figures} ilustrações/tabelas identificadas e nenhuma lista. A lista é opcional, mas recomendada quando há muitas ilustrações."), "NBR 14724:2011, 4.2.1.9", vec![]);
        }
    }

    // -----------------------------------------------------------------------
    // Papel e margens
    // -----------------------------------------------------------------------

    fn check_page_setup(&mut self) {
        let cat = Category::Pagina;
        let tol = if self.doc.kind == SourceKind::Odt { 0.25 } else { 0.1 };
        let mut paper = Vec::new();
        let mut margins = Vec::new();
        let mut landscape = Vec::new();
        for pg in &self.doc.pages {
            let (w, h) = if pg.width_cm > pg.height_cm { (pg.height_cm, pg.width_cm) } else { (pg.width_cm, pg.height_cm) };
            if !approx(w, 21.0, 0.1) || !approx(h, 29.7, 0.1) {
                paper.push(occ_text(pg.name.clone(), format!("{} × {} cm (A4 = 21 × 29,7 cm)", fmt_num(pg.width_cm), fmt_num(pg.height_cm))));
            }
            if pg.landscape || pg.width_cm > pg.height_cm {
                landscape.push(occ_text(pg.name.clone(), "página em paisagem"));
                continue;
            }
            let mut bad = Vec::new();
            for (label, v, exp, t) in [
                ("superior", pg.margin_top_cm, 3.0, tol),
                ("esquerda", pg.margin_left_cm, 3.0, 0.1),
                ("inferior", pg.margin_bottom_cm, 2.0, tol),
                ("direita", pg.margin_right_cm, 2.0, 0.1),
            ] {
                if !approx(v, exp, t) {
                    bad.push(format!("{label} {} cm (esperado {} cm)", fmt_num(v), fmt_num(exp)));
                }
            }
            if !bad.is_empty() {
                margins.push(occ_text(pg.name.clone(), bad.join("; ")));
            }
        }
        if self.doc.pages.is_empty() {
            return;
        }
        self.result(cat, Severity::Erro, "Papel A4", "Todas as seções usam papel A4 (21 × 29,7 cm).".into(), "O papel deve ser A4 (21 cm × 29,7 cm).".into(), "NBR 14724:2011, 5.1", paper);
        let note = if self.doc.kind == SourceKind::Odt {
            " No .odt a margem superior é estimada somando a altura do cabeçalho."
        } else {
            ""
        };
        self.result(
            cat,
            Severity::Erro,
            "Margens",
            format!("Margens corretas: superior e esquerda 3 cm; inferior e direita 2 cm.{note}"),
            format!("As margens devem ser: superior e esquerda 3 cm; inferior e direita 2 cm (no verso, ao imprimir frente e verso, esquerda 2 cm e direita 3 cm).{note}"),
            "NBR 14724:2011, 5.1",
            margins,
        );
        if !landscape.is_empty() {
            self.push(cat, Severity::Info, "Orientação paisagem", "Há seções em paisagem. Isso é aceitável para ilustrações e tabelas grandes; o texto deve ficar em retrato.", "NBR 14724:2011, 5.1", landscape);
        }
    }

    // -----------------------------------------------------------------------
    // Texto
    // -----------------------------------------------------------------------

    fn body_paragraphs(&self) -> Vec<usize> {
        (self.text_start..self.post_start)
            .filter(|&i| self.roles[i] == Role::Body && self.p[i].text.chars().any(|c| c.is_alphanumeric()))
            .collect()
    }

    fn check_body_text(&mut self) {
        let cat = Category::Texto;
        let body = self.body_paragraphs();
        if body.is_empty() {
            return;
        }
        let total = body.len();

        // Tamanho 12 (texto, resumo e abstract).
        let mut size_check = body.clone();
        for k in [Known::Resumo, Known::Abstract] {
            if let Some(h) = self.heading_known(k).cloned() {
                size_check.extend(self.section_body(&h));
            }
        }
        let size_bad: Vec<Occurrence> = size_check
            .iter()
            .filter_map(|&i| {
                let p = &self.p[i];
                match p.size_pt {
                    Some(s) if !approx(s, 12.0, 0.25) => Some(occ(p, format!("fonte {} pt", fmt_num(s)))),
                    _ => None,
                }
            })
            .collect();
        self.result(
            cat,
            Severity::Erro,
            "Fonte tamanho 12 no texto",
            format!("{} parágrafos verificados em tamanho 12.", size_check.len()),
            "O texto deve estar em fonte tamanho 12 (exceto citações longas, notas, paginação, legendas e fontes de ilustrações, que usam tamanho menor e uniforme).".into(),
            "NBR 14724:2011, 5.1",
            size_bad,
        );

        // Família da fonte.
        let mut families: BTreeMap<String, usize> = BTreeMap::new();
        for &i in &body {
            if let Some(f) = &self.p[i].font {
                *families.entry(f.clone()).or_default() += 1;
            }
        }
        let accepted = |f: &str| {
            let l = f.to_lowercase();
            l.contains("times new roman") || l == "arial" || l.starts_with("arial ")
        };
        let not_accepted: Vec<Occurrence> = families
            .iter()
            .filter(|(f, _)| !accepted(f))
            .map(|(f, n)| occ_text(f.clone(), format!("{n} parágrafo(s)")))
            .collect();
        self.result(
            cat,
            Severity::Aviso,
            "Família da fonte",
            format!("Texto em {}.", families.keys().cloned().collect::<Vec<_>>().join(", ")),
            "A NBR 14724 não fixa a família da fonte, mas a grande maioria das instituições exige Arial ou Times New Roman. Confira o manual da sua instituição.".into(),
            "NBR 14724:2011, 5.1 (prática institucional)",
            not_accepted,
        );
        if families.len() > 1 {
            let o = families.iter().map(|(f, n)| occ_text(f.clone(), format!("{n} parágrafo(s)"))).collect();
            self.push(cat, Severity::Aviso, "Fonte uniforme", "O texto usa mais de uma família de fonte. Use uma só família em todo o trabalho.", "NBR 14724:2011, 5.1", o);
        }

        // Espaçamento 1,5.
        let spacing_bad: Vec<Occurrence> = body
            .iter()
            .filter(|&&i| !self.p[i].line_spacing.is_one_and_half())
            .map(|&i| occ(&self.p[i], format!("espaçamento {}", self.p[i].line_spacing.describe())))
            .collect();
        self.result(
            cat,
            Severity::Erro,
            "Espaçamento entre linhas de 1,5",
            format!("{total} parágrafos do texto com espaçamento 1,5."),
            "O texto deve ter espaçamento 1,5 entre as linhas.".into(),
            "NBR 14724:2011, 5.2",
            spacing_bad,
        );

        // Alinhamento justificado (parágrafos com mais de uma linha).
        let align_bad: Vec<Occurrence> = body
            .iter()
            .filter(|&&i| self.p[i].text.chars().count() > 100 && self.p[i].align != Align::Justify)
            .map(|&i| occ(&self.p[i], format!("alinhamento {}", self.p[i].align.label())))
            .collect();
        self.result(
            cat,
            Severity::Aviso,
            "Texto justificado",
            "Os parágrafos do texto estão justificados.".into(),
            "Recomenda-se texto justificado (exigência da maioria das instituições).".into(),
            "NBR 14724:2011, 5.1 (prática institucional)",
            align_bad,
        );

        // Recuo de primeira linha.
        let indent_bad: Vec<Occurrence> = body
            .iter()
            .filter(|&&i| self.p[i].text.chars().count() > 100 && !approx(self.p[i].indent_first_cm, 1.25, 0.06))
            .map(|&i| {
                let p = &self.p[i];
                occ(p, if p.indent_first_cm.abs() < 0.01 { "sem recuo de primeira linha".to_string() } else { format!("recuo de {} cm", fmt_num(p.indent_first_cm)) })
            })
            .collect();
        self.result(
            cat,
            Severity::Aviso,
            "Recuo de parágrafo (1,25 cm)",
            "Os parágrafos têm recuo de primeira linha de 1,25 cm.".into(),
            "Recomenda-se recuo de 1,25 cm na primeira linha dos parágrafos (padrão adotado pela maioria das instituições).".into(),
            "NBR 14724:2011, 5.2 (prática institucional)",
            indent_bad,
        );
    }

    fn check_long_quotes(&mut self) {
        let cat = Category::Citacoes;
        let quotes: Vec<usize> = (self.text_start..self.post_start).filter(|&i| self.roles[i] == Role::LongQuote).collect();
        if quotes.is_empty() {
            return;
        }
        let mut o = Vec::new();
        for &i in &quotes {
            let p = &self.p[i];
            let mut issues = Vec::new();
            if !approx(p.indent_left_cm, 4.0, 0.1) {
                issues.push(format!("recuo de {} cm (deve ser 4 cm)", fmt_num(p.indent_left_cm)));
            }
            if let Some(s) = p.size_pt {
                if s >= 12.0 {
                    issues.push(format!("fonte {} pt (deve ser menor que a do texto)", fmt_num(s)));
                }
            }
            if !p.line_spacing.is_single() {
                issues.push(format!("espaçamento {} (deve ser simples)", p.line_spacing.describe()));
            }
            let t = p.trimmed();
            if t.starts_with(['"', '“']) {
                issues.push("citação recuada não leva aspas".into());
            }
            if !issues.is_empty() {
                o.push(occ(p, issues.join("; ")));
            }
        }
        self.result(
            cat,
            Severity::Erro,
            "Citações com mais de três linhas",
            format!("{} citação(ões) longa(s) com recuo de 4 cm, fonte menor, espaço simples e sem aspas.", quotes.len()),
            "Citações diretas com mais de três linhas devem ter recuo de 4 cm da margem esquerda, letra menor que a do texto, espaçamento simples e sem aspas.".into(),
            "NBR 10520:2023, 7.1.2 e NBR 14724:2011, 5.2",
            o,
        );
    }

    fn check_small_sizes(&mut self) {
        let mut sizes: BTreeMap<i32, Vec<String>> = BTreeMap::new();
        let mut add = |s: Option<f32>, what: &str| {
            if let Some(s) = s.filter(|s| *s < 12.0) {
                let k = (s * 2.0).round() as i32;
                let v = sizes.entry(k).or_default();
                if !v.iter().any(|x| x == what) {
                    v.push(what.to_string());
                }
            }
        };
        for i in 0..self.p.len() {
            match self.roles[i] {
                Role::LongQuote => add(self.p[i].size_pt, "citações longas"),
                Role::Source => add(self.p[i].size_pt, "fontes/notas de ilustrações"),
                _ => {}
            }
        }
        for f in &self.doc.footnotes {
            add(f.size_pt, "notas de rodapé");
        }
        for pn in &self.doc.page_numbers {
            add(pn.size_pt, "paginação");
        }
        if sizes.len() > 1 {
            let o = sizes
                .iter()
                .map(|(k, v)| occ_text(format!("{} pt", fmt_num(*k as f32 / 2.0)), v.join(", ")))
                .collect();
            self.push(Category::Texto, Severity::Aviso, "Tamanho menor e uniforme", "Citações longas, notas de rodapé, paginação, legendas e fontes das ilustrações devem usar um mesmo tamanho menor (ex.: 10).", "NBR 14724:2011, 5.1", o);
        } else if !sizes.is_empty() {
            self.push(Category::Texto, Severity::Ok, "Tamanho menor e uniforme", "Os elementos em tamanho menor usam um único tamanho.", "NBR 14724:2011, 5.1", vec![]);
        }
    }

    // -----------------------------------------------------------------------
    // Títulos e seções
    // -----------------------------------------------------------------------

    fn check_headings(&mut self) {
        let cat = Category::Titulos;
        let heads = self.headings.clone();

        // Indicativo numérico.
        let num_bad: Vec<Occurrence> = heads
            .iter()
            .filter_map(|h| h.number_issue.as_ref().map(|iss| occ(&self.p[h.idx], iss.clone())))
            .collect();
        self.result(
            cat,
            Severity::Erro,
            "Grafia do indicativo numérico",
            "Indicativos em algarismos arábicos, separados do título só por um espaço.".into(),
            "O indicativo numérico, em algarismo arábico, precede o título separado por um espaço. Não se usam ponto, hífen, travessão ou outro sinal após o indicativo (ex.: \"2.1 Título\", e não \"2.1. Título\" ou \"2.1 - Título\").".into(),
            "NBR 6024:2012, 4.1",
            num_bad,
        );

        // Seções do texto devem ser numeradas.
        let unnumbered: Vec<Occurrence> = heads
            .iter()
            .filter(|h| h.idx >= self.text_start && h.idx < self.post_start && h.known.is_none() && h.number.is_none())
            .map(|h| occ(&self.p[h.idx], "título do texto sem indicativo numérico"))
            .collect();
        self.result(
            cat,
            Severity::Erro,
            "Seções do texto numeradas",
            "Todas as seções do texto (introdução, desenvolvimento e conclusão) têm indicativo numérico.".into(),
            "As seções da parte textual devem ter indicativo numérico (1 INTRODUÇÃO, 2 ..., 2.1 ...).".into(),
            "NBR 6024:2012, 4.1 e NBR 14724:2011, 5.2.2",
            unnumbered,
        );

        // Títulos sem indicativo numérico: centralizados e sem número.
        let known_heads: Vec<&Heading> = heads
            .iter()
            .filter(|h| h.known.is_some() && !matches!(h.known, Some(Known::Dedicatoria) | Some(Known::Epigrafe) | Some(Known::Aprovacao)))
            .collect();
        let numbered_known: Vec<Occurrence> = known_heads
            .iter()
            .filter(|h| h.number.is_some())
            .map(|h| occ(&self.p[h.idx], format!("\"{}\" não deve ser numerado", h.known.unwrap().label())))
            .collect();
        self.result(
            cat,
            Severity::Erro,
            "Títulos sem indicativo numérico",
            "Errata, agradecimentos, listas, resumos, sumário, referências, glossário, apêndices, anexos e índice estão sem numeração.".into(),
            "Errata, agradecimentos, listas, resumos, sumário, referências, glossário, apêndices, anexos e índice não recebem indicativo numérico.".into(),
            "NBR 14724:2011, 5.2.3",
            numbered_known,
        );
        if self.fmt {
            let not_centered: Vec<Occurrence> = known_heads
                .iter()
                .filter(|h| self.p[h.idx].align != Align::Center)
                .map(|h| occ(&self.p[h.idx], format!("alinhamento {}", self.p[h.idx].align.label())))
                .collect();
            self.result(
                cat,
                Severity::Erro,
                "Títulos sem indicativo centralizados",
                "Os títulos sem indicativo numérico estão centralizados.".into(),
                "Os títulos sem indicativo numérico (resumo, sumário, referências etc.) devem ser centralizados.".into(),
                "NBR 14724:2011, 5.2.3",
                not_centered,
            );
            let not_left: Vec<Occurrence> = heads
                .iter()
                .filter(|h| h.number.is_some() && h.known.is_none() && matches!(self.p[h.idx].align, Align::Center | Align::Right))
                .map(|h| occ(&self.p[h.idx], format!("alinhamento {}", self.p[h.idx].align.label())))
                .collect();
            self.result(
                cat,
                Severity::Erro,
                "Títulos numerados à esquerda",
                "Os títulos com indicativo numérico estão alinhados à margem esquerda.".into(),
                "O título das seções com indicativo numérico deve ficar alinhado à margem esquerda.".into(),
                "NBR 6024:2012, 4.1",
                not_left,
            );

            // Seções primárias em página nova.
            let mut not_new_page = Vec::new();
            for h in heads.iter().filter(|h| h.level == 1 && (h.number.is_some() || h.known.is_some()) && h.idx > 0) {
                let mut on_new = self.p[h.idx].starts_new_page;
                let mut j = h.idx;
                while !on_new && j > 0 {
                    j -= 1;
                    if !self.p[j].is_empty() {
                        break;
                    }
                    on_new = self.p[j].starts_new_page;
                }
                if !on_new {
                    not_new_page.push(occ(&self.p[h.idx], "não há quebra de página antes do título"));
                }
            }
            self.result(
                cat,
                Severity::Aviso,
                "Seções primárias em nova página",
                "As seções primárias começam em nova página.".into(),
                "Os títulos das seções primárias devem começar em página nova (página ímpar/anverso quando impresso frente e verso), no topo da mancha gráfica.".into(),
                "NBR 14724:2011, 5.2.2",
                not_new_page,
            );

            // Espaço entre título e texto.
            let mut no_space = Vec::new();
            for h in &heads {
                let Some(next) = self.next_nonempty(h.idx) else { continue };
                let blank_between = (h.idx + 1..next).any(|j| self.p[j].text.trim().is_empty());
                let gap = self.p[h.idx].space_after_pt + self.p[next].space_before_pt;
                if !blank_between && gap < 6.0 && self.roles[next] != Role::Toc {
                    no_space.push(occ(&self.p[h.idx], format!("espaço de {} pt após o título", fmt_num(gap))));
                }
            }
            self.result(
                cat,
                Severity::Aviso,
                "Espaço entre título e texto",
                "Os títulos estão separados do texto seguinte.".into(),
                "Os títulos devem ser separados do texto que os sucede por um espaço de 1,5 (linha em branco ou espaçamento depois do parágrafo).".into(),
                "NBR 14724:2011, 5.2.2",
                no_space,
            );

            // Padronização tipográfica por nível.
            let mut by_level: BTreeMap<u8, Vec<&Heading>> = BTreeMap::new();
            for h in heads.iter().filter(|h| h.number.is_some() && h.known.is_none()) {
                by_level.entry(h.level).or_default().push(h);
            }
            let mut inconsistent = Vec::new();
            for (lvl, hs) in &by_level {
                let sig = |h: &Heading| {
                    let p = &self.p[h.idx];
                    let upper = p.caps || h.title.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase());
                    (p.bold, upper, p.size_pt.map(|s| (s * 2.0).round() as i32))
                };
                let mut counts: HashMap<(bool, bool, Option<i32>), usize> = HashMap::new();
                for h in hs {
                    *counts.entry(sig(h)).or_default() += 1;
                }
                if counts.len() > 1 {
                    let common = *counts.iter().max_by_key(|(_, n)| **n).unwrap().0;
                    for h in hs.iter().filter(|h| sig(h) != common) {
                        let (b, u, s) = sig(h);
                        inconsistent.push(occ(
                            &self.p[h.idx],
                            format!(
                                "nível {lvl}: {}, {}, {} — difere dos demais títulos do mesmo nível",
                                if b { "negrito" } else { "sem negrito" },
                                if u { "maiúsculas" } else { "minúsculas" },
                                s.map(|s| format!("{} pt", fmt_num(s as f32 / 2.0))).unwrap_or_else(|| "tamanho ?".into())
                            ),
                        ));
                    }
                }
            }
            self.result(
                cat,
                Severity::Aviso,
                "Destaque tipográfico padronizado",
                "Títulos do mesmo nível usam o mesmo destaque (negrito, maiúsculas, tamanho).".into(),
                "Títulos de mesmo nível devem ter o mesmo destaque tipográfico, e a hierarquia deve ficar clara (negrito, itálico, caixa alta etc.).".into(),
                "NBR 6024:2012, 4.1",
                inconsistent,
            );
        }

        // Numeração progressiva sequencial e até a seção quinária.
        let mut seq_bad = Vec::new();
        let mut deep = Vec::new();
        let mut last: Vec<u32> = Vec::new();
        for h in heads.iter().filter(|h| h.known.is_none() && h.number_issue.as_deref().map(|i| !i.contains("arábicos")).unwrap_or(true)) {
            let Some(num) = &h.number else { continue };
            let parts: Vec<u32> = num.split('.').filter_map(|x| x.parse().ok()).collect();
            if parts.is_empty() {
                continue;
            }
            if parts.len() > 5 {
                deep.push(occ(&self.p[h.idx], format!("seção de nível {}", parts.len())));
            }
            let expected_ok = if parts.len() <= last.len() + 1 {
                let prefix_same = parts[..parts.len() - 1] == last[..(parts.len() - 1).min(last.len())];
                let lastn = *parts.last().unwrap();
                let prev = if parts.len() <= last.len() { last[parts.len() - 1] } else { 0 };
                prefix_same && lastn == prev + 1
            } else {
                false
            };
            if !expected_ok {
                let exp = if last.is_empty() { "1".to_string() } else { last.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(".") };
                seq_bad.push(occ(&self.p[h.idx], format!("\"{num}\" após \"{exp}\"")));
            }
            last = parts;
        }
        self.result(
            cat,
            Severity::Erro,
            "Numeração progressiva sequencial",
            "A numeração das seções é sequencial, sem saltos.".into(),
            "A numeração das seções deve ser progressiva e sem saltos (1, 2, 2.1, 2.2, 3...).".into(),
            "NBR 6024:2012, 4.1",
            seq_bad,
        );
        if !deep.is_empty() {
            self.push(cat, Severity::Erro, "Limite de subdivisão", "A numeração progressiva deve ir no máximo até a seção quinária (ex.: 1.1.1.1.1).", "NBR 6024:2012, 4.1", deep);
        }

        // Seções sem texto.
        let mut empty_sections = Vec::new();
        for (k, h) in heads.iter().enumerate() {
            if h.idx < self.text_start || h.known.is_some() {
                continue;
            }
            let next_head = heads.get(k + 1).map(|n| n.idx).unwrap_or(self.p.len());
            let has_content = (h.idx + 1..next_head).any(|j| !self.p[j].is_empty());
            if !has_content && heads.get(k + 1).map(|n| n.level > h.level).unwrap_or(false) {
                empty_sections.push(occ(&self.p[h.idx], "seguido diretamente de uma subseção"));
            }
        }
        self.result(
            cat,
            Severity::Aviso,
            "Texto em todas as seções",
            "Todas as seções têm texto antes das subseções.".into(),
            "Toda seção deve conter um texto relacionado a ela; evite título seguido imediatamente de subseção.".into(),
            "NBR 6024:2012, 4.1",
            empty_sections,
        );
    }

    // -----------------------------------------------------------------------
    // Resumo e Abstract
    // -----------------------------------------------------------------------

    fn check_abstracts(&mut self) {
        for (known, label, kw_labels) in [
            (Known::Resumo, "Resumo", &["PALAVRAS-CHAVE", "PALAVRAS CHAVE", "PALAVRA-CHAVE"][..]),
            (Known::Abstract, "Abstract", &["KEYWORDS", "KEY WORDS", "KEY-WORDS", "PALABRAS CLAVE", "PALABRAS-CLAVE", "MOTS-CLES", "MOTS CLES", "PAROLE CHIAVE", "SCHLUSSELWORTER", "SCHLUESSELWOERTER"][..]),
        ] {
            let Some(h) = self.heading_known(known).cloned() else { continue };
            let body = self.section_body(&h);
            let kw_pos = body.iter().position(|&i| {
                let f = fold(&self.p[i].text);
                kw_labels.iter().any(|l| f.starts_with(l))
            });
            let text_paras: Vec<usize> = body[..kw_pos.unwrap_or(body.len())]
                .iter()
                .copied()
                .filter(|&i| self.roles[i] != Role::Toc)
                .collect();
            let words: usize = text_paras.iter().map(|&i| word_count(&self.p[i].text)).sum();
            let cat = Category::Resumo;
            let hp = &self.p[h.idx];

            if (150..=500).contains(&words) {
                self.push(cat, Severity::Ok, format!("{label}: extensão"), format!("{words} palavras (entre 150 e 500)."), "NBR 6028:2021, 4.2.1", vec![]);
            } else {
                self.push(cat, Severity::Erro, format!("{label}: extensão"), format!("O resumo de trabalhos acadêmicos deve ter de 150 a 500 palavras; foram contadas {words}."), "NBR 6028:2021, 4.2.1", vec![occ(hp, format!("{words} palavras"))]);
            }
            if text_paras.len() > 1 {
                self.push(cat, Severity::Erro, format!("{label}: parágrafo único"), format!("O resumo deve ser redigido em parágrafo único; foram encontrados {} parágrafos.", text_paras.len()), "NBR 6028:2021, 4.2", text_paras.iter().map(|&i| occ(&self.p[i], "")).collect());
            } else if text_paras.len() == 1 {
                self.push(cat, Severity::Ok, format!("{label}: parágrafo único"), "Resumo em parágrafo único.", "NBR 6028:2021, 4.2", vec![]);
            }

            let Some(kp) = kw_pos else {
                self.push(cat, Severity::Erro, format!("{label}: palavras-chave"), "Não foram encontradas as palavras-chave logo abaixo do resumo, antecedidas da expressão \"Palavras-chave:\" (ou \"Keywords:\" no resumo em língua estrangeira).", "NBR 6028:2021, 4.4", vec![occ(hp, "")]);
                continue;
            };
            let kpi = body[kp];
            let kpara = &self.p[kpi];
            let raw = kpara.text.trim();
            let mut rest = raw.split_once(':').map(|(_, r)| r.trim().to_string()).unwrap_or_default();
            if rest.is_empty() {
                if let Some(&n) = body.get(kp + 1) {
                    rest = self.p[n].text.trim().to_string();
                }
            }
            let mut issues = Vec::new();
            if !raw.contains(':') {
                issues.push("a expressão deve ser seguida de dois-pontos".to_string());
            }
            let items: Vec<String> = if rest.contains(';') {
                rest.split(';').map(|s| s.trim().trim_end_matches('.').trim().to_string()).filter(|s| !s.is_empty()).collect()
            } else {
                if rest.contains(',') || rest.trim_end_matches('.').contains(". ") {
                    issues.push("separe as palavras-chave com ponto e vírgula (\";\"), não com vírgula ou ponto (forma da edição de 2003)".into());
                }
                rest.split([',', '.']).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
            };
            if !rest.trim_end().ends_with('.') {
                issues.push("as palavras-chave devem terminar com ponto final".into());
            }
            let sev = if issues.is_empty() { Severity::Ok } else { Severity::Erro };
            self.push(
                cat,
                sev,
                format!("{label}: palavras-chave"),
                if issues.is_empty() {
                    format!("{} palavra(s)-chave separadas por ponto e vírgula e finalizadas por ponto.", items.len())
                } else {
                    "As palavras-chave devem vir após a expressão \"Palavras-chave:\", separadas entre si por ponto e vírgula e finalizadas por ponto.".into()
                },
                "NBR 6028:2021, 4.4",
                issues.into_iter().map(|i| occ(kpara, i)).collect(),
            );
            if !(3..=5).contains(&items.len()) && !items.is_empty() {
                self.push(cat, Severity::Aviso, format!("{label}: quantidade de palavras-chave"), format!("Foram encontradas {} palavras-chave; a maioria das instituições pede de 3 a 5.", items.len()), "NBR 6028:2021, 4.4 (prática institucional)", vec![occ(kpara, "")]);
            }
            if known == Known::Resumo {
                let capitalized: Vec<&String> = items
                    .iter()
                    .filter(|w| {
                        let mut cs = w.chars();
                        let first = cs.next();
                        let second = cs.next();
                        first.map(|c| c.is_uppercase()).unwrap_or(false) && second.map(|c| c.is_lowercase()).unwrap_or(false)
                    })
                    .collect();
                if !capitalized.is_empty() && capitalized.len() == items.len() {
                    self.push(cat, Severity::Aviso, "Palavras-chave em minúsculas", format!("As palavras-chave devem começar com letra minúscula, exceto nomes próprios e científicos. Verifique: {}.", capitalized.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("; ")), "NBR 6028:2021, 4.4", vec![occ(kpara, "")]);
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Sumário
    // -----------------------------------------------------------------------

    fn check_toc(&mut self) {
        let cat = Category::Sumario;
        let Some(sum) = self.heading_known(Known::Sumario).cloned() else { return };
        let entries: Vec<usize> = self
            .toc_entries
            .iter()
            .copied()
            .filter(|&i| i > sum.idx && i < self.text_start.max(sum.idx + 1) + 2000)
            .filter(|&i| {
                // Somente entradas que vêm depois do título "Sumário" e antes do texto.
                i < self.text_start || self.p[i].is_toc
            })
            .collect();
        if entries.is_empty() {
            self.push(cat, Severity::Aviso, "Entradas do sumário", "Não foi possível identificar as entradas do sumário (linhas com o título da seção e a página).", "NBR 6027:2012", vec![]);
            return;
        }
        let entry_titles: Vec<String> = entries
            .iter()
            .map(|&i| {
                let t = RE_TOC_TAIL.replace(self.p[i].trimmed(), "").to_string();
                strip_number(&fold(&t))
            })
            .collect();

        let pre_in_toc: Vec<Occurrence> = entries
            .iter()
            .zip(&entry_titles)
            .filter(|(_, t)| known_title(t).map(|k| k.is_pre()).unwrap_or(false))
            .map(|(&i, _)| occ(&self.p[i], "elemento pré-textual no sumário"))
            .collect();
        self.result(
            cat,
            Severity::Erro,
            "Elementos pré-textuais fora do sumário",
            "O sumário não lista elementos pré-textuais.".into(),
            "Os elementos pré-textuais (resumo, abstract, listas, agradecimentos etc.) não devem constar no sumário.".into(),
            "NBR 6027:2012, 5.2.2",
            pre_in_toc,
        );

        let missing: Vec<Occurrence> = self
            .headings
            .iter()
            .filter(|h| h.idx >= self.text_start)
            .filter(|h| {
                let t = strip_number(&fold(&h.title));
                !t.is_empty() && !entry_titles.iter().any(|e| e == &t || e.starts_with(&t) || t.starts_with(e.as_str()) && e.len() > 10)
            })
            .map(|h| occ(&self.p[h.idx], "título não encontrado no sumário (sumário desatualizado?)"))
            .collect();
        self.result(
            cat,
            Severity::Aviso,
            "Seções presentes no sumário",
            "Todas as seções, referências, apêndices e anexos aparecem no sumário.".into(),
            "O sumário deve relacionar todas as seções na mesma ordem e grafia em que aparecem no texto. Se ele foi gerado automaticamente, atualize-o.".into(),
            "NBR 6027:2012, 5.2",
            missing,
        );
    }

    // -----------------------------------------------------------------------
    // Citações
    // -----------------------------------------------------------------------

    fn check_citations(&mut self) {
        let cat = Category::Citacoes;
        let paras: Vec<usize> = (self.text_start..self.post_start)
            .filter(|&i| matches!(self.roles[i], Role::Body | Role::LongQuote | Role::ListItem | Role::Source | Role::Caption | Role::Table))
            .collect();

        let mut upper_paren = Vec::new();
        let mut mixed_paren = 0usize;
        let mut upper_narrative = Vec::new();
        let mut no_page = Vec::new();
        let mut et_al = Vec::new();
        let mut cited: Vec<(String, String, usize)> = Vec::new(); // (sobrenome folded, ano, parágrafo)
        let mut long_inline = Vec::new();

        // Palavras que aparecem em minúsculas no texto são substantivos comuns, não sobrenomes.
        let lowercase_words: HashSet<String> = (self.text_start..self.post_start)
            .flat_map(|i| self.p[i].text.split(|c: char| !c.is_alphabetic() && c != '-').map(str::to_string).collect::<Vec<_>>())
            .filter(|w| w.chars().next().map(|c| c.is_lowercase()).unwrap_or(false) && w.chars().count() > 2)
            .map(|w| fold(&w))
            .collect();

        for &i in &paras {
            let text = &self.p[i].text;

            for c in RE_PAREN.captures_iter(text) {
                let inner = c.get(1).unwrap().as_str();
                let mut authors: Vec<String> = Vec::new();
                for seg in inner.split(';') {
                    let seg = seg.trim();
                    if let Some(y) = RE_YEAR_TAIL.captures(seg) {
                        let last = y.get(1).unwrap().as_str().trim();
                        let year = y.get(2).unwrap().as_str().to_string();
                        authors.push(last.to_string());
                        let valid = authors.iter().all(|a| valid_author(a));
                        if valid {
                            let first = first_surname(&authors[0]);
                            cited.push((fold(&first), year.chars().filter(|c| c.is_ascii_digit()).collect(), i));
                            for a in &authors {
                                let surname = first_surname(a);
                                if is_all_upper(&surname) && surname.chars().count() > 4 {
                                    upper_paren.push((i, a.clone()));
                                } else if !is_all_upper(&surname) {
                                    mixed_paren += 1;
                                }
                            }
                        }
                        authors.clear();
                    } else {
                        authors.push(seg.to_string());
                    }
                }
            }
            for c in RE_NARRATIVE.captures_iter(text) {
                let a = c.get(1).unwrap().as_str();
                let year = c.get(2).unwrap().as_str();
                let surname = first_surname(a);
                if stopword(&surname) || lowercase_words.contains(&fold(&surname)) {
                    continue;
                }
                if is_all_upper(&surname) && surname.chars().count() > 4 {
                    upper_narrative.push(occ(&self.p[i], format!("\"{a} ({year})\"")));
                }
                cited.push((fold(&surname), year.chars().filter(|c| c.is_ascii_digit()).collect(), i));
            }
            if RE_ET_AL_BAD.is_match(text) {
                et_al.push(occ(&self.p[i], "use \"et al.\" (com ponto)"));
            }

            // Citações diretas entre aspas.
            for q in RE_QUOTE.captures_iter(text) {
                let m = q.get(0).unwrap();
                let inner = q.get(1).unwrap().as_str();
                if word_count(inner) < 4 {
                    continue;
                }
                if inner.chars().count() > 260 && self.roles[i] != Role::LongQuote {
                    long_inline.push(occ(&self.p[i], format!("citação entre aspas com {} caracteres (~{} linhas)", inner.chars().count(), inner.chars().count() / 85 + 1)));
                }
                let after: String = text[m.end()..].chars().take(110).collect();
                let before_start = text[..m.start()].char_indices().rev().nth(150).map(|(k, _)| k).unwrap_or(0);
                let before = &text[before_start..m.start()];
                let cit_after = RE_PAREN.captures(&after).filter(|c| RE_YEAR_TAIL.is_match(c.get(1).unwrap().as_str().split(';').next_back().unwrap_or("").trim()));
                let cit_before = RE_NARRATIVE.captures_iter(before).last();
                let has_page = match (&cit_after, &cit_before) {
                    (Some(c), _) => RE_PAGE.is_match(c.get(0).unwrap().as_str()),
                    (None, Some(c)) => RE_PAGE.is_match(c.get(0).unwrap().as_str()) || RE_PAGE.is_match(&after.chars().take(40).collect::<String>()),
                    (None, None) => true, // aspas sem citação por perto: não dá para afirmar que é citação
                };
                if !has_page {
                    no_page.push(occ(&self.p[i], format!("\"{}\"", excerpt(inner, 60))));
                }
            }
        }

        // Padrão de grafia da autoria.
        if !upper_paren.is_empty() || mixed_paren > 0 {
            if !upper_paren.is_empty() && mixed_paren > 0 {
                let o = upper_paren.iter().take(30).map(|(i, a)| occ(&self.p[*i], format!("\"{a}\" em maiúsculas"))).collect();
                self.push(cat, Severity::Aviso, "Padronização das chamadas autor-data", format!("O trabalho mistura chamadas em maiúsculas ({}) e em maiúsculas/minúsculas ({mixed_paren}). Use um único padrão.", upper_paren.len()), "NBR 10520:2023, 6", o);
            } else if !upper_paren.is_empty() {
                self.push(cat, Severity::Aviso, "Autoria em maiúsculas nas chamadas", format!("{} chamada(s) entre parênteses com sobrenome em maiúsculas, ex.: (SILVA, 2020). A NBR 10520:2023 passou a usar maiúsculas e minúsculas: (Silva, 2020). Confirme qual edição sua instituição adota.", upper_paren.len()), "NBR 10520:2023, 6.1", vec![]);
            } else {
                self.push(cat, Severity::Ok, "Padronização das chamadas autor-data", format!("{mixed_paren} chamada(s) entre parênteses no padrão da NBR 10520:2023: (Sobrenome, ano)."), "NBR 10520:2023, 6.1", vec![]);
            }
        }
        if !upper_narrative.is_empty() {
            self.push(cat, Severity::Aviso, "Autoria fora dos parênteses", "Quando o sobrenome faz parte da frase, ele é grafado com maiúsculas e minúsculas: \"Silva (2020) afirma...\".", "NBR 10520:2023, 6.1", upper_narrative);
        }
        if !et_al.is_empty() {
            self.push(cat, Severity::Aviso, "Grafia de \"et al.\"", "A expressão \"et al.\" leva ponto após \"al\".", "NBR 10520:2023, 6.1.3", et_al);
        }
        self.result(
            cat,
            Severity::Aviso,
            "Página nas citações diretas",
            "As citações diretas identificadas informam a página.".into(),
            "Em citações diretas (transcrições entre aspas), indique a página após o ano: (Silva, 2020, p. 15). Use \"não paginado\" quando não houver paginação.".into(),
            "NBR 10520:2023, 6.1",
            no_page,
        );
        if !long_inline.is_empty() {
            self.push(cat, Severity::Aviso, "Citação longa no corpo do parágrafo", "Citações com mais de três linhas devem ser destacadas com recuo de 4 cm, letra menor e sem aspas, e não ficar no meio do parágrafo.", "NBR 10520:2023, 7.1.2", long_inline);
        }

        // Citações x referências.
        let refs = self.reference_entries();
        if refs.is_empty() || cited.is_empty() {
            return;
        }
        let ref_texts: Vec<String> = refs.iter().map(|&i| fold(&self.p[i].text)).collect();
        let mut seen = HashSet::new();
        let mut missing = Vec::new();
        for (surname, year, i) in &cited {
            if !seen.insert((surname.clone(), year.clone())) {
                continue;
            }
            let found = ref_texts.iter().any(|r| contains_word(r, surname) && (year.is_empty() || r.contains(year.as_str())));
            if !found {
                let years: Vec<String> = ref_texts
                    .iter()
                    .filter(|r| starts_with_author(r, surname))
                    .flat_map(|r| {
                        // Ignora a data de acesso de documentos on-line.
                        let pub_part = r.split("ACESSO EM").next().unwrap_or(r);
                        RE_YEAR.find_iter(pub_part).map(|m| m.as_str().to_string()).collect::<Vec<_>>()
                    })
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .collect();
                let detail = if years.is_empty() {
                    format!("{} ({year}): autor não encontrado nas referências", title_case(surname))
                } else {
                    format!("{} ({year}): nas referências esse autor aparece com ano {}", title_case(surname), years.join(", "))
                };
                missing.push(occ(&self.p[*i], detail));
            }
        }
        self.result(
            cat,
            Severity::Aviso,
            "Citações com referência",
            format!("Todas as {} obras citadas foram encontradas na lista de referências.", seen.len()),
            "Todas as obras citadas no texto devem constar na lista de referências (verifique sobrenome e ano).".into(),
            "NBR 10520:2023, 5 e NBR 6023:2018",
            missing,
        );

        // Referências não citadas.
        let cited_names: HashSet<&String> = cited.iter().map(|(s, _, _)| s).collect();
        let body_text: String = (self.text_start..self.post_start).map(|i| fold(&self.p[i].text)).collect::<Vec<_>>().join(" ");
        let mut uncited = Vec::new();
        for &i in &refs {
            let t = self.p[i].trimmed();
            if t.starts_with('_') {
                continue;
            }
            let key = fold(t.split([',', '.', ';']).next().unwrap_or(""));
            let key = key.split_whitespace().next().unwrap_or("").to_string();
            if key.chars().count() < 3 {
                continue;
            }
            if !cited_names.contains(&key) && !contains_word(&body_text, &key) {
                uncited.push(occ(&self.p[i], "obra não citada no texto"));
            }
        }
        self.result(
            Category::Referencias,
            Severity::Aviso,
            "Referências citadas no texto",
            "Todas as referências parecem ter sido citadas no texto.".into(),
            "A lista de referências deve conter apenas as obras citadas no trabalho. Obras consultadas e não citadas podem ir em lista própria (ex.: \"Obras consultadas\").".into(),
            "NBR 6023:2018 e NBR 14724:2011, 4.3.1",
            uncited,
        );
    }

    // -----------------------------------------------------------------------
    // Referências
    // -----------------------------------------------------------------------

    fn reference_entries(&self) -> Vec<usize> {
        let Some(h) = self.headings.iter().find(|h| h.known == Some(Known::Referencias)) else { return vec![] };
        self.section_body(h).into_iter().filter(|&i| !self.p[i].is_toc && self.p[i].text.chars().any(|c| c.is_alphabetic())).collect()
    }

    fn check_references(&mut self) {
        let cat = Category::Referencias;
        let Some(h) = self.heading_known(Known::Referencias).cloned() else { return };
        let ftitle = fold(&h.title);
        if ftitle != "REFERENCIAS" {
            self.push(cat, Severity::Aviso, "Título \"REFERÊNCIAS\"", "O título da lista deve ser \"REFERÊNCIAS\" (e não \"Referências bibliográficas\" ou \"Bibliografia\").", "NBR 14724:2011, 4.3.1", vec![occ(&self.p[h.idx], "")]);
        }
        let refs = self.reference_entries();
        if refs.is_empty() {
            self.push(cat, Severity::Erro, "Lista de referências", "A seção de referências está vazia.", "NBR 6023:2018", vec![]);
            return;
        }

        if self.fmt {
            let align_bad = refs.iter().filter(|&&i| self.p[i].align != Align::Left).map(|&i| occ(&self.p[i], format!("alinhamento {}", self.p[i].align.label()))).collect();
            self.result(cat, Severity::Erro, "Alinhamento à esquerda", format!("{} referências alinhadas somente à margem esquerda.", refs.len()), "As referências devem ser alinhadas somente à margem esquerda (não justificadas).".into(), "NBR 6023:2018, 6.3", align_bad);

            let spacing_bad = refs.iter().filter(|&&i| !self.p[i].line_spacing.is_single()).map(|&i| occ(&self.p[i], format!("espaçamento {}", self.p[i].line_spacing.describe()))).collect();
            self.result(cat, Severity::Erro, "Espaçamento simples", "As referências estão em espaçamento simples.".into(), "As referências devem ser digitadas em espaço simples.".into(), "NBR 6023:2018, 6.3 e NBR 14724:2011, 5.2", spacing_bad);

            let indent_bad = refs.iter().filter(|&&i| self.p[i].indent_left_cm.abs() > 0.05 || self.p[i].indent_first_cm.abs() > 0.05).map(|&i| occ(&self.p[i], "referência com recuo")).collect();
            self.result(cat, Severity::Aviso, "Sem recuo", "As referências não têm recuo.".into(), "As referências ficam alinhadas à margem esquerda, sem recuo de primeira linha ou deslocamento.".into(), "NBR 6023:2018, 6.3", indent_bad);
        }

        // Separadas por uma linha em branco.
        let mut sep_bad = Vec::new();
        for w in refs.windows(2) {
            let (a, b) = (w[0], w[1]);
            let blank = (a + 1..b).any(|j| self.p[j].text.trim().is_empty());
            let gap = self.p[a].space_after_pt + self.p[b].space_before_pt;
            if !blank && (!self.fmt || gap < 10.0) {
                sep_bad.push(occ(&self.p[b], "sem linha em branco antes desta referência"));
            }
        }
        self.result(cat, Severity::Aviso, "Separação entre referências", "As referências estão separadas entre si.".into(), "As referências devem ser separadas entre si por uma linha em branco de espaço simples.".into(), "NBR 6023:2018, 6.3", sep_bad);

        // Ordem alfabética.
        let mut order_bad = Vec::new();
        let mut prev: Option<(String, usize)> = None;
        for &i in &refs {
            let t = self.p[i].trimmed();
            if t.starts_with('_') || RE_REF_NUMBERED.is_match(t) {
                continue;
            }
            // Compara só a entrada (sobrenome do primeiro autor ou início do título):
            // obras do mesmo autor seguem critérios próprios (autoria única antes de coautoria, data).
            let entry = t.split([',', '.', ':']).next().unwrap_or(t);
            let key: String = fold(entry).chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
            if let Some((pk, _)) = &prev {
                if key < *pk {
                    order_bad.push(occ(&self.p[i], "fora da ordem alfabética"));
                }
            }
            prev = Some((key, i));
        }
        self.result(cat, Severity::Erro, "Ordem alfabética", "As referências estão em ordem alfabética.".into(), "No sistema autor-data, as referências devem estar em ordem alfabética de entrada (sobrenome do autor ou título).".into(), "NBR 6023:2018, 9.1 e NBR 10520:2023", order_bad);

        // Sobrenome em maiúsculas.
        let surname_bad: Vec<Occurrence> = refs
            .iter()
            .filter(|&&i| {
                let t = self.p[i].trimmed();
                if t.starts_with('_') || RE_REF_NUMBERED.is_match(t) {
                    return false;
                }
                let first: String = t.split([',', '.', ' ', ';']).next().unwrap_or("").to_string();
                first.chars().any(|c| c.is_lowercase())
            })
            .map(|&i| occ(&self.p[i], "a entrada deve começar pelo SOBRENOME em maiúsculas (ou pela primeira palavra do título em maiúsculas)"))
            .collect();
        self.result(cat, Severity::Aviso, "Sobrenome em maiúsculas", "As entradas começam pelo sobrenome (ou título) em maiúsculas.".into(), "O sobrenome do autor deve ser grafado em letras maiúsculas, seguido dos prenomes: SILVA, João.".into(), "NBR 6023:2018, 8.1.1", surname_bad);

        // Disponível em / Acesso em.
        let online_bad: Vec<Occurrence> = refs
            .iter()
            .filter(|&&i| {
                let f = fold(&self.p[i].text);
                (f.contains("DISPONIVEL EM") || f.contains("HTTP")) && !f.contains("ACESSO EM")
            })
            .map(|&i| occ(&self.p[i], "falta \"Acesso em: dia mês abreviado ano.\""))
            .collect();
        self.result(cat, Severity::Erro, "Documentos on-line", "As referências on-line trazem \"Disponível em:\" e \"Acesso em:\".".into(), "Documentos on-line exigem \"Disponível em: <endereço>. Acesso em: 10 mar. 2024.\"".into(), "NBR 6023:2018, 7.1.5", online_bad);

        // Ano.
        let year_bad: Vec<Occurrence> = refs.iter().filter(|&&i| !RE_YEAR.is_match(&self.p[i].text)).map(|&i| occ(&self.p[i], "ano de publicação não encontrado")).collect();
        self.result(cat, Severity::Aviso, "Ano de publicação", "Todas as referências têm ano de publicação.".into(), "Toda referência deve indicar a data (ano) de publicação. Na falta, use uma data aproximada entre colchetes, ex.: [2020?].".into(), "NBR 6023:2018, 8.6", year_bad);

        // Pontuação final.
        let end_bad: Vec<Occurrence> = refs.iter().filter(|&&i| !self.p[i].trimmed().ends_with('.')).map(|&i| occ(&self.p[i], "não termina com ponto")).collect();
        self.result(cat, Severity::Aviso, "Ponto final", "As referências terminam com ponto.".into(), "Cada referência termina com ponto final.".into(), "NBR 6023:2018, 6", end_bad);

        // Numeração.
        let numbered: Vec<Occurrence> = refs.iter().filter(|&&i| RE_REF_NUMBERED.is_match(self.p[i].trimmed())).map(|&i| occ(&self.p[i], "referência numerada")).collect();
        if !numbered.is_empty() {
            self.push(cat, Severity::Aviso, "Referências numeradas", "No sistema autor-data (o mais usado em TCC) as referências não são numeradas; a numeração só é usada com o sistema numérico de chamada.", "NBR 10520:2023 e NBR 6023:2018, 9.1", numbered);
        }
    }

    // -----------------------------------------------------------------------
    // Ilustrações e tabelas
    // -----------------------------------------------------------------------

    fn check_illustrations(&mut self) {
        let cat = Category::Ilustracoes;
        let captions: Vec<usize> = (self.text_start..self.p.len()).filter(|&i| self.roles[i] == Role::Caption).collect();
        if captions.is_empty() {
            return;
        }
        let mut sep_bad = Vec::new();
        let mut position_bad = Vec::new();
        let mut source_missing = Vec::new();
        let mut seq_bad = Vec::new();
        let mut not_cited = Vec::new();
        let mut counters: HashMap<String, u32> = HashMap::new();

        let text_corpus: Vec<(usize, String)> = (self.text_start..self.p.len())
            .filter(|&i| !matches!(self.roles[i], Role::Caption | Role::Toc | Role::Heading))
            .map(|i| (i, fold(&self.p[i].text)))
            .collect();

        for &i in &captions {
            let p = &self.p[i];
            let c = RE_CAPTION.captures(p.trimmed()).unwrap();
            let kind = c.get(1).unwrap().as_str();
            let number = c.get(2).unwrap().as_str();
            match c.get(3).map(|m| m.as_str()) {
                Some("–") | Some("—") => {}
                Some(s) => sep_bad.push(occ(p, format!("use travessão (–) em vez de \"{s}\""))),
                None => sep_bad.push(occ(p, "falta o travessão entre o número e o título")),
            }

            let is_tableish = matches!(fold(kind).as_str(), "TABELA" | "QUADRO");
            let is_ill = |j: usize| self.p[j].has_drawing || self.p[j].in_table || (is_tableish && self.roles[j] == Role::Table);
            if self.fmt {
                let next = self.next_nonempty(i);
                let prev = self.prev_nonempty(i);
                let next_ill = next.map(is_ill).unwrap_or(false) || p.has_drawing;
                let prev_ill = prev.map(is_ill).unwrap_or(false);
                if !next_ill && prev_ill {
                    position_bad.push(occ(p, "identificação abaixo da ilustração"));
                }
            }

            // Fonte depois da ilustração.
            let mut j = i + 1;
            let mut seen_nonempty = 0;
            let mut found_source = false;
            while j < self.p.len() && seen_nonempty < 6 {
                let q = &self.p[j];
                if !q.is_empty() {
                    if self.roles[j] == Role::Source || fold(q.trimmed()).starts_with("FONTE") {
                        found_source = true;
                        break;
                    }
                    if matches!(self.roles[j], Role::Heading | Role::Caption) {
                        break;
                    }
                    if !q.in_table && !q.has_drawing {
                        seen_nonempty += 1;
                        if self.fmt && seen_nonempty > 2 {
                            break;
                        }
                    }
                }
                j += 1;
            }
            if !found_source {
                source_missing.push(occ(p, "fonte não encontrada abaixo da ilustração"));
            }

            // Numeração sequencial por tipo.
            let key = fold(kind).replace("GRAFICO", "GRAFICO");
            if let Ok(n) = number.parse::<u32>() {
                let e = counters.entry(key.clone()).or_insert(0);
                if n != *e + 1 {
                    seq_bad.push(occ(p, format!("{kind} {n} após {kind} {}", *e)));
                }
                *e = n;
            }

            // Citada no texto.
            let pat = format!("{} {}", fold(kind), number);
            let abbrev = if key == "FIGURA" { Some(format!("FIG. {number}")) } else { None };
            let cited = text_corpus.iter().any(|(j, t)| {
                *j != i && (contains_token(t, &pat) || abbrev.as_ref().map(|a| contains_token(t, a)).unwrap_or(false))
            });
            if !cited {
                not_cited.push(occ(p, format!("\"{kind} {number}\" não é mencionada no texto")));
            }
        }

        let n = captions.len();
        self.result(cat, Severity::Aviso, "Identificação das ilustrações", format!("{n} identificação(ões) no formato \"Figura 1 – Título\"."), "A identificação é feita pela palavra designativa, número de ordem em algarismos arábicos, travessão e título: \"Figura 1 – Título\".".into(), "NBR 14724:2011, 5.8", sep_bad);
        if self.fmt {
            self.result(cat, Severity::Erro, "Identificação acima da ilustração", "As identificações estão acima das ilustrações/tabelas.".into(), "A identificação (título) da ilustração ou tabela aparece na parte superior.".into(), "NBR 14724:2011, 5.8 e 5.9", position_bad);
        }
        self.result(cat, Severity::Erro, "Fonte das ilustrações", "Todas as ilustrações/tabelas indicam a fonte.".into(), "Após a ilustração, na parte inferior, deve-se indicar a fonte consultada — elemento obrigatório, mesmo que seja produção do próprio autor (\"Fonte: elaborado pelo autor (2024).\").".into(), "NBR 14724:2011, 5.8", source_missing);
        self.result(cat, Severity::Aviso, "Numeração sequencial", "Cada tipo de ilustração tem numeração sequencial.".into(), "A numeração de cada tipo de ilustração (figuras, quadros, gráficos...) e de tabelas deve ser sequencial.".into(), "NBR 14724:2011, 5.8", seq_bad);
        self.result(cat, Severity::Aviso, "Ilustrações citadas no texto", "Todas as ilustrações são mencionadas no texto.".into(), "A ilustração deve ser citada no texto e inserida o mais próximo possível do trecho a que se refere.".into(), "NBR 14724:2011, 5.8", not_cited);
    }

    // -----------------------------------------------------------------------
    // Paginação
    // -----------------------------------------------------------------------

    fn check_pagination(&mut self) {
        let cat = Category::Paginacao;
        let pns = self.doc.page_numbers.clone();
        if pns.is_empty() {
            self.push(cat, Severity::Erro, "Numeração das páginas", "Não foi encontrado campo de número de página em cabeçalhos ou rodapés. As páginas devem ser numeradas a partir da primeira folha da parte textual.", "NBR 14724:2011, 5.3", vec![]);
            return;
        }
        let page_name = |i: usize| self.doc.pages.get(i).map(|p| p.name.clone()).unwrap_or_else(|| format!("Seção {}", i + 1));

        let footer: Vec<Occurrence> = pns.iter().filter(|p| p.place == PageNumberPlace::Footer).map(|p| occ_text(page_name(p.page_style), "número no rodapé")).collect();
        let header_count = pns.iter().filter(|p| p.place == PageNumberPlace::Header).count();
        self.result(
            cat,
            Severity::Erro,
            "Posição: canto superior",
            "O número de página está no cabeçalho.".into(),
            if header_count == 0 { "O número de página está no rodapé; deve ficar no canto superior direito da folha.".into() } else { "Há número de página no rodapé; ele deve ficar só no canto superior direito.".into() },
            "NBR 14724:2011, 5.3",
            footer,
        );
        // Elementos pré-textuais não exibem número.
        let pre_styles: HashSet<usize> = (0..self.text_start.min(self.p.len())).map(|i| self.p[i].page_style).collect();
        let first_style = self.p.first().map(|p| p.page_style).unwrap_or(0);
        let mut visible = Vec::new();
        for pn in &pns {
            if pn.conditional || !pre_styles.contains(&pn.page_style) {
                continue;
            }
            if pn.first_page_only && pn.page_style != first_style {
                continue;
            }
            visible.push(occ_text(
                page_name(pn.page_style),
                if pn.first_page_only { "a primeira página (capa) exibe número" } else { "páginas pré-textuais exibem número" },
            ));
        }
        self.result(
            cat,
            Severity::Erro,
            "Pré-textuais sem número visível",
            "As páginas pré-textuais não exibem número (contadas, mas não numeradas).".into(),
            "As folhas pré-textuais são contadas, mas não numeradas; o número aparece a partir da primeira folha da parte textual (introdução). Use uma quebra de seção (Word) ou um estilo de página próprio (LibreOffice) para os elementos pré-textuais.".into(),
            "NBR 14724:2011, 5.3",
            visible,
        );

        if header_count == 0 {
            return;
        }
        let not_right: Vec<Occurrence> = pns
            .iter()
            .filter(|p| p.place == PageNumberPlace::Header && p.align != Align::Right)
            .map(|p| occ_text(page_name(p.page_style), format!("alinhado {}", p.align.label())))
            .collect();
        self.result(cat, Severity::Erro, "Posição: à direita", "O número de página está alinhado à direita.".into(), "O número deve ficar no canto superior direito (no verso, quando frente e verso, no canto superior esquerdo).".into(), "NBR 14724:2011, 5.3", not_right);

        // 2 cm da borda superior.
        let mut dist_bad = Vec::new();
        let header_styles: HashSet<usize> = pns.iter().filter(|p| p.place == PageNumberPlace::Header).map(|p| p.page_style).collect();
        for s in header_styles {
            if let Some(d) = self.doc.pages.get(s).and_then(|p| p.header_distance_cm) {
                if !approx(d, 2.0, 0.15) {
                    dist_bad.push(occ_text(page_name(s), format!("cabeçalho a {} cm da borda", fmt_num(d))));
                }
            }
        }
        self.result(cat, Severity::Aviso, "Distância de 2 cm da borda", "O cabeçalho com a paginação está a 2 cm da borda superior.".into(), "A numeração fica a 2 cm da borda superior, com o último algarismo a 2 cm da borda direita.".into(), "NBR 14724:2011, 5.3", dist_bad);

        let big: Vec<Occurrence> = pns
            .iter()
            .filter(|p| p.size_pt.map(|s| s >= 12.0).unwrap_or(false))
            .map(|p| occ_text(page_name(p.page_style), format!("número em {} pt", fmt_num(p.size_pt.unwrap()))))
            .collect();
        self.result(cat, Severity::Aviso, "Tamanho da paginação", "A paginação usa fonte menor que a do texto.".into(), "A paginação deve usar tamanho de fonte menor que o do texto (ex.: 10).".into(), "NBR 14724:2011, 5.1", big);
    }

    // -----------------------------------------------------------------------
    // Notas de rodapé
    // -----------------------------------------------------------------------

    fn check_footnotes(&mut self) {
        let cat = Category::Notas;
        let notes = self.doc.footnotes.clone();
        if notes.is_empty() {
            return;
        }
        let size_bad = notes.iter().filter(|n| n.size_pt.map(|s| s >= 12.0).unwrap_or(false)).map(|n| occ(n, format!("nota em {} pt", fmt_num(n.size_pt.unwrap())))).collect();
        self.result(cat, Severity::Aviso, "Tamanho das notas", format!("{} nota(s) em fonte menor que a do texto.", notes.len()), "As notas de rodapé devem usar fonte menor que a do texto (ex.: 10).".into(), "NBR 14724:2011, 5.1", size_bad);
        let spacing_bad = notes.iter().filter(|n| !n.line_spacing.is_single()).map(|n| occ(n, format!("espaçamento {}", n.line_spacing.describe()))).collect();
        self.result(cat, Severity::Aviso, "Espaçamento das notas", "As notas usam espaçamento simples.".into(), "As notas de rodapé devem ser digitadas em espaço simples.".into(), "NBR 14724:2011, 5.2.1", spacing_bad);
    }
}

// ---------------------------------------------------------------------------
// Funções auxiliares
// ---------------------------------------------------------------------------

/// Remove o indicativo numérico do início de um título já normalizado.
fn strip_number(folded: &str) -> String {
    let mut s = folded.trim();
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    if trimmed.len() != s.len() {
        s = trimmed.trim_start_matches([' ', '-', '–', '—', ')', ':']).trim();
    }
    s.to_string()
}

fn is_caption(text: &str) -> bool {
    if text.chars().count() > 300 {
        return false;
    }
    let Some(c) = RE_CAPTION.captures(text) else { return false };
    let sep = c.get(3).map(|m| m.as_str());
    let rest = c.get(4).map(|m| m.as_str()).unwrap_or("");
    match sep {
        Some("–") | Some("—") | Some("-") | Some(":") => true,
        // "Figura 1. Título" é legenda; "Figura 1. A figura mostra..." também é tratado como legenda.
        Some(".") => rest.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) && rest.chars().count() < 200,
        _ => rest.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) && !rest.ends_with('.') && rest.chars().count() < 150,
    }
}

fn starts_like_list(text: &str) -> bool {
    let t = text.trim_start();
    t.starts_with(['•', '◦', '▪', '●', '–', '-', '*', '■', '□', '➢', '✓'])
        || Regex::new(r"^([a-z]|[ivx]{1,4})\)\s").map(|r| r.is_match(t)).unwrap_or(false)
}

fn valid_author(a: &str) -> bool {
    let a = a.trim();
    let a = a.strip_prefix("apud ").unwrap_or(a);
    !a.is_empty()
        && a.chars().count() <= 90
        && a.split_whitespace().count() <= 10
        && a.chars().next().map(|c| c.is_alphabetic() && c.is_uppercase()).unwrap_or(false)
        && !a.chars().any(|c| c.is_ascii_digit())
}

fn first_surname(a: &str) -> String {
    let a = a.trim();
    let a = a.trim_start_matches("apud ").trim_start_matches("cf. ");
    a.split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .find(|w| !w.is_empty())
        .unwrap_or("")
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_string()
}

fn is_all_upper(s: &str) -> bool {
    let letters: Vec<char> = s.chars().filter(|c| c.is_alphabetic()).collect();
    letters.len() >= 2 && letters.iter().all(|c| c.is_uppercase())
}

fn stopword(s: &str) -> bool {
    matches!(
        fold(s).as_str(),
        "EM" | "NO" | "NA" | "DE" | "DO" | "DA" | "ATE" | "DESDE" | "ANO" | "LEI" | "DECRETO" | "SEGUNDO" | "CONFORME" | "PARA" | "COMO" | "ENTRE" | "APOS" | "ANTES" | "TABELA" | "FIGURA" | "QUADRO" | "GRAFICO" | "O" | "A" | "OS" | "AS" | "E" | "JANEIRO" | "FEVEREIRO" | "MARCO" | "ABRIL" | "MAIO" | "JUNHO" | "JULHO" | "AGOSTO" | "SETEMBRO" | "OUTUBRO" | "NOVEMBRO" | "DEZEMBRO"
    )
}

fn contains_word(haystack: &str, word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    haystack.match_indices(word).any(|(pos, _)| {
        let before = haystack[..pos].chars().next_back();
        let after = haystack[pos + word.len()..].chars().next();
        !before.map(|c| c.is_alphanumeric()).unwrap_or(false) && !after.map(|c| c.is_alphanumeric()).unwrap_or(false)
    })
}

/// A referência (já normalizada) começa pelo sobrenome dado ou o traz entre os autores iniciais.
fn starts_with_author(folded_ref: &str, surname: &str) -> bool {
    let head: String = folded_ref.chars().take(120).collect();
    contains_word(&head, surname)
}

fn contains_token(haystack: &str, token: &str) -> bool {
    contains_word(haystack, token)
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
        None => String::new(),
    }
}
