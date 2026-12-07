//! Escolhe o leitor adequado conforme o tipo do arquivo.

use std::path::Path;

use crate::model::*;

pub const SUPPORTED: &[&str] = &["docx", "odt", "txt", "md"];

/// Lê um arquivo do disco e o interpreta (aplicativo desktop e modo linha de comando).
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn load(path: &Path) -> Result<Document, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Não foi possível abrir o arquivo: {e}"))?;
    let name = path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    load_bytes(&name, &bytes)
}

/// Interpreta o conteúdo de um arquivo já lido; `file_name` define o formato pela extensão.
pub fn load_bytes(file_name: &str, bytes: &[u8]) -> Result<Document, String> {
    let ext = Path::new(file_name)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    // Detecta pelo conteúdo quando a extensão não ajuda.
    let is_zip = bytes.starts_with(b"PK\x03\x04");

    match ext.as_str() {
        "docx" | "docm" | "dotx" => crate::docx::load(file_name, bytes),
        "odt" | "ott" => crate::odt::load(file_name, bytes),
        "doc" => Err("Arquivos .doc (Word 97-2003) não são suportados. Abra no Word ou LibreOffice e salve como .docx ou .odt.".into()),
        "pdf" => Err("PDF não preserva a estrutura do documento de forma confiável. Valide o arquivo original (.docx ou .odt).".into()),
        _ if is_zip => crate::docx::load(file_name, bytes).or_else(|_| crate::odt::load(file_name, bytes)),
        _ => load_text(file_name, bytes),
    }
}

fn load_text(file_name: &str, bytes: &[u8]) -> Result<Document, String> {
    let text = match String::from_utf8(bytes.to_vec()) {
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
        file_name: file_name.to_string(),
        paragraphs,
        pages: Vec::new(),
        page_numbers: Vec::new(),
        footnotes: Vec::new(),
        uses_heading_styles,
    })
}
