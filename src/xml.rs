//! Pequeno DOM XML construído sobre o `quick-xml`.
//!
//! Os arquivos .docx/.odt são pacotes ZIP com XML dentro; carregar cada parte
//! inteira em memória como árvore simplifica bastante a navegação.

use quick_xml::events::Event;
use quick_xml::Reader;

#[derive(Debug, Clone, Default)]
pub struct Element {
    /// Nome qualificado, por exemplo `w:p` ou `text:h`.
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone)]
pub enum Node {
    Element(Element),
    Text(String),
}

impl Element {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|c| match c {
            Node::Element(e) => Some(e),
            Node::Text(_) => None,
        })
    }

    pub fn child(&self, name: &str) -> Option<&Element> {
        self.elements().find(|e| e.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.elements().filter(move |e| e.name == name)
    }

    /// Busca em profundidade o primeiro descendente com o nome dado.
    pub fn find(&self, name: &str) -> Option<&Element> {
        for e in self.elements() {
            if e.name == name {
                return Some(e);
            }
            if let Some(f) = e.find(name) {
                return Some(f);
            }
        }
        None
    }

    /// Todos os descendentes com o nome dado (pré-ordem).
    pub fn find_all<'a>(&'a self, name: &str, out: &mut Vec<&'a Element>) {
        for e in self.elements() {
            if e.name == name {
                out.push(e);
            }
            e.find_all(name, out);
        }
    }

    /// Texto concatenado de todos os nós de texto descendentes.
    pub fn text(&self) -> String {
        let mut s = String::new();
        self.collect_text(&mut s);
        s
    }

    fn collect_text(&self, s: &mut String) {
        for c in &self.children {
            match c {
                Node::Text(t) => s.push_str(t),
                Node::Element(e) => e.collect_text(s),
            }
        }
    }
}

fn resolve_entity(name: &str) -> String {
    match name {
        "amp" => "&".into(),
        "lt" => "<".into(),
        "gt" => ">".into(),
        "quot" => "\"".into(),
        "apos" => "'".into(),
        _ => {
            let code = if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
                u32::from_str_radix(hex, 16).ok()
            } else if let Some(dec) = name.strip_prefix('#') {
                dec.parse().ok()
            } else {
                None
            };
            code.and_then(char::from_u32)
                .map(|c| c.to_string())
                .unwrap_or_default()
        }
    }
}

/// Converte um documento XML em árvore. Retorna o elemento raiz.
pub fn parse(xml: &str) -> Result<Element, String> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<Element> = vec![Element {
        name: "#document".into(),
        ..Default::default()
    }];

    let start_elem = |e: &quick_xml::events::BytesStart| -> Element {
        let name = e.name().as_ref().to_string();
        let attrs = e
            .attributes()
            .flatten()
            .map(|a| {
                let k = a.key.as_ref().to_string();
                #[allow(deprecated)]
                let v = a
                    .unescape_value()
                    .map(|v| v.into_owned())
                    .unwrap_or_else(|_| a.value.to_string());
                (k, v)
            })
            .collect();
        Element {
            name,
            attrs,
            children: Vec::new(),
        }
    };

    fn push_text(stack: &mut [Element], t: String) {
        if t.is_empty() {
            return;
        }
        let top = stack.last_mut().unwrap();
        if let Some(Node::Text(prev)) = top.children.last_mut() {
            prev.push_str(&t);
        } else {
            top.children.push(Node::Text(t));
        }
    }

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => stack.push(start_elem(&e)),
            Ok(Event::Empty(e)) => {
                let el = start_elem(&e);
                stack.last_mut().unwrap().children.push(Node::Element(el));
            }
            Ok(Event::End(_)) => {
                if stack.len() > 1 {
                    let el = stack.pop().unwrap();
                    stack.last_mut().unwrap().children.push(Node::Element(el));
                }
            }
            Ok(Event::Text(t)) => push_text(&mut stack, t.xml10_content().into_owned()),
            Ok(Event::CData(t)) => push_text(
                &mut stack,
                t.into_inner().to_string(),
            ),
            Ok(Event::GeneralRef(r)) => {
                let name = r.xml10_content().into_owned();
                push_text(&mut stack, resolve_entity(&name));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => {
                return Err(format!(
                    "XML inválido na posição {}: {e}",
                    reader.error_position()
                ))
            }
        }
    }
    while stack.len() > 1 {
        let el = stack.pop().unwrap();
        stack.last_mut().unwrap().children.push(Node::Element(el));
    }
    let doc = stack.pop().unwrap();
    doc.elements()
        .next()
        .cloned()
        .ok_or_else(|| "documento XML vazio".to_string())
}
