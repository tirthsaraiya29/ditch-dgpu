use ditch_core::{InferenceClient, InferenceConfig, Message, MessageRole, Session, SessionStore};
use eframe::egui;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1120.0, 760.0]).with_min_inner_size([760.0, 520.0]).with_title("Ditch dGPU"), ..Default::default() };
    eframe::run_native("Ditch dGPU", options, Box::new(|_cc| Ok(Box::new(DitchDesktop::new().expect("initialize Ditch desktop workspace")))))
}
struct DitchDesktop {
    store: SessionStore,
    session: Session,
    client: InferenceClient,
    prompt: String,
    status: String,
    runtime: Arc<tokio::runtime::Runtime>,
}
impl DitchDesktop {
    fn new() -> anyhow::Result<Self> {
        let store = SessionStore::default_location()?;
        let session = match store.list()?.into_iter().next() { Some(s) => s, None => store.create()? };
        Ok(Self { store, session, client: InferenceClient::new(InferenceConfig::default())?, prompt: String::new(), status: "Local workspace ready · inference endpoint not yet checked".into(), runtime: Arc::new(tokio::runtime::Runtime::new()?) })
    }
    fn send(&mut self) {
        let prompt = self.prompt.trim().to_owned();
        if prompt.is_empty() { return; }
        self.prompt.clear();
        self.session.push(Message::new(MessageRole::User, prompt));
        if let Err(error) = self.store.save(&self.session) { self.status = format!("Could not save session: {error:#}"); return; }
        match self.runtime.block_on(self.client.complete(&self.session.messages)) {
            Ok(answer) => {
                self.session.push(Message::new(MessageRole::Assistant, answer));
                self.status = match self.store.save(&self.session) { Ok(()) => "Response saved locally".into(), Err(e) => format!("Response received but persistence failed: {e:#}") };
            }
            Err(error) => self.status = format!("Inference unavailable: {error:#}"),
        }
    }
}
impl eframe::App for DitchDesktop {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("header").show(context, |ui| {
            ui.horizontal(|ui| {
                ui.heading(egui::RichText::new("DITCH").strong().color(egui::Color32::from_rgb(105, 220, 190)));
                ui.label(egui::RichText::new("dGPU  /  LOCAL AGENT WORKSPACE").small().weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("New session").clicked() { if let Ok(session) = self.store.create() { self.session = session; } }
                });
            });
        });
        egui::SidePanel::left("sidebar").default_width(220.0).show(context, |ui| {
            ui.heading("Workspace"); ui.separator(); ui.label("SESSIONS");
            if let Ok(sessions) = self.store.list() {
                for session in sessions { if ui.selectable_label(session.id == self.session.id, &session.title).clicked() { self.session = session; } }
            }
            ui.separator(); ui.label("RUNTIME"); ui.label(format!("Endpoint: {}", self.client.configured_endpoint()));
            ui.label("Backend: OpenAI-compatible local endpoint"); ui.label("Cloud access is not enabled by default.");
        });
        egui::CentralPanel::default().show(context, |ui| {
            ui.heading(&self.session.title); ui.separator();
            egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                for message in &self.session.messages {
                    let (label, color) = match message.role {
                        MessageRole::User => ("YOU", egui::Color32::from_rgb(110, 190, 255)),
                        MessageRole::Assistant => ("DITCH", egui::Color32::from_rgb(105, 220, 190)),
                        MessageRole::System => ("SYSTEM", egui::Color32::GRAY),
                    };
                    ui.label(egui::RichText::new(label).strong().color(color).small());
                    ui.add(egui::Label::new(&message.content).wrap()); ui.add_space(12.0);
                }
            });
            ui.separator(); ui.label("MESSAGE");
            let response = ui.add_sized([ui.available_width(), 100.0], egui::TextEdit::multiline(&mut self.prompt).hint_text("Ask Ditch to work on your project…"));
            if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.ctrl) { self.send(); }
            ui.horizontal(|ui| {
                if ui.button("Send  ↗").clicked() { self.send(); }
                ui.label(egui::RichText::new(&self.status).small().weak());
            });
        });
    }
}
