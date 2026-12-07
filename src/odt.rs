//! Leitor de documentos OpenDocument Text (.odt — LibreOffice/OpenOffice).

use std::collections::HashMap;
use std::io::Read;

use crate::model::*;
use crate::xml::{self, Element, Node};

/// Converte um comprimento ODF ("1.25cm", "12pt", "0.5in"...) para centímetros.
fn len_cm(s: &str) -> Option<f32> {
    let s = s.trim();
    let split = s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len());
    let (v, unit) = s.split_at(split);
    let v: f32 = v.trim().parse().ok()?;
    Some(match unit {
        "cm" => v,
        "mm" => v / 10.0,
        "in" => v * 2.54,
        "pt" => v * 2.54 / 72.0,
        "pc" => v * 12.0 * 2.54 / 72.0,
        "px" => v * 2.54 / 96.0,
        "" => v,
        _ => return None,
    })
}

fn len_pt(s: &str) -> Option<f32> {
    len_cm(s).map(|cm| cm / 2.54 * 72.0)
}

#[derive(Debug, Clone, Default)]
struct Props {
    font: Option<String>,
    size: Option<f32>,
    size_pct: Option<f32>,
    bold: Option<bool>,
    caps: Option<bool>,
    align: Option<Align>,
    line: Option<LineSpacing>,
    before: Option<f32>,
    after: Option<f32>,
    ind_left: Option<f32>,
    ind_first: Option<f32>,
    break_before: Option<bool>,
    break_after: Option<bool>,
    outline: Option<u8>,
}

impl Props {
    fn overlay(&mut self, o: &Props) {
        macro_rules! ov {
            ($($f:ident),*) => { $( if o.$f.is_some() { self.$f = o.$f.clone(); } )* };
        }
        ov!(font, bold, caps, align, line, before, after, ind_left, ind_first, break_before, break_after, outline);
        if let Some(s) = o.size {
            self.size = Some(s);
        } else if let Some(p) = o.size_pct {
            self.size = self.size.map(|b| b * p / 100.0);
        }
    }
}

#[derive(Debug, Clone, Default)]
struct OStyle {
    display_name: String,
    parent: Option<String>,
    master_page: Option<String>,
    props: Props,
}

struct Scope<'a> {
    auto: &'a HashMap<String, OStyle>,
    common: &'a HashMap<String, OStyle>,
    default_para: &'a Props,
    fonts: &'a HashMap<String, String>,
}

impl Scope<'_> {
    fn get(&self, name: &str) -> Option<&OStyle> {
        self.auto.get(name).or_else(|| self.common.get(name))
    }

    fn resolve(&self, name: &str) -> Props {
        let mut chain = Vec::new();
        let mut cur = Some(name.to_string());
        while let Some(n) = cur {
            if chain.len() > 30 {
                break;
            }
            match self.get(&n) {
                Some(st) => {
                    chain.push(st);
                    cur = st.parent.clone();
                }
                None => break,
            }
        }
        let mut p = self.default_para.clone();
        for st in chain.iter().rev() {
            p.overlay(&st.props);
        }
        if let Some(f) = &p.font {
            if let Some(fam) = self.fonts.get(f) {
                p.font = Some(fam.clone());
            }
        }
        p
    }

    fn display_name(&self, name: &str) -> String {
        // Estilos automáticos (P1, P2...) herdam o nome do estilo "real".
        let mut cur = Some(name.to_string());
        let mut guard = 0;
        while let Some(n) = cur {
            guard += 1;
            if guard > 30 {
                break;
            }
            if self.auto.contains_key(&n) {
                cur = self.auto[&n].parent.clone();
                continue;
            }
            return self
                .common
                .get(&n)
                .map(|s| s.display_name.clone())
                .unwrap_or(n);
        }
        String::new()
    }
}

fn parse_props(st: &Element) -> Props {
    let mut p = Props::default();
    if let Some(pp) = st.child("style:paragraph-properties") {
        p.align = pp.attr("fo:text-align").map(|a| match a {
            "justify" => Align::Justify,
            "center" => Align::Center,
            "end" | "right" => Align::Right,
            _ => Align::Left,
        });
        if let Some(lh) = pp.attr("fo:line-height") {
            if let Some(pct) = lh.strip_suffix('%') {
                p.line = pct.trim().parse::<f32>().ok().map(|v| LineSpacing::Multiple(v / 100.0));
            } else if lh == "normal" {
                p.line = Some(LineSpacing::Multiple(1.0));
            } else {
                p.line = len_pt(lh).map(LineSpacing::Exact);
            }
        } else if let Some(al) = pp.attr("style:line-height-at-least") {
            p.line = len_pt(al).map(LineSpacing::AtLeast);
        }
        p.before = pp.attr("fo:margin-top").and_then(len_pt);
        p.after = pp.attr("fo:margin-bottom").and_then(len_pt);
        p.ind_left = pp.attr("fo:margin-left").and_then(len_cm);
        p.ind_first = pp.attr("fo:text-indent").and_then(len_cm);
        p.break_before = pp.attr("fo:break-before").map(|v| v == "page");
        p.break_after = pp.attr("fo:break-after").map(|v| v == "page");
    }
    if let Some(tp) = st.child("style:text-properties") {
        p.font = tp
            .attr("style:font-name")
            .or(tp.attr("fo:font-family"))
            .map(|f| f.trim_matches('\'').trim_matches('"').to_string());
        if let Some(sz) = tp.attr("fo:font-size") {
            if let Some(pct) = sz.strip_suffix('%') {
                p.size_pct = pct.parse().ok();
            } else {
                p.size = len_pt(sz);
            }
        }
        p.bold = tp.attr("fo:font-weight").map(|w| w == "bold" || w.parse::<u32>().map(|v| v >= 600).unwrap_or(false));
        p.caps = tp.attr("fo:text-transform").map(|t| t == "uppercase");
    }
    if let Some(l) = st.attr("style:default-outline-level").and_then(|v| v.parse::<u8>().ok()) {
        if l > 0 {
            p.outline = Some(l);
        }
    }
    p
}

fn read_styles(container: Option<&Element>, out: &mut HashMap<String, OStyle>) {
    let Some(c) = container else { return };
    for st in c.children_named("style:style") {
        let Some(name) = st.attr("style:name") else { continue };
        out.insert(
            name.to_string(),
            OStyle {
                display_name: st.attr("style:display-name").unwrap_or(name).replace("_20_", " "),
                parent: st.attr("style:parent-style-name").map(str::to_string),
                master_page: st.attr("style:master-page-name").filter(|m| !m.is_empty()).map(str::to_string),
                props: parse_props(st),
            },
        );
    }
}

fn read_fonts(root: &Element, out: &mut HashMap<String, String>) {
    if let Some(decls) = root.child("office:font-face-decls") {
        for f in decls.children_named("style:font-face") {
            if let (Some(n), Some(fam)) = (f.attr("style:name"), f.attr("svg:font-family")) {
                out.insert(n.to_string(), fam.trim_matches('\'').trim_matches('"').to_string());
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
struct OutlineLevel {
    format: String,
    prefix: String,
    suffix: String,
    display: usize,
}

// ---------------------------------------------------------------------------
// Leitura do corpo
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Acc {
    text: String,
    font_chars: HashMap<String, usize>,
    size_chars: HashMap<i32, usize>,
    bold_chars: usize,
    caps_chars: usize,
    total: usize,
    has_drawing: bool,
    number: Option<String>,
    page_number: bool,
    tabs_before_page: usize,
    /// Parágrafos encontrados dentro de quadros (legendas, caixas de texto).
    framed: Vec<Element>,
    footnotes: Vec<Element>,
}

impl Acc {
    fn add(&mut self, t: &str, p: &Props) {
        self.text.push_str(t);
        let n = t.chars().filter(|c| !c.is_whitespace()).count();
        if n == 0 {
            return;
        }
        self.total += n;
        if let Some(f) = &p.font {
            *self.font_chars.entry(f.clone()).or_default() += n;
        }
        if let Some(s) = p.size {
            *self.size_chars.entry((s * 2.0).round() as i32).or_default() += n;
        }
        if p.bold == Some(true) {
            self.bold_chars += n;
        }
        if p.caps == Some(true) {
            self.caps_chars += n;
        }
    }
}

fn walk_inline(el: &Element, scope: &Scope, props: &Props, acc: &mut Acc) {
    for c in &el.children {
        match c {
            Node::Text(t) => acc.add(t, props),
            Node::Element(e) => match e.name.as_str() {
                "text:span" | "text:a" | "text:sequence" | "text:sequence-ref" | "text:bookmark-ref" | "text:reference-ref" | "text:meta" | "text:ruby" | "text:ruby-base" => {
                    let mut p = props.clone();
                    if let Some(sn) = e.attr("text:style-name") {
                        if let Some(st) = scope.get(sn) {
                            // Estilo de caractere: aplica só as propriedades de texto.
                            let mut cp = Props::default();
                            let mut chain = vec![st];
                            let mut cur = st.parent.clone();
                            while let Some(n) = cur {
                                match scope.get(&n) {
                                    Some(s) if chain.len() < 20 => {
                                        chain.push(s);
                                        cur = s.parent.clone();
                                    }
                                    _ => break,
                                }
                            }
                            for s in chain.iter().rev() {
                                cp.overlay(&s.props);
                            }
                            if let Some(f) = &cp.font {
                                p.font = Some(scope.fonts.get(f).cloned().unwrap_or_else(|| f.clone()));
                            }
                            if cp.size.is_some() {
                                p.size = cp.size;
                            } else if let (Some(pct), Some(b)) = (cp.size_pct, p.size) {
                                p.size = Some(b * pct / 100.0);
                            }
                            if cp.bold.is_some() {
                                p.bold = cp.bold;
                            }
                            if cp.caps.is_some() {
                                p.caps = cp.caps;
                            }
                        }
                    }
                    walk_inline(e, scope, &p, acc);
                }
                "text:s" => {
                    let n: usize = e.attr("text:c").and_then(|v| v.parse().ok()).unwrap_or(1);
                    acc.text.push_str(&" ".repeat(n));
                }
                "text:tab" => acc.text.push('\t'),
                "text:line-break" => acc.text.push('\n'),
                "text:number" => acc.number = Some(e.text()),
                "text:page-number" => {
                    if !acc.page_number {
                        acc.tabs_before_page = acc.text.matches('\t').count();
                    }
                    acc.page_number = true;
                    acc.add(&e.text(), props);
                }
                "text:note" => acc.footnotes.push(e.clone()),
                "draw:frame" | "draw:a" | "draw:g" | "draw:custom-shape" => {
                    acc.has_drawing = true;
                    let mut ps = Vec::new();
                    e.find_all("text:p", &mut ps);
                    acc.framed.extend(ps.into_iter().cloned());
                }
                "office:annotation" | "text:tracked-changes" | "text:bookmark" | "text:bookmark-start" | "text:bookmark-end" | "text:soft-page-break" | "text:change" | "text:change-start" | "text:change-end" => {}
                _ => walk_inline(e, scope, props, acc),
            },
        }
    }
}

struct BodyCtx<'a> {
    scope: Scope<'a>,
    outline: Vec<OutlineLevel>,
    outline_counters: Vec<u32>,
    paragraphs: Vec<Paragraph>,
    footnotes: Vec<Paragraph>,
    pending_break: bool,
    current_master: String,
    master_next: &'a HashMap<String, String>,
    master_index: HashMap<String, usize>,
    master_order: Vec<String>,
}

impl BodyCtx<'_> {
    fn master_idx(&mut self, name: &str) -> usize {
        if let Some(i) = self.master_index.get(name) {
            return *i;
        }
        let i = self.master_order.len();
        self.master_order.push(name.to_string());
        self.master_index.insert(name.to_string(), i);
        i
    }

    fn next_outline_number(&mut self, level: u8) -> Option<String> {
        let li = (level as usize).checked_sub(1)?;
        let lvl = self.outline.get(li)?.clone();
        if self.outline_counters.len() < 10 {
            self.outline_counters.resize(10, 0);
        }
        self.outline_counters[li] += 1;
        for c in self.outline_counters.iter_mut().skip(li + 1) {
            *c = 0;
        }
        if lvl.format.is_empty() {
            return None;
        }
        let first = (li + 1).saturating_sub(lvl.display.max(1));
        let parts: Vec<String> = (first..=li)
            .map(|i| {
                let v = self.outline_counters[i].max(1);
                let fmt = self.outline.get(i).map(|l| l.format.as_str()).unwrap_or("1");
                match fmt {
                    "A" => ((b'A' + ((v - 1) % 26) as u8) as char).to_string(),
                    "a" => ((b'a' + ((v - 1) % 26) as u8) as char).to_string(),
                    "I" => roman(v),
                    "i" => roman(v).to_lowercase(),
                    _ => v.to_string(),
                }
            })
            .collect();
        Some(format!("{}{}{}", lvl.prefix, parts.join("."), lvl.suffix))
    }

    fn paragraph(&mut self, e: &Element, in_table: bool, is_toc: bool) {
        self.paragraph_in(e, in_table, is_toc, false)
    }

    fn paragraph_in(&mut self, e: &Element, in_table: bool, is_toc: bool, in_list: bool) {
        let style = e.attr("text:style-name").unwrap_or("Standard");
        let props = self.scope.resolve(style);
        let master = self
            .scope
            .get(style)
            .and_then(|s| s.master_page.clone());
        let mut starts_new_page = false;
        if let Some(m) = master {
            self.current_master = m;
            starts_new_page = true;
        } else if props.break_before == Some(true) || self.pending_break {
            starts_new_page = true;
            if let Some(n) = self.master_next.get(&self.current_master) {
                self.current_master = n.clone();
            }
        }
        self.pending_break = props.break_after == Some(true);

        let mut acc = Acc::default();
        walk_inline(e, &self.scope, &props, &mut acc);

        let is_heading = e.name == "text:h";
        let outline_level = if is_heading {
            e.attr("text:outline-level").and_then(|v| v.parse::<u8>().ok()).or(props.outline).or(Some(1))
        } else {
            props.outline
        };
        let mut auto_number = acc.number.clone();
        if is_heading && auto_number.is_none() && e.attr("text:is-list-header") != Some("true") {
            if let Some(l) = outline_level {
                auto_number = self.next_outline_number(l);
            }
        }
        let text = acc.text.clone();
        let dominant = |m: &HashMap<String, usize>| m.iter().max_by_key(|(_, n)| **n).map(|(k, _)| k.clone());
        let font = dominant(&acc.font_chars).or(props.font.clone());
        let size = acc
            .size_chars
            .iter()
            .max_by_key(|(_, n)| **n)
            .map(|(k, _)| *k as f32 / 2.0)
            .or(props.size);
        let page_style = {
            let m = self.current_master.clone();
            self.master_idx(&m)
        };
        let para = Paragraph {
            number: self.paragraphs.len() + 1,
            text,
            style_name: self.scope.display_name(style),
            font,
            size_pt: size,
            bold: if acc.total > 0 { acc.bold_chars * 2 > acc.total } else { props.bold == Some(true) },
            caps: acc.total > 0 && acc.caps_chars * 2 > acc.total,
            line_spacing: props.line.unwrap_or(LineSpacing::Multiple(1.0)),
            align: props.align.unwrap_or_default(),
            indent_left_cm: props.ind_left.unwrap_or(0.0),
            indent_first_cm: props.ind_first.unwrap_or(0.0),
            space_before_pt: props.before.unwrap_or(0.0),
            space_after_pt: props.after.unwrap_or(0.0),
            outline_level,
            list_item: in_list && !is_heading,
            auto_number,
            in_table,
            has_drawing: acc.has_drawing,
            starts_new_page,
            is_toc,
            page_style,
        };
        self.paragraphs.push(para);

        for f in std::mem::take(&mut acc.framed) {
            self.paragraph(&f, in_table, is_toc);
        }
        for note in std::mem::take(&mut acc.footnotes) {
            if note.attr("text:note-class") == Some("endnote") {
                continue;
            }
            if let Some(body) = note.child("text:note-body") {
                let mut ps = Vec::new();
                body.find_all("text:p", &mut ps);
                for p in ps {
                    let st = p.attr("text:style-name").unwrap_or("Footnote");
                    let pr = self.scope.resolve(st);
                    let mut a = Acc::default();
                    walk_inline(p, &self.scope, &pr, &mut a);
                    if a.text.trim().is_empty() {
                        continue;
                    }
                    let size = a.size_chars.iter().max_by_key(|(_, n)| **n).map(|(k, _)| *k as f32 / 2.0).or(pr.size);
                    self.footnotes.push(Paragraph {
                        number: self.footnotes.len() + 1,
                        text: a.text,
                        style_name: self.scope.display_name(st),
                        font: pr.font.clone(),
                        size_pt: size,
                        line_spacing: pr.line.unwrap_or(LineSpacing::Multiple(1.0)),
                        align: pr.align.unwrap_or_default(),
                        ..Default::default()
                    });
                }
            }
        }
    }

    fn block(&mut self, el: &Element, in_table: bool, is_toc: bool) {
        self.block_in(el, in_table, is_toc, false)
    }

    fn block_in(&mut self, el: &Element, in_table: bool, is_toc: bool, in_list: bool) {
        for c in el.elements() {
            match c.name.as_str() {
                "text:p" | "text:h" => self.paragraph_in(c, in_table, is_toc, in_list),
                "text:list" => self.block_in(c, in_table, is_toc, true),
                "table:table" => self.block(c, true, is_toc),
                "text:table-of-content" | "text:illustration-index" | "text:table-index" | "text:object-index" | "text:user-index" | "text:alphabetical-index" | "text:bibliography" => {
                    if let Some(b) = c.child("text:index-body") {
                        for ic in b.elements() {
                            if ic.name == "text:index-title" {
                                self.block(ic, in_table, false);
                            } else if ic.name == "text:p" || ic.name == "text:h" {
                                self.paragraph(ic, in_table, true);
                            } else {
                                self.block(ic, in_table, true);
                            }
                        }
                    }
                }
                "text:tracked-changes" | "office:forms" | "text:sequence-decls" | "text:variable-decls" | "text:user-field-decls" | "table:table-columns" | "table:table-column" | "text:index-source" | "text:table-of-content-source" => {}
                _ => self.block_in(c, in_table, is_toc, in_list),
            }
        }
    }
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

fn read_part(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let mut f = zip.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

pub fn load(path: &std::path::Path) -> Result<Document, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("Não foi possível abrir o arquivo: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| "O arquivo não é um .odt válido (não é um pacote ZIP).".to_string())?;
    let content = xml::parse(&read_part(&mut zip, "content.xml").ok_or("content.xml não encontrado: o arquivo não parece ser um .odt.")?)?;
    let styles = read_part(&mut zip, "styles.xml").and_then(|s| xml::parse(&s).ok()).unwrap_or_default();

    let mut fonts = HashMap::new();
    read_fonts(&styles, &mut fonts);
    read_fonts(&content, &mut fonts);

    let mut common = HashMap::new();
    let office_styles = styles.child("office:styles");
    read_styles(office_styles, &mut common);
    let mut styles_auto = HashMap::new();
    read_styles(styles.child("office:automatic-styles"), &mut styles_auto);
    let mut content_auto = HashMap::new();
    read_styles(content.child("office:automatic-styles"), &mut content_auto);

    // Padrões do LibreOffice quando nada é definido.
    let mut default_para = Props {
        size: Some(12.0),
        line: Some(LineSpacing::Multiple(1.0)),
        ..Default::default()
    };
    if let Some(ds) = office_styles.and_then(|s| s.children_named("style:default-style").find(|d| d.attr("style:family") == Some("paragraph"))) {
        default_para.overlay(&parse_props(ds));
    }

    // Estrutura de tópicos (numeração dos títulos).
    let mut outline = Vec::new();
    if let Some(os) = office_styles.and_then(|s| s.child("text:outline-style")) {
        for l in os.children_named("text:outline-level-style") {
            outline.push(OutlineLevel {
                format: l.attr("style:num-format").unwrap_or("").to_string(),
                prefix: l.attr("style:num-prefix").unwrap_or("").to_string(),
                suffix: l.attr("style:num-suffix").unwrap_or("").to_string(),
                display: l.attr("text:display-levels").and_then(|v| v.parse().ok()).unwrap_or(1),
            });
        }
    }

    // Páginas-estilo (master pages).
    let mut masters: HashMap<String, &Element> = HashMap::new();
    let mut master_next: HashMap<String, String> = HashMap::new();
    let mut first_master = None;
    if let Some(ms) = styles.child("office:master-styles") {
        for m in ms.children_named("style:master-page") {
            if let Some(n) = m.attr("style:name") {
                if first_master.is_none() {
                    first_master = Some(n.to_string());
                }
                masters.insert(n.to_string(), m);
                if let Some(next) = m.attr("style:next-style-name").filter(|s| !s.is_empty()) {
                    master_next.insert(n.to_string(), next.to_string());
                }
            }
        }
    }
    let initial_master = if masters.contains_key("Standard") {
        "Standard".to_string()
    } else {
        first_master.unwrap_or_else(|| "Standard".into())
    };

    let body = content
        .child("office:body")
        .and_then(|b| b.child("office:text"))
        .ok_or("Documento sem corpo de texto (office:text).")?;

    let mut ctx = BodyCtx {
        scope: Scope {
            auto: &content_auto,
            common: &common,
            default_para: &default_para,
            fonts: &fonts,
        },
        outline,
        outline_counters: vec![0; 10],
        paragraphs: Vec::new(),
        footnotes: Vec::new(),
        pending_break: false,
        current_master: initial_master,
        master_next: &master_next,
        master_index: HashMap::new(),
        master_order: Vec::new(),
    };
    ctx.block(body, false, false);
    if let Some(first) = ctx.paragraphs.first_mut() {
        first.starts_new_page = true;
    }

    // Configuração de página e numeração para cada página-estilo usada.
    let header_scope = Scope {
        auto: &styles_auto,
        common: &common,
        default_para: &default_para,
        fonts: &fonts,
    };
    let mut layouts: HashMap<String, &Element> = HashMap::new();
    if let Some(a) = styles.child("office:automatic-styles") {
        for l in a.children_named("style:page-layout") {
            if let Some(n) = l.attr("style:name") {
                layouts.insert(n.to_string(), l);
            }
        }
    }

    let mut pages = Vec::new();
    let mut page_numbers = Vec::new();
    for (idx, mname) in ctx.master_order.clone().iter().enumerate() {
        let master = masters.get(mname).copied();
        let display = master
            .and_then(|m| m.attr("style:display-name"))
            .unwrap_or(mname)
            .replace("_20_", " ");
        let mut page = PageSetup {
            name: format!("Estilo de página \"{display}\""),
            width_cm: 21.0,
            height_cm: 29.7,
            ..Default::default()
        };
        let header_on = |tag: &str| {
            master
                .and_then(|m| m.child(tag))
                .filter(|h| h.attr("style:display") != Some("false"))
        };
        if let Some(layout) = master.and_then(|m| m.attr("style:page-layout-name")).and_then(|n| layouts.get(n)) {
            if let Some(pp) = layout.child("style:page-layout-properties") {
                let g = |k: &str| pp.attr(k).and_then(len_cm).unwrap_or(0.0);
                page.width_cm = pp.attr("fo:page-width").and_then(len_cm).unwrap_or(21.0);
                page.height_cm = pp.attr("fo:page-height").and_then(len_cm).unwrap_or(29.7);
                page.landscape = pp.attr("style:print-orientation") == Some("landscape");
                page.margin_top_cm = g("fo:margin-top");
                page.margin_bottom_cm = g("fo:margin-bottom");
                page.margin_left_cm = g("fo:margin-left");
                page.margin_right_cm = g("fo:margin-right");
            }
            // No ODF a margem da página vai até o cabeçalho; a área de texto começa
            // depois da altura do cabeçalho + espaçamento.
            let hf = |tag: &str| {
                layout
                    .child(tag)
                    .and_then(|h| h.child("style:header-footer-properties"))
                    .map(|p| {
                        let min_h = p.attr("fo:min-height").or(p.attr("svg:height")).and_then(len_cm).unwrap_or(0.0);
                        let sp = p.attr("fo:margin-bottom").or(p.attr("fo:margin-top")).and_then(len_cm).unwrap_or(0.0);
                        // Uma linha de 10–12 pt ocupa ~0,45 cm se a altura mínima for menor.
                        min_h.max(0.45) + sp
                    })
            };
            if header_on("style:header").is_some() {
                page.header_distance_cm = Some(page.margin_top_cm);
                if let Some(h) = hf("style:header-style") {
                    page.margin_top_cm += h;
                }
            }
            if header_on("style:footer").is_some() {
                if let Some(h) = hf("style:footer-style") {
                    page.margin_bottom_cm += h;
                }
            }
        }
        pages.push(page);

        for (tag, place, first_only) in [
            ("style:header", PageNumberPlace::Header, false),
            ("style:header-first", PageNumberPlace::Header, true),
            ("style:footer", PageNumberPlace::Footer, false),
            ("style:footer-first", PageNumberPlace::Footer, true),
        ] {
            let Some(h) = header_on(tag) else { continue };
            let mut ps = Vec::new();
            h.find_all("text:p", &mut ps);
            for p in ps {
                let st = p.attr("text:style-name").unwrap_or("Header");
                let props = header_scope.resolve(st);
                let mut acc = Acc::default();
                walk_inline(p, &header_scope, &props, &mut acc);
                if !acc.page_number {
                    continue;
                }
                let base = props.align.unwrap_or_default();
                let align = if base == Align::Left && acc.tabs_before_page >= 2 {
                    Align::Right
                } else if base == Align::Left && acc.tabs_before_page == 1 {
                    Align::Center
                } else {
                    base
                };
                let size = acc.size_chars.iter().max_by_key(|(_, n)| **n).map(|(k, _)| *k as f32 / 2.0).or(props.size);
                page_numbers.push(PageNumberField {
                    place,
                    align,
                    size_pt: size,
                    conditional: false,
                    page_style: idx,
                    first_page_only: first_only,
                });
            }
        }
    }

    let uses_heading_styles = ctx.paragraphs.iter().any(|p| p.outline_level.is_some() && !p.text.trim().is_empty());

    Ok(Document {
        kind: SourceKind::Odt,
        file_name: path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
        paragraphs: ctx.paragraphs,
        pages,
        page_numbers,
        footnotes: ctx.footnotes,
        uses_heading_styles,
    })
}
