use ditch_core::{InferenceClient, InferenceConfig, Message, MessageRole, Session, SessionStore};
use eframe::egui;
use std::sync::mpsc::{self, Receiver};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([760.0, 540.0])
            .with_title("Ditch dGPU"),
        ..Default::default()
    };
    eframe::run_native(
        "Ditch dGPU",
        options,
        Box::new(|_cc| Ok(Box::new(DitchDesktop::new().expect("initialize Ditch desktop workspace")))),
    )
}

struct DitchDesktop {
    store: SessionStore,
    session: Session,
    client: InferenceClient,
    prompt: String,
    status: String,
    pending: bool,
    response_rx: Option<Receiver<Result<String, String>>>,
}

impl DitchDesktop {
    fn new() -> anyhow::Result<Self> {
        let store = SessionStore::default_location()?;
        let session = match store.list()?.into_iter().next() {
            Some(session) => session,
            None => store.create()?,
        };
        Ok(Self {
            store,
            session,
            client: InferenceClient::new(InferenceConfig::default())?,
            prompt: String::new(),
            status: "Workspace ready · external inference endpoint not yet checked".into(),
            pending: false,
            response_rx: None,
        })
    }

    fn send(&mut self) {
        if self.pending {
            return;
        }
        let prompt = self.prompt.trim().to_owned();
        if prompt.is_empty() {
            return;
        }
        self.prompt.clear();
        self.session.push(Message::new(MessageRole::User, prompt));
        if let Err(error) = self.store.save(&self.session) {
            self.status = format!("Could not save session: {error:#}");
            return;
        }

        let client = self.client.clone();
        let history = self.session.messages.clone();
        let (tx, rx) = mpsc::channel();
        self.response_rx = Some(rx);
        self.pending = true;
        self.status = "Waiting for inference endpoint…".into();

        std::thread::spawn(move || {
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| format!("Could not initialize request executor: {error}"))
                .and_then(|runtime| {
                    runtime.block_on(client.complete(&history))
                        .map_err(|error| format!("{error:#}"))
                });
            let _ = tx.send(result);
        });
    }

    fn poll_response(&mut self) {
        let result = self.response_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(result) = result {
            self.response_rx = None;
            self.pending = false;
            match result {
                Ok(answer) => {
                    self.session.push(Message::new(MessageRole::Assistant, answer));
                    self.status = match self.store.save(&self.session) {
                        Ok(()) => "Response saved locally".into(),
                        Err(error) => format!("Response received but persistence failed: {error:#}"),
                    };
                }
                Err(error) => self.status = format!("Inference unavailable: {error}"),
            }
        }
    }
}

impl eframe::App for DitchDesktop {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_response();
        if self.pending {
            context.request_repaint_after(std::time::Duration::from_millis(100));
        }

        egui::TopBottomPanel::top("header").show(context, |ui| {
            ui.horizontal(|ui| {
                ui.heading(egui::RichText::new("DITCH").strong().color(egui::Color32::from_rgb(105, 220, 190)));
                ui.label(egui::RichText::new("dGPU  /  LOCAL AGENT WORKSPACE").small().weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("＋ New session").clicked() {
                        match self.store.create() {
                            Ok(session) => {
                                self.session = session;
                                self.status = "New session created".into();
                            }
                            Err(error) => self.status = format!("Could not create session: {error:#}"),
                        }
                    }
                });
            });
        });

        egui::SidePanel::left("sidebar").default_width(245.0).show(context, |ui| {
            ui.heading("Workspace");
            ui.separator();
            ui.label("SESSIONS");
            match self.store.list() {
                Ok(sessions) => {
                    for session in sessions {
                        if ui.selectable_label(session.id == self.session.id, &session.title).clicked() && !self.pending {
                            self.session = session;
                            self.status = "Session loaded".into();
                        }
                    }
                }
                Err(error) => {
                    ui.colored_label(egui::Color32::LIGHT_RED, format!("Session store error: {error:#}"));
                }
            }
            ui.separator();
            ui.label("CONNECTION");
            ui.label(format!("Endpoint: {}", self.client.configured_endpoint()));
            ui.label("Provider: OpenAI-compatible endpoint");
            ui.label("Inference is not bundled in this application build.");
            ui.separator();
            ui.label("TASK CONTROL");
            ui.label(if self.pending { "A request is in progress." } else { "No active request." });
        });

        egui::CentralPanel::default().show(context, |ui| {
            ui.heading(&self.session.title);
            ui.separator();
            egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                for message in &self.session.messages {
                    let (label, color) = match message.role {
                        MessageRole::User => ("YOU", egui::Color32::from_rgb(110, 190, 255)),
                        MessageRole::Assistant => ("DITCH", egui::Color32::from_rgb(105, 220, 190)),
                        MessageRole::System => ("SYSTEM", egui::Color32::GRAY),
                    };
                    ui.label(egui::RichText::new(label).strong().color(color).small());
                    ui.add(egui::Label::new(&message.content).wrap());
                    ui.add_space(12.0);
                }
                if self.pending {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Waiting for the configured inference endpoint…");
                    });
                }
            });
            ui.separator();
            ui.label("MESSAGE");
            let response = ui.add_enabled(
                !self.pending,
                egui::TextEdit::multiline(&mut self.prompt)
                    .desired_rows(4)
                    .hint_text("Describe the work you want Ditch to do…"),
            );
            if response.has_focus()
                && ui.input(|input| input.key_pressed(egui::Key::Enter) && input.modifiers.ctrl)
            {
                self.send();
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(!self.pending, egui::Button::new("Send  ↗")).clicked() {
                    self.send();
                }
                if self.pending {
                    ui.spinner();
                }
                ui.label(egui::RichText::new(&self.status).small().weak());
            });
        });
    }
}
