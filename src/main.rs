//! Validador ABNT para TCC — interface gráfica (egui) e modo linha de comando.
//!
//! Uso:
//!   validador-abnt                 abre a interface gráfica
//!   validador-abnt arquivo.docx    abre a interface já com o arquivo validado
//!   validador-abnt --cli arquivo   imprime o relatório no terminal
//!
//! Compilado para `wasm32` (com o Trunk), o mesmo aplicativo roda no navegador:
//! os arquivos são lidos e validados localmente, sem envio a servidores.

// No Windows, abre só a janela do aplicativo, sem console junto.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod docx;
mod loader;
mod model;
mod odt;
mod rules;
mod xml;

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

use eframe::egui::{self, Color32, RichText};
use rules::{Category, Report, Severity};

/// Aplicativos gráficos do Windows não têm console: nos modos de terminal,
/// conecta-se ao console de quem chamou o programa para que a saída apareça.
#[cfg(windows)]
fn attach_parent_console() {
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(windows)]
    if args.iter().any(|a| a == "--cli" || a == "--dump") {
        attach_parent_console();
    }
    if args.iter().any(|a| a == "--dump") {
        // Diagnóstico: mostra os parágrafos como o leitor os interpretou.
        for f in args.iter().filter(|a| !a.starts_with("--")) {
            match loader::load(Path::new(f)) {
                Ok(doc) => {
                    for p in &doc.paragraphs {
                        println!(
                            "§{:<4} pg{} {}{}{}{} [{}] {:?} {} {} esq={:.2} 1ª={:.2} {} | {}",
                            p.number,
                            p.page_style,
                            if p.starts_new_page { "N" } else { "-" },
                            if p.is_toc { "T" } else { "-" },
                            if p.in_table { "B" } else { "-" },
                            if p.has_drawing { "D" } else { "-" },
                            p.style_name,
                            p.outline_level,
                            p.size_pt.map(model::fmt_num).unwrap_or_default(),
                            p.line_spacing.describe(),
                            p.indent_left_cm,
                            p.indent_first_cm,
                            p.align.label(),
                            p.auto_number.clone().map(|n| format!("<{n}> ")).unwrap_or_default() + &model::excerpt(&p.text, 140)
                        );
                    }
                    for n in &doc.footnotes {
                        println!("nota {} {} | {}", n.number, n.size_pt.map(model::fmt_num).unwrap_or_default(), model::excerpt(&n.text, 100));
                    }
                }
                Err(e) => eprintln!("{f}: {e}"),
            }
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--cli") {
        let files: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
        if files.is_empty() {
            eprintln!("uso: validador-abnt --cli <arquivo.docx|.odt|.txt>...");
            std::process::exit(2);
        }
        let mut errors = 0;
        for f in files {
            match loader::load(Path::new(f)) {
                Ok(doc) => {
                    let r = rules::analyze(&doc);
                    errors += r.count(Severity::Erro);
                    println!("{}", r.to_text());
                }
                Err(e) => {
                    eprintln!("{f}: {e}");
                    errors += 1;
                }
            }
        }
        std::process::exit(if errors > 0 { 1 } else { 0 });
    }

    let initial = args.into_iter().find(|a| !a.starts_with("--")).map(PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Validador ABNT — TCC")
            .with_app_id("validador-abnt")
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([760.0, 480.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "Validador ABNT — TCC",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, initial)))),
    )
}

/// Versão web: o aplicativo é desenhado no `<canvas>` de `index.html`.
#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast;

    wasm_bindgen_futures::spawn_local(async {
        let document = eframe::web_sys::window().and_then(|w| w.document()).expect("documento HTML indisponível");
        let canvas = document
            .get_element_by_id("app")
            .and_then(|e| e.dyn_into::<eframe::web_sys::HtmlCanvasElement>().ok())
            .expect("elemento <canvas id=\"app\"> não encontrado");
        let result = eframe::WebRunner::new()
            .start(canvas, eframe::WebOptions::default(), Box::new(|cc| Ok(Box::new(App::new(cc)))))
            .await;
        if let Some(loading) = document.get_element_by_id("carregando") {
            match result {
                Ok(()) => loading.remove(),
                Err(e) => {
                    loading.set_inner_html("<p>Não foi possível iniciar o aplicativo. Veja o console do navegador para detalhes.</p>");
                    panic!("falha ao iniciar o aplicativo: {e:?}");
                }
            }
        }
    });
}

/// Arquivo lido de forma assíncrona no navegador, à espera do próximo quadro:
/// nome do arquivo e conteúdo (ou a mensagem de erro da leitura).
#[cfg(target_arch = "wasm32")]
type Inbox = std::rc::Rc<std::cell::RefCell<Option<(String, Result<Vec<u8>, String>)>>>;

// ---------------------------------------------------------------------------
// Estado da aplicação
// ---------------------------------------------------------------------------

struct App {
    /// Arquivo aberto no disco (só no desktop, onde é possível relê-lo).
    #[cfg(not(target_arch = "wasm32"))]
    path: Option<PathBuf>,
    /// Nome do arquivo exibido na barra superior.
    file_label: Option<String>,
    #[cfg(target_arch = "wasm32")]
    inbox: Inbox,
    #[cfg(target_arch = "wasm32")]
    ctx: egui::Context,
    report: Option<Report>,
    error: Option<String>,
    show: HashSet<Severity>,
    category: Option<Category>,
    search: String,
    status: Option<String>,
    expand_all: Option<bool>,
}

const RED: Color32 = Color32::from_rgb(0xD1, 0x43, 0x43);
const AMBER: Color32 = Color32::from_rgb(0xD4, 0x8A, 0x0E);
const GREEN: Color32 = Color32::from_rgb(0x2F, 0x9E, 0x5B);
const BLUE: Color32 = Color32::from_rgb(0x3A, 0x78, 0xD6);

fn sev_color(s: Severity) -> Color32 {
    match s {
        Severity::Erro => RED,
        Severity::Aviso => AMBER,
        Severity::Ok => GREEN,
        Severity::Info => BLUE,
    }
}

fn sev_icon(s: Severity) -> &'static str {
    match s {
        Severity::Erro => "✖",
        Severity::Aviso => "⚠",
        Severity::Ok => "✔",
        Severity::Info => "ℹ",
    }
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, #[cfg(not(target_arch = "wasm32"))] initial: Option<PathBuf>) -> Self {
        let mut style = (*cc.egui_ctx.global_style()).clone();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        cc.egui_ctx.set_global_style(style);

        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut app = Self {
            #[cfg(not(target_arch = "wasm32"))]
            path: None,
            file_label: None,
            #[cfg(target_arch = "wasm32")]
            inbox: Default::default(),
            #[cfg(target_arch = "wasm32")]
            ctx: cc.egui_ctx.clone(),
            report: None,
            error: None,
            show: [Severity::Erro, Severity::Aviso, Severity::Info].into_iter().collect(),
            category: None,
            search: String::new(),
            status: None,
            expand_all: None,
        };
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = initial {
            app.open(p);
        }
        app
    }

    fn show_document(&mut self, label: String, doc: Result<model::Document, String>) {
        self.status = None;
        match doc {
            Ok(doc) => {
                self.report = Some(rules::analyze(&doc));
                self.error = None;
            }
            Err(e) => {
                self.report = None;
                self.error = Some(e);
            }
        }
        self.file_label = Some(label);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open(&mut self, path: PathBuf) {
        let doc = loader::load(&path);
        self.show_document(path.display().to_string(), doc);
        self.path = Some(path);
    }

    /// Valida o arquivo que o navegador terminou de ler, se houver.
    #[cfg(target_arch = "wasm32")]
    fn receive(&mut self) {
        let received = self.inbox.borrow_mut().take();
        if let Some((name, bytes)) = received {
            let doc = bytes.and_then(|b| loader::load_bytes(&name, &b));
            self.show_document(name, doc);
        }
    }

    /// Lê um arquivo do navegador em segundo plano e o entrega ao próximo quadro.
    #[cfg(target_arch = "wasm32")]
    fn read_async(&self, name: String, read: impl std::future::Future<Output = Result<Vec<u8>, String>> + 'static) {
        let inbox = self.inbox.clone();
        let ctx = self.ctx.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let bytes = read.await;
            *inbox.borrow_mut() = Some((name, bytes));
            ctx.request_repaint();
        });
    }

    #[cfg(target_arch = "wasm32")]
    fn pick_file(&mut self) {
        let dlg = rfd::AsyncFileDialog::new()
            .set_title("Escolha o TCC para validar")
            .add_filter("Documentos (.docx, .odt, .txt)", loader::SUPPORTED);
        let inbox = self.inbox.clone();
        let ctx = self.ctx.clone();
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(f) = dlg.pick_file().await {
                let bytes = f.read().await;
                *inbox.borrow_mut() = Some((f.file_name(), Ok(bytes)));
                ctx.request_repaint();
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    fn export(&mut self) {
        let Some(r) = &self.report else { return };
        let name = format!("relatorio-abnt-{}.txt", self.file_stem());
        self.status = Some(match download(&name, &r.to_text()) {
            Ok(()) => format!("Relatório baixado: {name}"),
            Err(e) => format!("Não foi possível baixar o relatório: {e}"),
        });
    }

    fn file_stem(&self) -> String {
        self.file_label
            .as_deref()
            .and_then(|l| Path::new(l).file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "tcc".into())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn pick_file(&mut self) {
        let mut dlg = rfd::FileDialog::new()
            .set_title("Escolha o TCC para validar")
            .add_filter("Documentos (.docx, .odt, .txt)", loader::SUPPORTED)
            .add_filter("Todos os arquivos", &["*"]);
        if let Some(dir) = self.path.as_ref().and_then(|p| p.parent()) {
            dlg = dlg.set_directory(dir);
        }
        if let Some(p) = dlg.pick_file() {
            self.open(p);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn export(&mut self) {
        let Some(r) = &self.report else { return };
        let stem = self.file_stem();
        let mut dlg = rfd::FileDialog::new()
            .set_title("Salvar relatório")
            .set_file_name(format!("relatorio-abnt-{stem}.txt"))
            .add_filter("Texto", &["txt"]);
        if let Some(dir) = self.path.as_ref().and_then(|p| p.parent()) {
            dlg = dlg.set_directory(dir);
        }
        if let Some(dest) = dlg.save_file() {
            self.status = Some(match std::fs::write(&dest, r.to_text()) {
                Ok(_) => format!("Relatório salvo em {}", dest.display()),
                Err(e) => format!("Não foi possível salvar: {e}"),
            });
        }
    }
}

/// Baixa `text` como um arquivo `.txt`, direto pelo navegador.
#[cfg(target_arch = "wasm32")]
fn download(name: &str, text: &str) -> Result<(), String> {
    use eframe::wasm_bindgen::{JsCast, JsValue};

    let js_err = |e: JsValue| e.as_string().unwrap_or_else(|| format!("{e:?}"));
    let document = web_sys::window().and_then(|w| w.document()).ok_or("documento HTML indisponível")?;
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("text/plain;charset=utf-8");
    let parts = js_sys::Array::of1(&JsValue::from_str(text));
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &options).map_err(js_err)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(js_err)?;
    let link: web_sys::HtmlAnchorElement = document.create_element("a").map_err(js_err)?.unchecked_into();
    link.set_href(&url);
    link.set_download(name);
    link.click();
    web_sys::Url::revoke_object_url(&url).map_err(js_err)
}

/// Abaixo desta largura (celulares, janelas estreitas) o resumo sai da lateral.
const NARROW_WIDTH: f32 = 760.0;

// ---------------------------------------------------------------------------
// Interface
// ---------------------------------------------------------------------------

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Arrastar e soltar.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
            if let Some(p) = dropped.into_iter().next() {
                self.open(p);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(f) = ctx.input(|i| i.raw.dropped_files.first().cloned()) {
                let name = f.path().to_string_lossy().into_owned();
                self.read_async(name, async move { f.bytes_async().await });
            }
            self.receive();
        }
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());

        // Atalhos.
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
            self.pick_file();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F5)) {
            if let Some(p) = self.path.clone() {
                self.open(p);
            }
        }

        let narrow = ctx.content_rect().width() < NARROW_WIDTH;

        egui::Panel::top("barra").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.heading(RichText::new("Validador ABNT").strong());
                if !narrow {
                    ui.label(RichText::new("Trabalho de Conclusão de Curso").weak());
                    ui.separator();
                }
                if ui.button("📂 Abrir documento…").on_hover_text("Ctrl+O").clicked() {
                    self.pick_file();
                }
                // No navegador não é possível reler o arquivo: basta abri-lo de novo.
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let has_path = self.path.is_some();
                    if ui.add_enabled(has_path, egui::Button::new("⟳ Revalidar")).on_hover_text("F5 — relê o arquivo após editá-lo").clicked() {
                        if let Some(p) = self.path.clone() {
                            self.open(p);
                        }
                    }
                }
                if ui.add_enabled(self.report.is_some(), egui::Button::new("💾 Exportar relatório…")).clicked() {
                    self.export();
                }
                if let Some(l) = &self.file_label {
                    ui.separator();
                    ui.label(RichText::new(l).weak());
                }
            });
            if let Some(s) = &self.status {
                ui.label(RichText::new(s).small().color(GREEN));
            }
            ui.add_space(4.0);
        });

        if let Some(report) = self.report.clone().filter(|_| !narrow) {
            egui::Panel::left("resumo").resizable(true).default_size(290.0).min_size(240.0).show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.sidebar(ui, &report));
            });
        }

        egui::CentralPanel::default().show(ui, |ui| {
            if hovering {
                drop_hint(ui, "Solte o arquivo para validar");
                return;
            }
            if let Some(err) = &self.error {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("✖ Não foi possível ler o documento").size(20.0).color(RED));
                    ui.add_space(8.0);
                    ui.label(err);
                });
                return;
            }
            match self.report.clone() {
                None => welcome(ui, narrow),
                Some(r) => {
                    if narrow {
                        // Em telas estreitas, o resumo vira uma seção recolhível acima dos resultados.
                        let title = format!("Resumo e filtros · {:.0}% de conformidade", r.score());
                        egui::CollapsingHeader::new(RichText::new(title).strong()).id_salt("resumo-estreito").show(ui, |ui| {
                            egui::ScrollArea::vertical().id_salt("resumo-rolagem").max_height(ui.available_height() * 0.6).show(ui, |ui| self.sidebar(ui, &r));
                        });
                        ui.separator();
                    }
                    self.findings(ui, &r);
                }
            }
        });
    }
}

fn drop_hint(ui: &mut egui::Ui, text: &str) {
    let rect = ui.available_rect_before_wrap().shrink(20.0);
    ui.painter().rect_stroke(rect, 12.0, egui::Stroke::new(2.0, BLUE), egui::StrokeKind::Inside);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(22.0), BLUE);
}

fn welcome(ui: &mut egui::Ui, narrow: bool) {
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.add_space(if narrow { 16.0 } else { 40.0 });
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("📄").size(56.0));
            ui.add_space(6.0);
            let target = if cfg!(target_arch = "wasm32") { "esta página" } else { "esta janela" };
            ui.label(RichText::new(format!("Abra ou arraste o arquivo do seu TCC para {target}")).size(20.0).strong());
            ui.add_space(4.0);
            ui.label(RichText::new("Formatos: Word (.docx), LibreOffice (.odt) e texto puro (.txt/.md)").weak());
            if cfg!(target_arch = "wasm32") {
                ui.label(RichText::new("O arquivo é lido e validado no seu navegador: nada é enviado para servidores.").weak());
            }
            ui.add_space(18.0);
        });
        if narrow {
            ui.group(checked_items);
            ui.add_space(8.0);
            ui.group(reference_norms);
        } else {
            ui.columns(2, |cols| {
                cols[0].group(checked_items);
                cols[1].group(reference_norms);
            });
        }
    });
}

fn checked_items(ui: &mut egui::Ui) {
    ui.set_width(ui.available_width());
    ui.label(RichText::new("O que é verificado").strong());
    for l in [
        "Elementos obrigatórios e ordem (capa, folha de rosto, resumos, sumário…)",
        "Papel A4 e margens (3 cm sup./esq., 2 cm inf./dir.)",
        "Fonte 12, espaçamento 1,5, recuo e alinhamento",
        "Títulos: numeração progressiva, alinhamento, nova página",
        "Resumo (150–500 palavras) e palavras-chave",
        "Citações longas (recuo 4 cm), página em citações diretas",
        "Referências: ordem alfabética, espaçamento, \"Acesso em\"",
        "Ilustrações: identificação acima, fonte abaixo",
        "Paginação no canto superior direito",
    ] {
        ui.label(format!("• {l}"));
    }
}

fn reference_norms(ui: &mut egui::Ui) {
    ui.set_width(ui.available_width());
    ui.label(RichText::new("Normas de referência").strong());
    for l in [
        "NBR 14724:2011 — Trabalhos acadêmicos",
        "NBR 6024:2012 — Numeração progressiva",
        "NBR 6027:2012 — Sumário",
        "NBR 6028:2021 — Resumo",
        "NBR 10520:2023 — Citações",
        "NBR 6023:2018 — Referências",
    ] {
        ui.label(format!("• {l}"));
    }
    ui.add_space(8.0);
    ui.label(
        RichText::new("O validador apenas aponta problemas; ele não altera o documento. Algumas regras são heurísticas e devem ser conferidas com o manual da sua instituição.")
            .weak(),
    );
}

fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color)
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(Color32::WHITE).small().strong());
        });
}

impl App {
    fn sidebar(&mut self, ui: &mut egui::Ui, r: &Report) {
        ui.add_space(6.0);
        ui.label(RichText::new(&r.file_name).strong().size(15.0));
        ui.label(RichText::new(format!("{} · {} parágrafos · {} palavras", r.kind.label(), r.paragraphs, r.words)).small().weak());
        ui.add_space(10.0);

        let score = r.score();
        let color = if score >= 85.0 { GREEN } else if score >= 60.0 { AMBER } else { RED };
        ui.label(RichText::new("Índice de conformidade").small());
        ui.label(RichText::new(format!("{score:.0}%")).size(34.0).strong().color(color));
        ui.add(egui::ProgressBar::new(score / 100.0).fill(color).desired_height(8.0));
        ui.add_space(10.0);

        ui.label(RichText::new("Mostrar").strong());
        for s in [Severity::Erro, Severity::Aviso, Severity::Info, Severity::Ok] {
            let n = r.count(s);
            let mut on = self.show.contains(&s);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut on, "").changed() {
                    if on {
                        self.show.insert(s);
                    } else {
                        self.show.remove(&s);
                    }
                }
                ui.label(RichText::new(sev_icon(s)).color(sev_color(s)));
                ui.label(format!("{} ({n})", plural(s)));
            });
        }

        ui.add_space(10.0);
        ui.label(RichText::new("Categorias").strong());
        if ui.selectable_label(self.category.is_none(), "Todas").clicked() {
            self.category = None;
        }
        for cat in Category::ALL {
            let items: Vec<_> = r.findings.iter().filter(|f| f.category == cat).collect();
            if items.is_empty() {
                continue;
            }
            let e = items.iter().filter(|f| f.severity == Severity::Erro).count();
            let w = items.iter().filter(|f| f.severity == Severity::Aviso).count();
            ui.horizontal(|ui| {
                let selected = self.category == Some(cat);
                if ui.selectable_label(selected, cat.label()).clicked() {
                    self.category = if selected { None } else { Some(cat) };
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if w > 0 {
                        badge(ui, &w.to_string(), AMBER);
                    }
                    if e > 0 {
                        badge(ui, &e.to_string(), RED);
                    }
                    if e == 0 && w == 0 {
                        ui.label(RichText::new("✔").color(GREEN));
                    }
                });
            });
        }
    }

    fn findings(&mut self, ui: &mut egui::Ui, r: &Report) {
        ui.horizontal_wrapped(|ui| {
            ui.label("🔎");
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Filtrar por texto…").desired_width(260.0));
            if !self.search.is_empty() && ui.small_button("✖").clicked() {
                self.search.clear();
            }
            ui.separator();
            if ui.small_button("Expandir tudo").clicked() {
                self.expand_all = Some(true);
            }
            if ui.small_button("Recolher tudo").clicked() {
                self.expand_all = Some(false);
            }
        });
        ui.separator();

        let needle = rules::fold(&self.search);
        let expand = self.expand_all.take();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let mut any = false;
            for cat in Category::ALL {
                if self.category.is_some_and(|c| c != cat) {
                    continue;
                }
                let items: Vec<(usize, &rules::Finding)> = r
                    .findings
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.category == cat && self.show.contains(&f.severity))
                    .filter(|(_, f)| {
                        needle.is_empty()
                            || rules::fold(&f.title).contains(&needle)
                            || rules::fold(&f.message).contains(&needle)
                            || f.occurrences.iter().any(|o| rules::fold(&o.excerpt).contains(&needle) || rules::fold(&o.detail).contains(&needle))
                    })
                    .collect();
                if items.is_empty() {
                    continue;
                }
                any = true;
                ui.add_space(6.0);
                ui.label(RichText::new(cat.label()).size(17.0).strong());
                ui.add_space(2.0);
                for (idx, f) in items {
                    finding_card(ui, idx, f, expand);
                }
            }
            if !any {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| {
                    if r.count(Severity::Erro) + r.count(Severity::Aviso) == 0 {
                        ui.label(RichText::new("✔ Nenhum problema encontrado").size(18.0).color(GREEN));
                    } else {
                        ui.label(RichText::new("Nenhum item corresponde aos filtros.").weak());
                    }
                });
            }
        });
    }
}

fn plural(s: Severity) -> &'static str {
    match s {
        Severity::Erro => "Erros",
        Severity::Aviso => "Avisos",
        Severity::Info => "Informativos",
        Severity::Ok => "Conformes",
    }
}

fn finding_card(ui: &mut egui::Ui, idx: usize, f: &rules::Finding, expand: Option<bool>) {
    let color = sev_color(f.severity);
    let stroke = egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(stroke)
        .corner_radius(6)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                badge(ui, &format!("{} {}", sev_icon(f.severity), f.severity.label()), color);
                ui.label(RichText::new(&f.title).strong());
                if !f.occurrences.is_empty() {
                    ui.label(RichText::new(format!("· {} ocorrência(s)", f.occurrences.len())).weak().small());
                }
            });
            ui.label(&f.message);
            if !f.norm.is_empty() {
                ui.label(RichText::new(format!("📘 {}", f.norm)).small().weak());
            }
            if !f.occurrences.is_empty() {
                let default_open = f.severity == Severity::Erro && f.occurrences.len() <= 8;
                let mut header = egui::CollapsingHeader::new(RichText::new("Onde").small())
                    .id_salt(("ocorrencias", idx, &f.title))
                    .default_open(default_open);
                if let Some(e) = expand {
                    header = header.open(Some(e));
                }
                header.show(ui, |ui| {
                    const MAX: usize = 150;
                    egui::Grid::new(("grid", idx)).num_columns(2).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                        for o in f.occurrences.iter().take(MAX) {
                            ui.label(RichText::new(o.para.map(|p| format!("§ {p}")).unwrap_or_default()).monospace().weak());
                            ui.vertical(|ui| {
                                if !o.excerpt.is_empty() {
                                    ui.label(RichText::new(&o.excerpt).italics());
                                }
                                if !o.detail.is_empty() {
                                    ui.label(RichText::new(format!("→ {}", o.detail)).color(color).small());
                                }
                            });
                            ui.end_row();
                        }
                    });
                    if f.occurrences.len() > MAX {
                        ui.label(RichText::new(format!("… e mais {} (veja o relatório exportado)", f.occurrences.len() - MAX)).weak());
                    }
                });
            }
        });
    ui.add_space(4.0);
}
