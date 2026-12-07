#!/usr/bin/env python3
"""Gera documentos de exemplo para testar o validador (só biblioteca padrão).

    python3 exemplos/gerar_exemplos.py

Cria, na pasta exemplos/:
  tcc_conforme.docx    — TCC que segue as normas
  tcc_com_erros.docx   — TCC com vários problemas de propósito
  tcc_conforme.odt     — versão OpenDocument do TCC conforme
  tcc_conforme.txt     — versão texto puro
"""
import os
import zipfile
from xml.sax.saxutils import escape

OUT = os.path.dirname(os.path.abspath(__file__))
CM = 567  # twips por cm

LOREM = (
    "A pesquisa analisa a aplicação de tecnologias digitais no ensino superior e discute como "
    "ferramentas de apoio podem favorecer a aprendizagem ativa dos estudantes em diferentes contextos "
    "institucionais, considerando a infraestrutura disponível, a formação docente e as políticas de avaliação. "
)
RESUMO = (
    "Este trabalho investiga o uso de tecnologias digitais no ensino superior brasileiro, com foco nas práticas "
    "de aprendizagem ativa adotadas por docentes de cursos de graduação. O objetivo geral é compreender de que modo "
    "essas ferramentas influenciam o engajamento dos estudantes e os resultados de aprendizagem. A pesquisa adota "
    "abordagem qualitativa, com revisão bibliográfica e estudo de caso realizado em uma instituição pública, por meio "
    "de entrevistas semiestruturadas com professores e questionários aplicados a alunos. Os dados foram analisados "
    "pela técnica de análise de conteúdo, o que permitiu identificar categorias relacionadas à infraestrutura, à "
    "formação docente e à cultura institucional. Os resultados indicam que o uso planejado das tecnologias amplia a "
    "participação dos estudantes, mas depende de apoio institucional contínuo e de formação pedagógica específica. "
    "Conclui-se que a adoção de tecnologias digitais deve estar articulada a um projeto pedagógico claro, a políticas "
    "de capacitação e a mecanismos de avaliação que considerem a diversidade dos contextos de ensino e as condições "
    "concretas de trabalho docente nas universidades."
)
ABSTRACT = (
    "This study investigates the use of digital technologies in Brazilian higher education, focusing on active "
    "learning practices adopted by undergraduate teachers. The main objective is to understand how these tools "
    "influence student engagement and learning outcomes. The research adopts a qualitative approach, with a literature "
    "review and a case study carried out in a public institution, through semi-structured interviews with teachers and "
    "questionnaires applied to students. Data were analyzed using content analysis, which made it possible to identify "
    "categories related to infrastructure, teacher training and institutional culture. The results indicate that the "
    "planned use of technologies increases student participation, but depends on continuous institutional support and "
    "specific pedagogical training. It is concluded that the adoption of digital technologies must be linked to a clear "
    "pedagogical project, to training policies and to evaluation mechanisms that consider the diversity of teaching "
    "contexts and the concrete working conditions of teachers in Brazilian public universities."
)
LONG_QUOTE = (
    "As tecnologias digitais, quando incorporadas de maneira planejada ao trabalho pedagógico, deixam de ser meros "
    "recursos acessórios e passam a reconfigurar as relações entre professores, estudantes e conhecimento, exigindo "
    "novas formas de organizar o tempo, o espaço e a avaliação das aprendizagens em todos os níveis de ensino "
    "(Souza; Pereira, 2019, p. 33)."
)

# ---------------------------------------------------------------------------
# DOCX
# ---------------------------------------------------------------------------


def run(text, size=None, bold=False, font=None):
    rpr = ""
    if font:
        rpr += f'<w:rFonts w:ascii="{font}" w:hAnsi="{font}"/>'
    if bold:
        rpr += "<w:b/>"
    if size:
        rpr += f'<w:sz w:val="{int(size * 2)}"/>'
    rpr = f"<w:rPr>{rpr}</w:rPr>" if rpr else ""
    parts = text.split("\t")
    inner = "<w:tab/>".join(f'<w:t xml:space="preserve">{escape(p)}</w:t>' for p in parts)
    return f"<w:r>{rpr}{inner}</w:r>"


def para(text="", style=None, jc=None, size=None, bold=False, font=None, line=None, ind_left=None,
         first=None, before=None, after=None, page_break=False, sect=None, drawing=False, extra_runs=""):
    ppr = ""
    if style:
        ppr += f'<w:pStyle w:val="{style}"/>'
    if page_break:
        ppr += "<w:pageBreakBefore/>"
    sp = ""
    if before is not None:
        sp += f' w:before="{int(before * 20)}"'
    if after is not None:
        sp += f' w:after="{int(after * 20)}"'
    if line is not None:
        sp += f' w:line="{int(line * 240)}" w:lineRule="auto"'
    if sp:
        ppr += f"<w:spacing{sp}/>"
    ind = ""
    if ind_left is not None:
        ind += f' w:left="{int(ind_left * CM)}"'
    if first is not None:
        ind += f' w:firstLine="{int(first * CM)}"'
    if ind:
        ppr += f"<w:ind{ind}/>"
    if jc:
        ppr += f'<w:jc w:val="{jc}"/>'
    if sect:
        ppr += sect
    body = run(text, size, bold, font) if text else ""
    if drawing:
        body += ('<w:r><w:drawing><wp:inline xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing">'
                 '<wp:extent cx="3000000" cy="2000000"/><wp:docPr id="1" name="Imagem 1"/></wp:inline></w:drawing></w:r>')
    body += extra_runs
    return f"<w:p><w:pPr>{ppr}</w:pPr>{body}</w:p>"


def sect_pr(paper=(21.0, 29.7), margins=(3, 2, 2, 3), header_rid=None, footer_rid=None, header_dist=2.0, kind="nextPage"):
    top, right, bottom, left = margins
    refs = ""
    if header_rid:
        refs += f'<w:headerReference w:type="default" r:id="{header_rid}"/>'
    if footer_rid:
        refs += f'<w:footerReference w:type="default" r:id="{footer_rid}"/>'
    return (f'<w:sectPr>{refs}<w:type w:val="{kind}"/><w:pgSz w:w="{int(paper[0] * CM)}" w:h="{int(paper[1] * CM)}"/>'
            f'<w:pgMar w:top="{int(top * CM)}" w:right="{int(right * CM)}" w:bottom="{int(bottom * CM)}" '
            f'w:left="{int(left * CM)}" w:header="{int(header_dist * CM)}" w:footer="{int(1.25 * CM)}" w:gutter="0"/></w:sectPr>')


NS = ('xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" '
      'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"')


def styles_xml(font="Times New Roman", size=12, line=1.5, jc="both", first=1.25):
    def style(sid, name, ppr="", rpr="", based="Normal", outline=None):
        o = f'<w:outlineLvl w:val="{outline}"/>' if outline is not None else ""
        b = f'<w:basedOn w:val="{based}"/>' if based else ""
        return (f'<w:style w:type="paragraph" w:styleId="{sid}"><w:name w:val="{name}"/>{b}'
                f"<w:pPr>{ppr}{o}</w:pPr><w:rPr>{rpr}</w:rPr></w:style>")

    return f"""<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles {NS}>
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}"/><w:sz w:val="{size * 2}"/></w:rPr></w:rPrDefault>
<w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/>
<w:pPr><w:spacing w:line="{int(line * 240)}" w:lineRule="auto"/><w:ind w:firstLine="{int(first * CM)}"/><w:jc w:val="{jc}"/></w:pPr></w:style>
{style("Heading1", "heading 1", '<w:keepNext/><w:spacing w:before="0" w:after="360"/><w:ind w:firstLine="0"/><w:jc w:val="left"/>', "<w:b/><w:caps/>", outline=0)}
{style("Heading2", "heading 2", '<w:keepNext/><w:spacing w:before="360" w:after="360"/><w:ind w:firstLine="0"/><w:jc w:val="left"/>', "<w:b/>", outline=1)}
{style("TituloSemNumero", "Titulo sem numero", '<w:spacing w:after="360"/><w:ind w:firstLine="0"/><w:jc w:val="center"/>', "<w:b/>")}
{style("Centro", "Centro", '<w:ind w:firstLine="0"/><w:jc w:val="center"/>')}
{style("Natureza", "Natureza", f'<w:spacing w:line="240" w:lineRule="auto"/><w:ind w:left="{8 * CM}" w:firstLine="0"/><w:jc w:val="both"/>')}
{style("Citacao", "Citacao longa", f'<w:spacing w:line="240" w:lineRule="auto" w:after="360"/><w:ind w:left="{4 * CM}" w:firstLine="0"/><w:jc w:val="both"/>', '<w:sz w:val="20"/>')}
{style("Legenda", "Legenda", '<w:spacing w:line="240" w:lineRule="auto"/><w:ind w:firstLine="0"/><w:jc w:val="center"/>', '<w:sz w:val="20"/>')}
{style("Referencia", "Referencia", '<w:spacing w:line="240" w:lineRule="auto" w:after="240"/><w:ind w:firstLine="0"/><w:jc w:val="left"/>')}
{style("Sumario1", "toc 1", '<w:tabs><w:tab w:val="right" w:leader="dot" w:pos="9071"/></w:tabs><w:ind w:firstLine="0"/><w:jc w:val="left"/>')}
{style("Cabecalho", "header", '<w:ind w:firstLine="0"/><w:jc w:val="right"/>', '<w:sz w:val="20"/>')}
{style("TextoNota", "footnote text", '<w:spacing w:line="240" w:lineRule="auto"/><w:ind w:firstLine="0"/>', '<w:sz w:val="20"/>')}
</w:styles>"""


def page_field(align_style="Cabecalho", size=10):
    return (f'<w:p><w:pPr><w:pStyle w:val="{align_style}"/></w:pPr>'
            f'<w:r><w:rPr><w:sz w:val="{size * 2}"/></w:rPr><w:fldChar w:fldCharType="begin"/></w:r>'
            f'<w:r><w:rPr><w:sz w:val="{size * 2}"/></w:rPr><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>'
            f'<w:r><w:rPr><w:sz w:val="{size * 2}"/></w:rPr><w:fldChar w:fldCharType="separate"/></w:r>'
            f'<w:r><w:rPr><w:sz w:val="{size * 2}"/></w:rPr><w:t>9</w:t></w:r>'
            f'<w:r><w:rPr><w:sz w:val="{size * 2}"/></w:rPr><w:fldChar w:fldCharType="end"/></w:r></w:p>')


def write_docx(path, body, styles, header=None, footer=None, footnotes=None):
    ct = ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
          '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
          '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
          '<Default Extension="xml" ContentType="application/xml"/>'
          '<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>'
          '<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>'
          '<Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/>'
          '<Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/>'
          '<Override PartName="/word/footnotes.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml"/>'
          '</Types>')
    rels = ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
            '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
            '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>'
            '</Relationships>')
    doc_rels = ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
                '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
                '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>'
                '<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/>'
                '<Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/>'
                '<Relationship Id="rId4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes" Target="footnotes.xml"/>'
                '</Relationships>')
    document = f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NS}><w:body>{body}</w:body></w:document>'
    hf = lambda tag, content: f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:{tag} {NS}>{content or "<w:p/>"}</w:{tag}>'
    fn = (f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:footnotes {NS}>'
          '<w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>'
          f'{footnotes or ""}</w:footnotes>')
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml", ct)
        z.writestr("_rels/.rels", rels)
        z.writestr("word/_rels/document.xml.rels", doc_rels)
        z.writestr("word/document.xml", document)
        z.writestr("word/styles.xml", styles)
        z.writestr("word/header1.xml", hf("hdr", header))
        z.writestr("word/footer1.xml", hf("ftr", footer))
        z.writestr("word/footnotes.xml", fn)


def footnote_ref(i):
    return f'<w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:footnoteReference w:id="{i}"/></w:r>'


def build_conforme():
    P = []
    # Capa
    for t in ["UNIVERSIDADE FEDERAL DE EXEMPLO", "CURSO DE PEDAGOGIA", "", "MARIA DA SILVA", "", "",
              "TECNOLOGIAS DIGITAIS E APRENDIZAGEM ATIVA NO ENSINO SUPERIOR", "", "", "Belo Horizonte", "2026"]:
        P.append(para(t, style="Centro", bold=bool(t) and t.isupper()))
    # Folha de rosto
    P.append(para("MARIA DA SILVA", style="Centro", page_break=True))
    P.append(para("TECNOLOGIAS DIGITAIS E APRENDIZAGEM ATIVA NO ENSINO SUPERIOR", style="Centro", bold=True))
    P.append(para(""))
    P.append(para("Trabalho de Conclusão de Curso apresentado ao Curso de Pedagogia da Universidade Federal de Exemplo, "
                  "como requisito parcial para obtenção do grau de Licenciada em Pedagogia.", style="Natureza"))
    P.append(para("Orientador: Prof. Dr. João Souza", style="Natureza"))
    P.append(para("Belo Horizonte", style="Centro"))
    P.append(para("2026", style="Centro"))
    # Folha de aprovação
    P.append(para("MARIA DA SILVA", style="Centro", page_break=True))
    P.append(para("Trabalho de Conclusão de Curso apresentado como requisito parcial para obtenção do grau de Licenciada em Pedagogia.", style="Natureza"))
    P.append(para("Aprovado em: 10 de dezembro de 2026.", style="Centro"))
    P.append(para("BANCA EXAMINADORA", style="Centro", bold=True))
    P.append(para("Prof. Dr. João Souza — Orientador", style="Centro"))
    # Agradecimentos
    P.append(para("AGRADECIMENTOS", style="TituloSemNumero", page_break=True))
    P.append(para("Agradeço à minha família e aos professores do curso pelo apoio durante toda a graduação."))
    # Resumo
    P.append(para("RESUMO", style="TituloSemNumero", page_break=True))
    P.append(para(RESUMO, first=0))
    P.append(para(""))
    P.append(para("Palavras-chave: tecnologias digitais; aprendizagem ativa; ensino superior.", first=0))
    P.append(para("ABSTRACT", style="TituloSemNumero", page_break=True))
    P.append(para(ABSTRACT, first=0))
    P.append(para(""))
    P.append(para("Keywords: digital technologies; active learning; higher education.", first=0))
    # Sumário (último pré-textual) — termina a seção sem numeração de página
    P.append(para("SUMÁRIO", style="TituloSemNumero", page_break=True))
    for t in ["1 INTRODUÇÃO\t9", "2 REFERENCIAL TEÓRICO\t11", "2.1 Aprendizagem ativa\t12", "3 CONCLUSÃO\t14", "REFERÊNCIAS\t15"]:
        P.append(para(t, style="Sumario1"))
    P.append(para("", sect=sect_pr()))
    # Texto
    P.append(para("1 INTRODUÇÃO", style="Heading1"))
    P.append(para("Segundo Silva (2020, p. 15), " + LOREM + "Essa discussão é retomada por outros autores (Souza; Pereira, 2019)."))
    P.append(para(LOREM + "Como afirma a autora, “a tecnologia só transforma a sala de aula quando muda a forma de ensinar” (Silva, 2020, p. 20).",
                  extra_runs=footnote_ref(1)))
    P.append(para("2 REFERENCIAL TEÓRICO", style="Heading1", page_break=True))
    P.append(para(LOREM + "A Figura 1 resume o modelo adotado na pesquisa (Moran, 2018)."))
    P.append(para("2.1 Aprendizagem ativa", style="Heading2"))
    P.append(para(LOREM + "Sobre esse ponto, os autores destacam:"))
    P.append(para(LONG_QUOTE, style="Citacao"))
    P.append(para("Figura 1 – Modelo de integração das tecnologias", style="Legenda"))
    P.append(para("", style="Legenda", drawing=True))
    P.append(para("Fonte: elaborada pela autora (2026).", style="Legenda"))
    P.append(para(LOREM))
    P.append(para("3 CONCLUSÃO", style="Heading1", page_break=True))
    P.append(para(LOREM + LOREM))
    P.append(para("REFERÊNCIAS", style="TituloSemNumero", page_break=True))
    for r in [
        "MORAN, José. Metodologias ativas para uma aprendizagem mais profunda. In: BACICH, Lilian; MORAN, José (org.). Metodologias ativas para uma educação inovadora. Porto Alegre: Penso, 2018. p. 1-25.",
        "SILVA, Ana Maria. Tecnologia e ensino: desafios contemporâneos. São Paulo: Cortez, 2020.",
        "SOUZA, Carlos; PEREIRA, Beatriz. Educação e cultura digital. Revista Brasileira de Educação, Rio de Janeiro, v. 24, p. 1-20, 2019. Disponível em: https://exemplo.org/artigo. Acesso em: 10 mar. 2024.",
    ]:
        P.append(para(r, style="Referencia"))
    body = "".join(P) + sect_pr(header_rid="rId2")
    notes = ('<w:footnote w:id="1"><w:p><w:pPr><w:pStyle w:val="TextoNota"/></w:pPr>'
             + run("Nota explicativa sobre a coleta de dados.") + "</w:p></w:footnote>")
    write_docx(os.path.join(OUT, "tcc_conforme.docx"), body, styles_xml(), header=page_field(), footnotes=notes)
    return P


def build_com_erros():
    P = []
    for t in ["FACULDADE EXEMPLO", "JOÃO PEREIRA", "UM TÍTULO QUALQUER", "Recife"]:  # capa sem ano
        P.append(para(t, style="Centro"))
    P.append(para("JOÃO PEREIRA", style="Centro", page_break=True))
    P.append(para("Monografia apresentada como requisito para obtenção do título de Bacharel em Administração.", first=0))  # sem recuo de 8 cm
    P.append(para("RESUMO", style="TituloSemNumero", page_break=True, jc="left"))
    P.append(para("Este resumo é curto demais e está dividido em dois parágrafos, o que contraria a norma de resumos acadêmicos. "
                  "Ele também não tem o tamanho mínimo exigido."))
    P.append(para("Segundo parágrafo do resumo com poucas palavras para testar a regra de parágrafo único."))
    P.append(para("Palavras-chave: Gestão, Pessoas, Liderança", first=0))
    P.append(para("SUMÁRIO", style="TituloSemNumero", page_break=True))
    for t in ["RESUMO\t3", "1. INTRODUÇÃO\t5", "2 DESENVOLVIMENTO\t6", "4 CONCLUSÃO\t9"]:
        P.append(para(t, style="Sumario1"))
    P.append(para("AGRADECIMENTOS", style="TituloSemNumero", page_break=True))  # depois do sumário
    P.append(para("Agradeço a todos."))
    P.append(para("1. INTRODUÇÃO", style="Heading1", jc="center", page_break=True))
    P.append(para("De acordo com (SILVA, 2020) " + LOREM + "Outros autores divergem (Souza, 2019). "
                  "Como diz o autor, “a gestão de pessoas é o centro estratégico de qualquer organização moderna” (OLIVEIRA, 2018).",
                  size=11, font="Calibri", line=1.15, jc="left", first=0))
    P.append(para(LOREM + "Barros et al (2021) e Lima (2017) também discutem o tema.", size=11, font="Calibri", line=1.15, jc="left", first=0))
    P.append(para("2 DESENVOLVIMENTO", style="Heading1"))  # sem quebra de página
    P.append(para("2.1 Gestão", style="Heading2"))
    P.append(para(LOREM, line=1.0))
    P.append(para("", drawing=True))
    P.append(para("Figura 1: Organograma da empresa", style="Legenda"))  # abaixo da imagem, sem fonte, com dois-pontos
    P.append(para(LONG_QUOTE, style="Citacao", ind_left=3, line=1.5, size=12))
    P.append(para("4 CONCLUSÃO", style="Heading1", page_break=True))  # salto 2 -> 4
    P.append(para(LOREM))
    P.append(para("REFERÊNCIAS BIBLIOGRÁFICAS", style="TituloSemNumero", page_break=True))
    for r in [
        "Souza, Carlos. Gestão moderna. São Paulo: Atlas, 2019",
        "SILVA, Ana. Liderança. Disponível em: https://exemplo.org/lideranca.",
        "OLIVEIRA, Paulo. Pessoas e organizações. Rio de Janeiro: LTC, 2018.",
    ]:
        P.append(para(r, style="Referencia", jc="both", line=1.5, after=0))
    body = "".join(P) + sect_pr(paper=(21.59, 27.94), margins=(2.5, 2.5, 2.5, 2.5), footer_rid="rId3", header_dist=1.25)
    footer = page_field(align_style="Centro", size=12)
    write_docx(os.path.join(OUT, "tcc_com_erros.docx"), body, styles_xml(font="Calibri", size=11, line=1.15, jc="left", first=0), footer=footer)


# ---------------------------------------------------------------------------
# ODT
# ---------------------------------------------------------------------------

ODT_NS = ('xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" '
          'xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" '
          'xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" '
          'xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" '
          'xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" '
          'xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" '
          'xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" '
          'xmlns:xlink="http://www.w3.org/1999/xlink" office:version="1.3"')


def build_odt():
    def p(text, style="Corpo"):
        return f'<text:p text:style-name="{style}">{escape(text)}</text:p>'

    def h(text, level=1, style="Titulo1"):
        return f'<text:h text:style-name="{style}" text:outline-level="{level}">{escape(text)}</text:h>'

    B = []
    for t in ["UNIVERSIDADE FEDERAL DE EXEMPLO", "MARIA DA SILVA", "TECNOLOGIAS DIGITAIS NO ENSINO SUPERIOR", "Belo Horizonte", "2026"]:
        B.append(p(t, "Centro"))
    B.append(p("MARIA DA SILVA", "CentroQuebra"))
    B.append(p("Trabalho de Conclusão de Curso apresentado ao Curso de Pedagogia como requisito parcial para obtenção do grau de Licenciada em Pedagogia.", "Natureza"))
    B.append(p("2026", "Centro"))
    B.append(p("MARIA DA SILVA", "CentroQuebra"))
    B.append(p("Aprovado em: 10 de dezembro de 2026. BANCA EXAMINADORA", "Centro"))
    B.append(p("RESUMO", "TituloSemNumero"))
    B.append(p(RESUMO, "CorpoSemRecuo"))
    B.append(p("Palavras-chave: tecnologias digitais; aprendizagem ativa; ensino superior.", "CorpoSemRecuo"))
    B.append(p("ABSTRACT", "TituloSemNumero"))
    B.append(p(ABSTRACT, "CorpoSemRecuo"))
    B.append(p("Keywords: digital technologies; active learning; higher education.", "CorpoSemRecuo"))
    B.append(p("SUMÁRIO", "TituloSemNumero"))
    for t in ["1 INTRODUÇÃO\t9", "2 DESENVOLVIMENTO\t10", "3 CONCLUSÃO\t11", "REFERÊNCIAS\t12"]:
        B.append(p(t, "Sumario").replace("\t", "<text:tab/>"))
    B.append(h("INTRODUÇÃO", style="Titulo1Textual"))
    B.append(p("Segundo Silva (2020, p. 15), " + LOREM))
    B.append(h("DESENVOLVIMENTO"))
    B.append(p(LOREM + "(Silva, 2020)."))
    B.append(p(LONG_QUOTE.replace("(Souza; Pereira, 2019, p. 33)", "(Silva, 2020, p. 33)"), "Citacao"))
    B.append(h("CONCLUSÃO"))
    B.append(p(LOREM))
    B.append(p("REFERÊNCIAS", "TituloSemNumeroQuebra"))
    B.append(p("SILVA, Ana Maria. Tecnologia e ensino: desafios contemporâneos. São Paulo: Cortez, 2020.", "Referencia"))

    content = f"""<?xml version="1.0" encoding="UTF-8"?>
<office:document-content {ODT_NS}>
<office:automatic-styles>
<style:style style:name="Titulo1Textual" style:family="paragraph" style:parent-style-name="Titulo1" style:master-page-name="Textual"/>
</office:automatic-styles>
<office:body><office:text>{''.join(B)}</office:text></office:body></office:document-content>"""

    def st(name, parent="Standard", pp="", tp="", extra=""):
        return (f'<style:style style:name="{name}" style:family="paragraph" style:parent-style-name="{parent}" {extra}>'
                f'<style:paragraph-properties {pp}/><style:text-properties {tp}/></style:style>')

    styles = f"""<?xml version="1.0" encoding="UTF-8"?>
<office:document-styles {ODT_NS}>
<office:font-face-decls><style:font-face style:name="Times New Roman" svg:font-family="'Times New Roman'"/></office:font-face-decls>
<office:styles>
<style:default-style style:family="paragraph"><style:paragraph-properties fo:line-height="100%"/><style:text-properties style:font-name="Times New Roman" fo:font-size="12pt"/></style:default-style>
<style:style style:name="Standard" style:family="paragraph"/>
{st("Corpo", pp='fo:line-height="150%" fo:text-align="justify" fo:text-indent="1.25cm"')}
{st("CorpoSemRecuo", "Corpo", pp='fo:text-indent="0cm"')}
{st("Centro", pp='fo:text-align="center"')}
{st("CentroQuebra", "Centro", pp='fo:break-before="page"')}
{st("Natureza", pp='fo:margin-left="8cm" fo:text-align="justify"')}
{st("TituloSemNumero", pp='fo:text-align="center" fo:break-before="page" fo:margin-bottom="0.6cm"', tp='fo:font-weight="bold"')}
{st("TituloSemNumeroQuebra", "TituloSemNumero")}
{st("Titulo1", pp='fo:text-align="start" fo:break-before="page" fo:margin-bottom="0.6cm"', tp='fo:font-weight="bold" fo:text-transform="uppercase"', extra='style:default-outline-level="1"')}
{st("Sumario", pp='fo:text-align="start"')}
{st("Citacao", pp='fo:margin-left="4cm" fo:text-align="justify" fo:margin-bottom="0.6cm"', tp='fo:font-size="10pt"')}
{st("Referencia", pp='fo:text-align="start" fo:margin-bottom="0.42cm"')}
{st("Header", pp='fo:text-align="end"', tp='fo:font-size="10pt"')}
<text:outline-style style:name="Outline">
<text:outline-level-style text:level="1" style:num-format="1"/>
<text:outline-level-style text:level="2" style:num-format="1" text:display-levels="2"/>
</text:outline-style>
</office:styles>
<office:automatic-styles>
<style:page-layout style:name="pm1"><style:page-layout-properties fo:page-width="21.001cm" fo:page-height="29.7cm" fo:margin-top="3cm" fo:margin-bottom="2cm" fo:margin-left="3cm" fo:margin-right="2cm"/></style:page-layout>
<style:page-layout style:name="pm2"><style:page-layout-properties fo:page-width="21.001cm" fo:page-height="29.7cm" fo:margin-top="2cm" fo:margin-bottom="2cm" fo:margin-left="3cm" fo:margin-right="2cm"/>
<style:header-style><style:header-footer-properties fo:min-height="0.5cm" fo:margin-bottom="0.5cm"/></style:header-style></style:page-layout>
</office:automatic-styles>
<office:master-styles>
<style:master-page style:name="Standard" style:page-layout-name="pm1"/>
<style:master-page style:name="Textual" style:page-layout-name="pm2"><style:header><text:p text:style-name="Header"><text:page-number text:select-page="current">9</text:page-number></text:p></style:header></style:master-page>
</office:master-styles>
</office:document-styles>"""
    manifest = """<?xml version="1.0" encoding="UTF-8"?>
<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3">
<manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.text"/>
<manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/>
<manifest:file-entry manifest:full-path="styles.xml" manifest:media-type="text/xml"/>
</manifest:manifest>"""
    with zipfile.ZipFile(os.path.join(OUT, "tcc_conforme.odt"), "w") as z:
        z.writestr(zipfile.ZipInfo("mimetype"), "application/vnd.oasis.opendocument.text")
        z.writestr("content.xml", content, zipfile.ZIP_DEFLATED)
        z.writestr("styles.xml", styles, zipfile.ZIP_DEFLATED)
        z.writestr("META-INF/manifest.xml", manifest, zipfile.ZIP_DEFLATED)


def build_txt():
    lines = ["UNIVERSIDADE FEDERAL DE EXEMPLO", "MARIA DA SILVA", "TECNOLOGIAS DIGITAIS NO ENSINO SUPERIOR", "Belo Horizonte", "2026", "",
             "Trabalho de Conclusão de Curso apresentado como requisito parcial para obtenção do grau de Licenciada em Pedagogia.", "",
             "Aprovado em: 10/12/2026. BANCA EXAMINADORA", "",
             "RESUMO", "", RESUMO, "", "Palavras-chave: tecnologias digitais; aprendizagem ativa; ensino superior.", "",
             "ABSTRACT", "", ABSTRACT, "", "Keywords: digital technologies; active learning; higher education.", "",
             "SUMÁRIO", "", "1 INTRODUÇÃO .......... 9", "2 DESENVOLVIMENTO .......... 10", "3 CONCLUSÃO .......... 11", "REFERÊNCIAS .......... 12", "",
             "1 INTRODUÇÃO", "", "Segundo Silva (2020, p. 15), " + LOREM, "",
             "2 DESENVOLVIMENTO", "", LOREM + "(Silva, 2020).", "",
             "3 CONCLUSÃO", "", LOREM, "",
             "REFERÊNCIAS", "", "SILVA, Ana Maria. Tecnologia e ensino: desafios contemporâneos. São Paulo: Cortez, 2020.", ""]
    with open(os.path.join(OUT, "tcc_conforme.txt"), "w", encoding="utf-8") as f:
        f.write("\n".join(lines))


if __name__ == "__main__":
    build_conforme()
    build_com_erros()
    build_odt()
    build_txt()
    print("Exemplos gerados em", OUT)
