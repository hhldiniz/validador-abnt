//! Testes com os documentos de `exemplos/` (gere-os com `python3 exemplos/gerar_exemplos.py`).

use std::path::Path;

use crate::rules::{self, Report, Severity};

fn report(name: &str) -> Report {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("exemplos").join(name);
    let doc = crate::loader::load(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    rules::analyze(&doc)
}

fn has(r: &Report, sev: Severity, title: &str) -> bool {
    r.findings.iter().any(|f| f.severity == sev && f.title == title)
}

#[test]
fn documentos_conformes_nao_tem_erros_nem_avisos() {
    for f in ["tcc_conforme.docx", "tcc_conforme.odt", "tcc_conforme.txt"] {
        let r = report(f);
        let problems: Vec<_> = r
            .findings
            .iter()
            .filter(|x| matches!(x.severity, Severity::Erro | Severity::Aviso))
            .map(|x| x.title.clone())
            .collect();
        assert!(problems.is_empty(), "{f}: {problems:?}");
    }
}

#[test]
fn documento_com_erros_e_detectado() {
    let r = report("tcc_com_erros.docx");
    for t in [
        "Elementos obrigatórios",
        "Ordem dos elementos",
        "Papel A4",
        "Margens",
        "Fonte tamanho 12 no texto",
        "Espaçamento entre linhas de 1,5",
        "Grafia do indicativo numérico",
        "Títulos sem indicativo centralizados",
        "Títulos numerados à esquerda",
        "Numeração progressiva sequencial",
        "Resumo: extensão",
        "Resumo: parágrafo único",
        "Resumo: palavras-chave",
        "Elementos pré-textuais fora do sumário",
        "Citações com mais de três linhas",
        "Alinhamento à esquerda",
        "Espaçamento simples",
        "Ordem alfabética",
        "Documentos on-line",
        "Identificação acima da ilustração",
        "Fonte das ilustrações",
        "Posição: canto superior",
        "Pré-textuais sem número visível",
    ] {
        assert!(has(&r, Severity::Erro, t), "erro esperado não encontrado: {t}");
    }
    for t in ["Seções primárias em nova página", "Página nas citações diretas", "Grafia de \"et al.\"", "Padronização das chamadas autor-data", "Sobrenome em maiúsculas"] {
        assert!(has(&r, Severity::Aviso, t), "aviso esperado não encontrado: {t}");
    }
}

#[test]
fn normalizacao_de_texto() {
    assert_eq!(rules::fold("  Referências   Bibliográficas "), "REFERENCIAS BIBLIOGRAFICAS");
    assert_eq!(rules::fold("Sumário"), "SUMARIO");
}
