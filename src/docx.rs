//! Leitor de documentos Word (.docx / OOXML).

use std::collections::HashMap;
use std::io::Read;

use crate::model::*;
use crate::xml::{self, Element};

const TWIP_PER_CM: f32 = 566.929;

fn twips_cm(v: f32) -> f32 {
    v / TWIP_PER_CM
}

fn num(s: Option<&str>) -> Option<f32> {
    s.and_then(|v| v.trim().parse::<f32>().ok())
}

fn toggle(el: &Element) -> bool {
    !matches!(
        el.attr("w:val"),
        Some("0") | Some("false") | Some("off") | Some("none")
    )
}

// ---------------------------------------------------------------------------
// Propriedades com herança
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct RunProps {
    font: Option<String>,
    size: Option<f32>,
    bold: Option<bool>,
    caps: Option<bool>,
    hidden: Option<bool>,
}

impl RunProps {
    fn overlay(&mut self, o: &RunProps) {
        if o.font.is_some() {
            self.font = o.font.clone();
        }
        if o.size.is_some() {
            self.size = o.size;
        }
        if o.bold.is_some() {
            self.bold = o.bold;
        }
        if o.caps.is_some() {
            self.caps = o.caps;
        }
        if o.hidden.is_some() {
            self.hidden = o.hidden;
        }
    }
}

#[derive(Debug, Clone, Default)]
struct ParaProps {
    align: Option<Align>,
    line: Option<LineSpacing>,
    before: Option<f32>,
    after: Option<f32>,
    ind_left: Option<f32>,
    ind_first: Option<f32>,
    page_break_before: Option<bool>,
    outline: Option<Option<u8>>,
    num_id: Option<String>,
    ilvl: Option<u32>,
    frame_align: Option<Align>,
}

impl ParaProps {
    fn overlay(&mut self, o: &ParaProps) {
        macro_rules! ov {
            ($($f:ident),*) => { $( if o.$f.is_some() { self.$f = o.$f.clone(); } )* };
        }
        ov!(align, line, before, after, ind_left, ind_first, page_break_before, outline, num_id, ilvl, frame_align);
    }
}

#[derive(Debug, Clone, Default)]
struct Style {
    name: String,
    based_on: Option<String>,
    ppr: ParaProps,
    rpr: RunProps,
}

#[derive(Debug, Default)]
struct Theme {
    major: Option<String>,
    minor: Option<String>,
}

#[derive(Debug, Clone)]
struct NumLevel {
    start: u32,
    fmt: String,
    text: String,
    ppr: ParaProps,
    pstyle: Option<String>,
}

#[derive(Debug, Default)]
struct Numbering {
    /// abstractNumId -> níveis
    abstracts: HashMap<String, Vec<NumLevel>>,
    /// numId -> (abstractNumId, startOverrides por nível)
    nums: HashMap<String, (String, HashMap<u32, u32>)>,
    counters: HashMap<String, Vec<u32>>,
}

impl Numbering {
    fn level(&self, num_id: &str, ilvl: u32) -> Option<&NumLevel> {
        let (abs, _) = self.nums.get(num_id)?;
        self.abstracts.get(abs)?.get(ilvl as usize)
    }

    fn level_for_style(&self, num_id: &str, style_id: &str) -> Option<u32> {
        let (abs, _) = self.nums.get(num_id)?;
        self.abstracts
            .get(abs)?
            .iter()
            .position(|l| l.pstyle.as_deref() == Some(style_id))
            .map(|p| p as u32)
    }

    /// Avança o contador e devolve o texto do número (ex.: "2.1"), ou `None` para marcadores.
    fn next(&mut self, num_id: &str, ilvl: u32) -> Option<String> {
        let (abs, overrides) = self.nums.get(num_id)?.clone();
        let levels = self.abstracts.get(&abs)?.clone();
        let lvl = levels.get(ilvl as usize)?;
        if lvl.fmt == "bullet" || lvl.fmt == "none" {
            return None;
        }
        let counters = self.counters.entry(abs.clone()).or_insert_with(|| {
            levels
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    overrides.get(&(i as u32)).copied().unwrap_or(l.start).saturating_sub(1)
                })
                .collect()
        });
        let i = ilvl as usize;
        if i < counters.len() {
            counters[i] += 1;
            for (j, c) in counters.iter_mut().enumerate().skip(i + 1) {
                *c = overrides
                    .get(&(j as u32))
                    .copied()
                    .unwrap_or(levels[j].start)
                    .saturating_sub(1);
            }
        }
        let mut out = lvl.text.clone();
        for (j, l) in levels.iter().enumerate().take(i + 1) {
            let v = counters.get(j).copied().unwrap_or(1).max(1);
            out = out.replace(&format!("%{}", j + 1), &format_counter(v, &l.fmt));
        }
        Some(out)
    }
}

fn format_counter(v: u32, fmt: &str) -> String {
    match fmt {
        "upperLetter" => letter(v).to_uppercase(),
        "lowerLetter" => letter(v),
        "upperRoman" => roman(v),
        "lowerRoman" => roman(v).to_lowercase(),
        _ => v.to_string(),
    }
}

fn letter(v: u32) -> String {
    let c = (b'a' + ((v.max(1) - 1) % 26) as u8) as char;
    c.to_string().repeat(((v.max(1) - 1) / 26 + 1) as usize)
}

fn roman(mut v: u32) -> String {
    let table = [
        (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"),
        (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
    ];
    let mut s = String::new();
    for (n, r) in table {
        while v >= n {
            s.push_str(r);
            v -= n;
        }
    }
    s
}

fn parse_rpr(el: &Element, theme: &Theme) -> RunProps {
    let mut r = RunProps::default();
    for c in el.elements() {
        match c.name.as_str() {
            "w:rFonts" => {
                if let Some(f) = c.attr("w:ascii").or(c.attr("w:hAnsi")) {
                    r.font = Some(f.to_string());
                } else if let Some(t) = c.attr("w:asciiTheme").or(c.attr("w:hAnsiTheme")) {
                    r.font = if t.starts_with("major") {
                        theme.major.clone()
                    } else {
                        theme.minor.clone()
                    };
                }
            }
            "w:sz" => r.size = num(c.attr("w:val")).map(|v| v / 2.0),
            "w:b" => r.bold = Some(toggle(c)),
            "w:caps" => r.caps = Some(toggle(c)),
            "w:vanish" => r.hidden = Some(toggle(c)),
            _ => {}
        }
    }
    r
}

fn parse_ppr(el: &Element) -> ParaProps {
    let mut p = ParaProps::default();
    for c in el.elements() {
        match c.name.as_str() {
            "w:jc" => {
                p.align = Some(match c.attr("w:val").unwrap_or("left") {
                    "both" | "distribute" | "justify" | "lowKashida" | "mediumKashida" | "highKashida" | "thaiDistribute" => Align::Justify,
                    "center" => Align::Center,
                    "right" | "end" => Align::Right,
                    _ => Align::Left,
                })
            }
            "w:spacing" => {
                if let Some(line) = num(c.attr("w:line")) {
                    p.line = Some(match c.attr("w:lineRule").unwrap_or("auto") {
                        "exact" => LineSpacing::Exact(line / 20.0),
                        "atLeast" => LineSpacing::AtLeast(line / 20.0),
                        _ => LineSpacing::Multiple(line / 240.0),
                    });
                }
                if let Some(b) = num(c.attr("w:before")) {
                    p.before = Some(b / 20.0);
                }
                if let Some(a) = num(c.attr("w:after")) {
                    p.after = Some(a / 20.0);
                }
            }
            "w:ind" => {
                if let Some(l) = num(c.attr("w:left").or(c.attr("w:start"))) {
                    p.ind_left = Some(twips_cm(l));
                }
                if let Some(f) = num(c.attr("w:firstLine")) {
                    p.ind_first = Some(twips_cm(f));
                }
                if let Some(h) = num(c.attr("w:hanging")) {
                    p.ind_first = Some(-twips_cm(h));
                }
            }
            "w:pageBreakBefore" => p.page_break_before = Some(toggle(c)),
            "w:outlineLvl" => {
                let v = num(c.attr("w:val")).unwrap_or(9.0) as u8;
                p.outline = Some(if v < 9 { Some(v + 1) } else { None });
            }
            "w:numPr" => {
                if let Some(id) = c.child("w:numId").and_then(|n| n.attr("w:val")) {
                    p.num_id = Some(id.to_string());
                }
                if let Some(l) = c.child("w:ilvl").and_then(|n| num(n.attr("w:val"))) {
                    p.ilvl = Some(l as u32);
                }
            }
            "w:framePr" => {
                p.frame_align = match c.attr("w:xAlign") {
                    Some("right") | Some("outside") => Some(Align::Right),
                    Some("center") => Some(Align::Center),
                    Some("left") | Some("inside") => Some(Align::Left),
                    _ => None,
                }
            }
            _ => {}
        }
    }
    p
}

// ---------------------------------------------------------------------------
// Contexto de leitura
// ---------------------------------------------------------------------------

struct Ctx {
    styles: HashMap<String, Style>,
    default_para_style: Option<String>,
    defaults_ppr: ParaProps,
    defaults_rpr: RunProps,
    theme: Theme,
    numbering: Numbering,
    /// Pilha de campos abertos (instrução acumulada).
    fields: Vec<String>,
}

impl Ctx {
    fn resolve_style(&self, id: &str, depth: u32) -> (ParaProps, RunProps) {
        let Some(st) = self.styles.get(id) else {
            return Default::default();
        };
        let (mut p, mut r) = match (&st.based_on, depth < 20) {
            (Some(b), true) => self.resolve_style(b, depth + 1),
            _ => Default::default(),
        };
        p.overlay(&st.ppr);
        r.overlay(&st.rpr);
        (p, r)
    }

    fn in_toc(&self) -> bool {
        self.fields.iter().any(|f| f.trim_start().starts_with("TOC"))
    }
}

#[derive(Default)]
struct RunAcc {
    text: String,
    font_chars: HashMap<String, usize>,
    size_chars: HashMap<i32, usize>,
    bold_chars: usize,
    caps_chars: usize,
    total_chars: usize,
    has_drawing: bool,
    break_before_text: bool,
    break_after_text: bool,
    page_field: bool,
    page_field_conditional: bool,
    page_field_size: Option<f32>,
    tabs_before_page: usize,
    ptab_right: bool,
}

impl RunAcc {
    fn add_text(&mut self, t: &str, rp: &RunProps) {
        self.text.push_str(t);
        let n = t.chars().filter(|c| !c.is_whitespace()).count();
        if n == 0 {
            return;
        }
        self.total_chars += n;
        if let Some(f) = &rp.font {
            *self.font_chars.entry(f.clone()).or_default() += n;
        }
        if let Some(s) = rp.size {
            *self.size_chars.entry((s * 2.0).round() as i32).or_default() += n;
        }
        if rp.bold == Some(true) {
            self.bold_chars += n;
        }
        if rp.caps == Some(true) {
            self.caps_chars += n;
        }
    }
}

fn walk_runs(el: &Element, ctx: &mut Ctx, base_rpr: &RunProps, acc: &mut RunAcc) {
    for c in el.elements() {
        match c.name.as_str() {
            "w:pPr" | "w:del" | "w:moveFrom" | "w:rPr" => {}
            "w:fldSimple" => {
                let instr = c.attr("w:instr").unwrap_or("").to_string();
                note_field_instr(&instr, acc);
                if is_page_instr(&instr) {
                    acc.page_field_size = base_rpr.size;
                }
                ctx.fields.push(instr);
                walk_runs(c, ctx, base_rpr, acc);
                ctx.fields.pop();
            }
            "w:r" => walk_run(c, ctx, base_rpr, acc),
            _ => walk_runs(c, ctx, base_rpr, acc),
        }
    }
}

fn is_page_instr(instr: &str) -> bool {
    instr
        .split(|c: char| !c.is_ascii_alphabetic())
        .any(|w| w == "PAGE")
}

fn note_field_instr(instr: &str, acc: &mut RunAcc) {
    if is_page_instr(instr) {
        if !acc.page_field {
            acc.tabs_before_page = acc.text.matches('\t').count();
        }
        acc.page_field = true;
    }
    if instr.trim_start().starts_with("IF") {
        acc.page_field_conditional = true;
    }
}

fn walk_run(r: &Element, ctx: &mut Ctx, base_rpr: &RunProps, acc: &mut RunAcc) {
    let mut rp = base_rpr.clone();
    if let Some(rpr) = r.child("w:rPr") {
        if let Some(cs) = rpr.child("w:rStyle").and_then(|s| s.attr("w:val")) {
            let (_, crp) = ctx.resolve_style(cs, 0);
            rp.overlay(&crp);
        }
        rp.overlay(&parse_rpr(rpr, &ctx.theme));
    }
    if rp.hidden == Some(true) {
        return;
    }
    for c in r.elements() {
        match c.name.as_str() {
            "w:t" => {
                let t = c.text();
                acc.add_text(&t, &rp);
            }
            "w:tab" => acc.text.push('\t'),
            "w:ptab" => {
                if c.attr("w:alignment") == Some("right") {
                    acc.ptab_right = true;
                }
                acc.text.push('\t');
            }
            "w:br" | "w:cr" => {
                if c.attr("w:type") == Some("page") {
                    if acc.text.trim().is_empty() {
                        acc.break_before_text = true;
                    } else {
                        acc.break_after_text = true;
                    }
                } else {
                    acc.text.push('\n');
                }
            }
            "w:noBreakHyphen" => acc.add_text("-", &rp),
            "w:drawing" | "w:pict" | "w:object" | "mc:AlternateContent" => acc.has_drawing = true,
            "w:fldChar" => match c.attr("w:fldCharType") {
                Some("begin") => ctx.fields.push(String::new()),
                Some("end") => {
                    ctx.fields.pop();
                }
                _ => {}
            },
            "w:instrText" => {
                let t = c.text();
                if let Some(top) = ctx.fields.last_mut() {
                    top.push_str(&t);
                    let instr = top.clone();
                    note_field_instr(&instr, acc);
                    if is_page_instr(&instr) {
                        acc.page_field_size = rp.size;
                    }
                }
            }
            _ => {}
        }
    }
}

struct ParaOut {
    para: Paragraph,
    break_after: bool,
    sect: Option<Element>,
    acc_page: Option<(Align, Option<f32>, bool)>,
}

fn read_paragraph(p: &Element, ctx: &mut Ctx, in_table: bool) -> ParaOut {
    let ppr_el = p.child("w:pPr");
    let style_id = ppr_el
        .and_then(|pp| pp.child("w:pStyle"))
        .and_then(|s| s.attr("w:val"))
        .map(str::to_string)
        .or_else(|| ctx.default_para_style.clone());

    let mut pp = ctx.defaults_ppr.clone();
    let mut rp = ctx.defaults_rpr.clone();
    let mut style_name = String::new();
    if let Some(sid) = &style_id {
        let (sp, sr) = ctx.resolve_style(sid, 0);
        pp.overlay(&sp);
        rp.overlay(&sr);
        style_name = ctx
            .styles
            .get(sid)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| sid.clone());
    }
    let direct = ppr_el.map(parse_ppr).unwrap_or_default();

    // Numeração (lista / estrutura de tópicos): aplica o recuo do nível antes da formatação direta.
    let num_id = direct.num_id.clone().or(pp.num_id.clone());
    let mut auto_number = None;
    let mut list_item = false;
    if let Some(nid) = num_id.filter(|n| n != "0") {
        list_item = true;
        let ilvl = direct
            .ilvl
            .or(pp.ilvl)
            .or_else(|| style_id.as_deref().and_then(|s| ctx.numbering.level_for_style(&nid, s)))
            .unwrap_or(0);
        if let Some(l) = ctx.numbering.level(&nid, ilvl) {
            let lp = l.ppr.clone();
            pp.overlay(&lp);
        }
        auto_number = ctx.numbering.next(&nid, ilvl);
    }
    pp.overlay(&direct);

    let mut mark_rp = rp.clone();
    if let Some(mrpr) = ppr_el.and_then(|x| x.child("w:rPr")) {
        mark_rp.overlay(&parse_rpr(mrpr, &ctx.theme));
    }

    let in_toc_before = ctx.in_toc();
    let mut acc = RunAcc::default();
    walk_runs(p, ctx, &rp, &mut acc);
    let is_toc = in_toc_before || ctx.in_toc() || style_name.to_lowercase().starts_with("toc") || style_name.to_lowercase().starts_with("sumário");

    let dominant = |m: &HashMap<String, usize>| m.iter().max_by_key(|(_, n)| **n).map(|(k, _)| k.clone());
    let font = dominant(&acc.font_chars).or(mark_rp.font.clone());
    let size = acc
        .size_chars
        .iter()
        .max_by_key(|(_, n)| **n)
        .map(|(k, _)| *k as f32 / 2.0)
        .or(mark_rp.size);
    let bold = if acc.total_chars > 0 {
        acc.bold_chars * 2 > acc.total_chars
    } else {
        mark_rp.bold == Some(true)
    };
    let caps = acc.total_chars > 0 && acc.caps_chars * 2 > acc.total_chars;

    let outline_from_name = heading_level_from_name(&style_name);
    let outline_level = pp.outline.flatten().or(outline_from_name);

    let acc_page = if acc.page_field {
        let align = if acc.ptab_right {
            Align::Right
        } else if let Some(fa) = pp.frame_align {
            fa
        } else if pp.align.unwrap_or_default() == Align::Left && acc.tabs_before_page >= 2 {
            Align::Right
        } else if pp.align.unwrap_or_default() == Align::Left && acc.tabs_before_page == 1 {
            Align::Center
        } else {
            pp.align.unwrap_or_default()
        };
        Some((align, acc.page_field_size.or(size), acc.page_field_conditional))
    } else {
        None
    };

    let sect = ppr_el.and_then(|x| x.child("w:sectPr")).cloned();
    let para = Paragraph {
        number: 0,
        text: acc.text.clone(),
        style_name,
        font,
        size_pt: size,
        bold,
        caps,
        line_spacing: pp.line.unwrap_or(LineSpacing::Multiple(1.0)),
        align: pp.align.unwrap_or_default(),
        indent_left_cm: pp.ind_left.unwrap_or(0.0),
        indent_first_cm: pp.ind_first.unwrap_or(0.0),
        space_before_pt: pp.before.unwrap_or(0.0),
        space_after_pt: pp.after.unwrap_or(0.0),
        outline_level,
        auto_number,
        list_item: list_item && outline_level.is_none(),
        in_table,
        has_drawing: acc.has_drawing,
        starts_new_page: pp.page_break_before.unwrap_or(false) || acc.break_before_text,
        is_toc,
        page_style: 0,
    };
    ParaOut {
        para,
        break_after: acc.break_after_text,
        sect,
        acc_page,
    }
}

pub fn heading_level_from_name(name: &str) -> Option<u8> {
    let n = name.trim().to_lowercase();
    for prefix in ["heading", "título", "titulo", "ttulo", "title"] {
        if let Some(rest) = n.strip_prefix(prefix) {
            let rest = rest.trim().trim_start_matches('_').trim();
            if let Ok(v) = rest.parse::<u8>() {
                if (1..=9).contains(&v) {
                    return Some(v);
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Seções / páginas
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct SectInfo {
    page: PageSetup,
    new_page: bool,
    title_pg: bool,
    headers: HashMap<String, String>,
    footers: HashMap<String, String>,
}

fn read_sect(s: &Element, idx: usize) -> SectInfo {
    let mut info = SectInfo {
        new_page: true,
        ..Default::default()
    };
    info.page.name = format!("Seção {}", idx + 1);
    if let Some(sz) = s.child("w:pgSz") {
        info.page.width_cm = twips_cm(num(sz.attr("w:w")).unwrap_or(11906.0));
        info.page.height_cm = twips_cm(num(sz.attr("w:h")).unwrap_or(16838.0));
        info.page.landscape = sz.attr("w:orient") == Some("landscape");
    } else {
        info.page.width_cm = 21.0;
        info.page.height_cm = 29.7;
    }
    if let Some(m) = s.child("w:pgMar") {
        let g = |k| twips_cm(num(m.attr(k)).unwrap_or(0.0).abs());
        info.page.margin_top_cm = g("w:top");
        info.page.margin_bottom_cm = g("w:bottom");
        info.page.margin_left_cm = g("w:left") + g("w:gutter");
        info.page.margin_right_cm = g("w:right");
        info.page.header_distance_cm = m.attr("w:header").and_then(|v| v.parse::<f32>().ok()).map(twips_cm);
    }
    if let Some(t) = s.child("w:type").and_then(|t| t.attr("w:val")) {
        info.new_page = t != "continuous";
    }
    info.title_pg = s.child("w:titlePg").map(toggle).unwrap_or(false);
    for h in s.children_named("w:headerReference") {
        if let (Some(t), Some(id)) = (h.attr("w:type"), h.attr("r:id")) {
            info.headers.insert(t.into(), id.into());
        }
    }
    for h in s.children_named("w:footerReference") {
        if let (Some(t), Some(id)) = (h.attr("w:type"), h.attr("r:id")) {
            info.footers.insert(t.into(), id.into());
        }
    }
    info
}

// ---------------------------------------------------------------------------
// Entrada principal
// ---------------------------------------------------------------------------

fn read_part(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let mut f = zip.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

pub fn load(path: &std::path::Path) -> Result<Document, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("Não foi possível abrir o arquivo: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| "O arquivo não é um .docx válido (não é um pacote ZIP).".to_string())?;

    let doc_xml = read_part(&mut zip, "word/document.xml").ok_or("word/document.xml não encontrado: o arquivo não parece ser um .docx.")?;
    let doc = xml::parse(&doc_xml)?;

    // Tema
    let mut theme = Theme::default();
    if let Some(t) = read_part(&mut zip, "word/theme/theme1.xml").and_then(|s| xml::parse(&s).ok()) {
        theme.major = t.find("a:majorFont").and_then(|m| m.child("a:latin")).and_then(|l| l.attr("typeface")).map(str::to_string);
        theme.minor = t.find("a:minorFont").and_then(|m| m.child("a:latin")).and_then(|l| l.attr("typeface")).map(str::to_string);
    }

    // Estilos
    let mut styles = HashMap::new();
    let mut default_para_style = None;
    // Padrões do Word quando docDefaults não define: 10 pt, espaçamento simples.
    let mut defaults_rpr = RunProps {
        size: Some(10.0),
        font: Some("Times New Roman".into()),
        ..Default::default()
    };
    let mut defaults_ppr = ParaProps::default();
    if let Some(s) = read_part(&mut zip, "word/styles.xml").and_then(|s| xml::parse(&s).ok()) {
        if let Some(dd) = s.child("w:docDefaults") {
            if let Some(r) = dd.child("w:rPrDefault").and_then(|x| x.child("w:rPr")) {
                defaults_rpr.overlay(&parse_rpr(r, &theme));
            }
            if let Some(p) = dd.child("w:pPrDefault").and_then(|x| x.child("w:pPr")) {
                defaults_ppr = parse_ppr(p);
            }
        }
        for st in s.children_named("w:style") {
            let Some(id) = st.attr("w:styleId") else { continue };
            if st.attr("w:type") == Some("paragraph") && matches!(st.attr("w:default"), Some("1") | Some("true")) {
                default_para_style = Some(id.to_string());
            }
            let style = Style {
                name: st.child("w:name").and_then(|n| n.attr("w:val")).unwrap_or(id).to_string(),
                based_on: st.child("w:basedOn").and_then(|n| n.attr("w:val")).map(str::to_string),
                ppr: st.child("w:pPr").map(parse_ppr).unwrap_or_default(),
                rpr: st.child("w:rPr").map(|r| parse_rpr(r, &theme)).unwrap_or_default(),
            };
            styles.insert(id.to_string(), style);
        }
    }

    // Numeração
    let mut numbering = Numbering::default();
    if let Some(n) = read_part(&mut zip, "word/numbering.xml").and_then(|s| xml::parse(&s).ok()) {
        for a in n.children_named("w:abstractNum") {
            let Some(id) = a.attr("w:abstractNumId") else { continue };
            let mut levels: Vec<NumLevel> = Vec::new();
            for l in a.children_named("w:lvl") {
                levels.push(NumLevel {
                    start: l.child("w:start").and_then(|x| num(x.attr("w:val"))).unwrap_or(1.0) as u32,
                    fmt: l.child("w:numFmt").and_then(|x| x.attr("w:val")).unwrap_or("decimal").to_string(),
                    text: l.child("w:lvlText").and_then(|x| x.attr("w:val")).unwrap_or("").to_string(),
                    ppr: l.child("w:pPr").map(parse_ppr).unwrap_or_default(),
                    pstyle: l.child("w:pStyle").and_then(|x| x.attr("w:val")).map(str::to_string),
                });
            }
            numbering.abstracts.insert(id.to_string(), levels);
        }
        for nm in n.children_named("w:num") {
            let (Some(id), Some(abs)) = (nm.attr("w:numId"), nm.child("w:abstractNumId").and_then(|x| x.attr("w:val"))) else {
                continue;
            };
            let mut ov = HashMap::new();
            for o in nm.children_named("w:lvlOverride") {
                if let (Some(l), Some(s)) = (num(o.attr("w:ilvl")), o.child("w:startOverride").and_then(|x| num(x.attr("w:val")))) {
                    ov.insert(l as u32, s as u32);
                }
            }
            numbering.nums.insert(id.to_string(), (abs.to_string(), ov));
        }
    }

    // Relações (cabeçalhos, rodapés)
    let mut rels: HashMap<String, String> = HashMap::new();
    if let Some(r) = read_part(&mut zip, "word/_rels/document.xml.rels").and_then(|s| xml::parse(&s).ok()) {
        for rel in r.children_named("Relationship") {
            if let (Some(id), Some(t)) = (rel.attr("Id"), rel.attr("Target")) {
                let t = t.trim_start_matches('/').trim_start_matches("word/");
                rels.insert(id.to_string(), format!("word/{t}"));
            }
        }
    }

    let mut ctx = Ctx {
        styles,
        default_para_style,
        defaults_ppr,
        defaults_rpr,
        theme,
        numbering,
        fields: Vec::new(),
    };

    let body = doc.child("w:body").ok_or("Documento sem corpo (w:body).")?;
    let mut paragraphs: Vec<Paragraph> = Vec::new();
    let mut sects: Vec<(SectInfo, usize)> = Vec::new(); // (seção, índice do último parágrafo)
    let mut pending_new_page = false;

    fn walk_block(
        el: &Element,
        ctx: &mut Ctx,
        in_table: bool,
        force_toc: bool,
        paragraphs: &mut Vec<Paragraph>,
        sects: &mut Vec<(SectInfo, usize)>,
        pending: &mut bool,
    ) {
        for c in el.elements() {
            match c.name.as_str() {
                "w:p" => {
                    let out = read_paragraph(c, ctx, in_table);
                    let mut para = out.para;
                    if *pending {
                        para.starts_new_page = true;
                        *pending = false;
                    }
                    if force_toc {
                        para.is_toc = true;
                    }
                    paragraphs.push(para);
                    if out.break_after {
                        *pending = true;
                    }
                    if let Some(s) = out.sect {
                        let info = read_sect(&s, sects.len());
                        if info.new_page {
                            *pending = true;
                        }
                        sects.push((info, paragraphs.len()));
                    }
                }
                "w:tbl" => {
                    for tr in c.children_named("w:tr") {
                        for tc in tr.children_named("w:tc") {
                            walk_block(tc, ctx, true, force_toc, paragraphs, sects, pending);
                        }
                    }
                }
                "w:sdt" => {
                    let is_toc = c
                        .child("w:sdtPr")
                        .and_then(|p| p.find("w:docPartGallery"))
                        .and_then(|g| g.attr("w:val"))
                        .map(|v| v.contains("Table of Contents"))
                        .unwrap_or(false);
                    if let Some(content) = c.child("w:sdtContent") {
                        walk_block(content, ctx, in_table, force_toc || is_toc, paragraphs, sects, pending);
                    }
                }
                "w:sectPr" => {
                    let info = read_sect(c, sects.len());
                    sects.push((info, paragraphs.len()));
                }
                "w:customXml" | "w:ins" | "w:moveTo" | "w:smartTag" => {
                    walk_block(c, ctx, in_table, force_toc, paragraphs, sects, pending)
                }
                _ => {}
            }
        }
    }
    walk_block(body, &mut ctx, false, false, &mut paragraphs, &mut sects, &mut pending_new_page);

    for (i, p) in paragraphs.iter_mut().enumerate() {
        p.number = i + 1;
        // A seção k termina no parágrafo de índice sects[k].1 (exclusivo).
        p.page_style = sects
            .iter()
            .position(|(_, end)| i < *end)
            .unwrap_or(sects.len().saturating_sub(1));
    }
    if let Some(first) = paragraphs.first_mut() {
        first.starts_new_page = true;
    }

    // Herança de cabeçalhos/rodapés entre seções.
    let mut eff_headers: HashMap<String, String> = HashMap::new();
    let mut eff_footers: HashMap<String, String> = HashMap::new();
    let mut page_numbers = Vec::new();
    let mut part_cache: HashMap<String, Vec<(Align, Option<f32>, bool)>> = HashMap::new();
    let mut seen: Vec<(String, bool, bool)> = Vec::new();

    for (si, (sect, _)) in sects.iter().enumerate() {
        for (k, v) in &sect.headers {
            eff_headers.insert(k.clone(), v.clone());
        }
        for (k, v) in &sect.footers {
            eff_footers.insert(k.clone(), v.clone());
        }
        for (place, map) in [(PageNumberPlace::Header, &eff_headers), (PageNumberPlace::Footer, &eff_footers)] {
            for (kind, rid) in map {
                let first_only = kind == "first";
                if first_only && !sect.title_pg {
                    continue;
                }
                let Some(part) = rels.get(rid).cloned() else { continue };
                let key = (part.clone(), si == 0, first_only);
                if seen.contains(&key) {
                    continue;
                }
                seen.push(key);
                let fields = if let Some(f) = part_cache.get(&part) {
                    f.clone()
                } else {
                    let mut found = Vec::new();
                    if let Some(x) = read_part(&mut zip, &part).and_then(|s| xml::parse(&s).ok()) {
                        let mut ps = Vec::new();
                        x.find_all("w:p", &mut ps);
                        ctx.fields.clear();
                        for p in ps {
                            let out = read_paragraph(p, &mut ctx, false);
                            if let Some(info) = out.acc_page {
                                found.push(info);
                            }
                        }
                        ctx.fields.clear();
                    }
                    part_cache.insert(part.clone(), found.clone());
                    found
                };
                for (align, size, conditional) in fields {
                    page_numbers.push(PageNumberField {
                        place,
                        align,
                        size_pt: size,
                        conditional,
                        page_style: si,
                        first_page_only: first_only,
                    });
                }
            }
        }
    }

    // Notas de rodapé
    let mut footnotes = Vec::new();
    if let Some(f) = read_part(&mut zip, "word/footnotes.xml").and_then(|s| xml::parse(&s).ok()) {
        for note in f.children_named("w:footnote") {
            if note.attr("w:type").is_some() {
                continue; // separadores
            }
            for p in note.children_named("w:p") {
                let mut para = read_paragraph(p, &mut ctx, false).para;
                if !para.text.trim().is_empty() {
                    para.number = footnotes.len() + 1;
                    footnotes.push(para);
                }
            }
        }
    }

    let uses_heading_styles = paragraphs.iter().any(|p| p.outline_level.is_some() && !p.text.trim().is_empty());

    Ok(Document {
        kind: SourceKind::Docx,
        file_name: path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
        paragraphs,
        pages: sects.into_iter().map(|(s, _)| s.page).collect(),
        page_numbers,
        footnotes,
        uses_heading_styles,
    })
}
