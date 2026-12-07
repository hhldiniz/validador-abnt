//! Escolhe o leitor adequado conforme o tipo do arquivo.

use std::io::Read;
use std::path::Path;

use crate::model::*;

pub const SUPPORTED: &[&str] = &["docx", "odt", "txt", "md"];

pub fn load(path: &Path) -> Result<Document, String> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    // Detecta pelo conteúdo quando a extensão não ajuda.
    let mut magic = [0u8; 4];
    let is_zip = std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut magic))
        .map(|_| &magic == b"PK\x03\x04")
        .unwrap_or(false);

    match ext.as_str() {
        "docx" | "docm" | "dotx" => crate::docx::load(path),
        "odt" | "ott" => crate::odt::load(path),
        "doc" => Err("Arquivos .doc (Word 97-2003) não são suportados. Abra no Word ou LibreOffice e salve como .docx ou .odt.".into()),
        "pdf" => Err("PDF não preserva a estrutura do documento de forma confiável. Valide o arquivo original (.docx ou .odt).".into()),
        _ if is_zip => crate::docx::load(path).or_else(|_| crate::odt::load(path)),
        _ => load_text(path),
    }
}

fn load_text(path: &Path) -> Result<Document, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Não foi possível abrir o arquivo: {e}"))?;
    let text = match String::from_utf8(bytes) {
        Ok(s) => s,
        // Arquivos antigos do Windows costumam estar em Latin-1/Windows-1252.
        Err(e) => e.into_bytes().iter().map(|&b| b as char).collect(),
    };
    let text = text.trim_start_matches('\u{feff}');
    let mut paragraphs = Vec::new();
    let mut new_page = true;
    for line in text.lines() {
        if line.contains('\u{c}') {
            // Caractere de quebra de página (form feed).
            new_page = true;
        }
        let mut t = line.replace('\u{c}', "");
        let mut outline_level = None;
        // Títulos em Markdown: "# Título".
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if hashes > 0 && hashes <= 6 && t.chars().nth(hashes) == Some(' ') {
            outline_level = Some(hashes as u8);
            t = t[hashes..].trim().to_string();
        }
        paragraphs.push(Paragraph {
            number: paragraphs.len() + 1,
            text: t,
            outline_level,
            starts_new_page: std::mem::take(&mut new_page),
            ..Default::default()
        });
    }
    let uses_heading_styles = paragraphs.iter().any(|p| p.outline_level.is_some());
    Ok(Document {
        kind: SourceKind::PlainText,
        file_name: path
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default(),
        paragraphs,
        pages: Vec::new(),
        page_numbers: Vec::new(),
        footnotes: Vec::new(),
        uses_heading_styles,
    })
}
