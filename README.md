# Validador ABNT — TCC

Aplicativo desktop em Rust que lê o arquivo de um Trabalho de Conclusão de Curso e
**aponta** o que não segue as normas da ABNT. Ele não altera o documento.

![Captura de tela](docs/captura.png)

## Formatos aceitos

| Formato | O que é verificado |
|---|---|
| Word `.docx` | tudo: estrutura, formatação, margens, paginação, notas |
| LibreOffice `.odt` | tudo: estrutura, formatação, margens, paginação, notas |
| Texto `.txt` / `.md` | só estrutura e conteúdo (sem fonte, margens nem espaçamento) |

`.doc` (Word 97-2003) e PDF não são suportados: salve como `.docx` ou `.odt`.

## Como usar

```bash
cargo run --release                      # abre a interface
cargo run --release -- meu_tcc.docx      # abre já validando um arquivo
cargo run --release -- --cli meu_tcc.docx  # relatório no terminal (código de saída 1 se houver erros)
```

Na interface: **Abrir documento…** (Ctrl+O) ou arraste o arquivo para a janela.
**Revalidar** (F5) relê o arquivo depois de você editá-lo. **Exportar relatório…** salva tudo em `.txt`.

## Versão web

O aplicativo também roda no navegador, em <https://hhldiniz.github.io/validador-abnt/>. Os arquivos são lidos e
validados localmente, em WebAssembly; nada é enviado para servidores. Lá não há o botão **Revalidar**: abra o arquivo de novo.

O workflow de CI (`.github/workflows/ci.yml`) compila essa versão com o [Trunk](https://trunkrs.dev) e a publica no
GitHub Pages a cada push na `main`. Para rodá-la localmente:

```bash
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
trunk serve --open
```

## Regras verificadas

- **Estrutura** (NBR 14724:2011): elementos obrigatórios (folha de rosto, resumo, abstract, sumário,
  introdução, conclusão, referências), capa, folha de aprovação, ordem dos elementos, natureza na folha de rosto.
- **Papel e margens**: A4; superior/esquerda 3 cm, inferior/direita 2 cm.
- **Texto**: fonte 12, espaçamento 1,5, justificado, recuo de 1,25 cm, família da fonte, tamanho menor e uniforme
  para citações longas, notas, paginação e fontes de ilustrações.
- **Títulos** (NBR 6024:2012): indicativo numérico sem ponto/hífen, numeração sequencial até a seção quinária,
  títulos sem número centralizados, numerados à esquerda, seção primária em página nova, espaço após o título,
  destaque tipográfico padronizado, seções sem texto.
- **Resumo** (NBR 6028:2021): 150–500 palavras, parágrafo único, palavras-chave separadas por `;` e terminadas por ponto.
- **Sumário** (NBR 6027:2012): sem elementos pré-textuais; todas as seções presentes.
- **Citações** (NBR 10520:2023): citações longas com recuo de 4 cm, fonte menor e espaço simples; página nas
  citações diretas; padrão de grafia da autoria; `et al.`; obras citadas presentes nas referências.
- **Referências** (NBR 6023:2018): alinhadas à esquerda, espaço simples, separadas por linha em branco,
  ordem alfabética, sobrenome em maiúsculas, "Disponível em" + "Acesso em", ano, ponto final, obras não citadas.
- **Ilustrações** (NBR 14724:2011, 5.8): "Figura 1 – Título", identificação acima, fonte abaixo, numeração
  sequencial, menção no texto.
- **Paginação**: no canto superior direito, a 2 cm da borda, fonte menor, ausente nas páginas pré-textuais.
- **Notas de rodapé**: fonte menor e espaço simples.

## Limitações

- O validador lê a estrutura do arquivo, não a página renderizada: ele não sabe em que página cada
  parágrafo cai. Regras como "pré-textuais sem número" e "seção em página nova" dependem de quebras de
  página/seção explícitas.
- A identificação de títulos, citações e referências usa heurísticas. Use estilos de título
  (Título 1, Título 2…) para resultados mais precisos.
- Algumas exigências (fonte Arial/Times, recuo de 1,25 cm, 3 a 5 palavras-chave) são prática
  institucional, não texto da norma — aparecem como **aviso**. Confira o manual da sua instituição.
- A NBR 10520:2023 trocou `(SILVA, 2020)` por `(Silva, 2020)`. Se sua instituição ainda usa a edição de
  2002, ignore esse aviso.

## Desenvolvimento

```bash
python3 exemplos/gerar_exemplos.py   # recria os documentos de exemplo
cargo test                           # roda os testes com os exemplos
```

Código em `src/`: `docx.rs` e `odt.rs` leem os arquivos para o modelo comum de `model.rs`;
`rules.rs` contém todas as regras; `main.rs` é a interface (egui/eframe).
`index.html` é a página que o Trunk usa para gerar a versão web.

## Licença

Distribuído sob a licença MIT. Veja [LICENSE](LICENSE).
