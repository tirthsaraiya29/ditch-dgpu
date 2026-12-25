use ditch_core::{ApprovalDecision, ApprovalRequest, AuditEvent, InferenceClient, InferenceConfig, Message, MessageRole, Project, Session, SessionStore, Task, TaskStatus, WorkspaceStore};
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
    workspace: WorkspaceStore,
    session: Session,
    task_title: String,
    project_name: String,
    project_path: String,
    approval_tool: String,
    approval_summary: String,
    client: InferenceClient,
    prompt: String,
    status: String,
    pending: bool,
    response_rx: Option<Receiver<Result<String, String>>>,
    session_query: String,
    rename_title: String,
    confirm_delete: Option<uuid::Uuid>,
}

impl DitchDesktop {
    fn new() -> anyhow::Result<Self> {
        let store = SessionStore::default_location()?;
        let session = match store.list()?.into_iter().next() {
            Some(session) => session,
            None => store.create()?,
        };
        let workspace_path = store.root().parent().unwrap_or(store.root()).join("workspace.jsonl");
        let workspace = WorkspaceStore::open(workspace_path)?;
        Ok(Self {
            store,
            workspace,
            session: session.clone(),
            task_title: String::new(),
            project_name: String::new(),
            project_path: String::new(),
            approval_tool: String::new(),
            approval_summary: String::new(),
            client: InferenceClient::new(InferenceConfig::default())?,
            prompt: String::new(),
            status: "Workspace ready · external inference endpoint not yet checked".into(),
            pending: false,
            response_rx: None,
            session_query: String::new(),
            rename_title: session.title.clone(),
            confirm_delete: None,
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
            ui.add(egui::TextEdit::singleline(&mut self.session_query).hint_text("Search sessions and messages…"));
            match self.store.search(&self.session_query) {
                Ok(sessions) => {
                    for session in sessions {
                        ui.horizontal(|ui| {
                            if ui.selectable_label(session.id == self.session.id, &session.title).clicked() && !self.pending {
                                self.session = session.clone();
                                self.rename_title = session.title.clone();
                                self.status = "Session loaded".into();
                            }
                            if ui.small_button("×").on_hover_text("Delete session").clicked() && !self.pending {
                                self.confirm_delete = Some(session.id);
                            }
                        });
                    }
                }
                Err(error) => {
                    ui.colored_label(egui::Color32::LIGHT_RED, format!("Session store error: {error:#}"));
                }
            }
            ui.separator();
            ui.label("RENAME CURRENT SESSION");
            ui.add(egui::TextEdit::singleline(&mut self.rename_title).hint_text("Session title"));
            if ui.add_enabled(!self.pending, egui::Button::new("Save title")).clicked() {
                match self.store.rename(self.session.id, self.rename_title.clone()) {
                    Ok(session) => {
                        self.session = session;
                        self.status = "Session title updated".into();
                    }
                    Err(error) => self.status = format!("Could not rename session: {error:#}"),
                }
            }
            ui.separator();
            ui.label("TASKS");
            ui.add(egui::TextEdit::singleline(&mut self.task_title)
                .hint_text("New task title…"));
            if ui.add_enabled(!self.task_title.trim().is_empty(), egui::Button::new("＋ Create local task")).clicked() {
                let title = self.task_title.trim().to_owned();
                let task = Task::new(self.session.id, title, "Created from the desktop workspace");
                match self.workspace.save_task(&task) {
                    Ok(()) => {
                        let _ = self.workspace.record_event(&AuditEvent::new(
                            "local-user", "task.created", "task", Some(task.id), &task.title));
                        self.task_title.clear();
                        self.status = "Task saved to the local workspace".into();
                    }
                    Err(error) => self.status = format!("Could not save task: {error:#}"),
                }
            }
            match self.workspace.tasks() {
                Ok(tasks) => {
                    if tasks.is_empty() {
                        ui.label(egui::RichText::new("No tasks yet").weak().small());
                    }
                    for task in tasks.iter().filter(|task| task.session_id == self.session.id).take(8) {
                        ui.group(|ui| {
                            ui.label(egui::RichText::new(&task.title).strong());
                            ui.label(egui::RichText::new(format!("{:?}", task.status)).small().weak());
                            ui.label(egui::RichText::new(&task.description).small().weak());
                            if task.status == TaskStatus::Queued && ui.small_button("Cancel queued task").clicked() {
                                let mut updated=task.clone();
                                match updated.transition(TaskStatus::Cancelled) {
                                    Ok(())=>match self.workspace.save_task(&updated) {
                                        Ok(())=>{let _=self.workspace.record_event(&AuditEvent::new("local-user","task.cancelled","task",Some(task.id),&task.title));self.status="Queued task cancelled".into();},
                                        Err(error)=>self.status=format!("Could not persist cancellation: {error:#}"),
                                    },
                                    Err(error)=>self.status=format!("Could not cancel task: {error:#}"),
                                }
                            }
                        });
                    }
                }
                Err(error) => {
                    ui.colored_label(egui::Color32::LIGHT_RED, format!("Task store error: {error:#}"));
                }
            }
            ui.separator();
            ui.label("APPROVAL LEDGER");
            ui.label(egui::RichText::new("Manual records only; decisions do not authorize execution in this build.").small().weak());
            ui.add(egui::TextEdit::singleline(&mut self.approval_tool).hint_text("Proposed tool / action"));
            ui.add(egui::TextEdit::singleline(&mut self.approval_summary).hint_text("What would it do?"));
            if ui.add_enabled(!self.approval_tool.trim().is_empty() && !self.approval_summary.trim().is_empty(),
                egui::Button::new("＋ Record approval request")).clicked() {
                match self.workspace.tasks() {
                    Ok(tasks) => if let Some(task)=tasks.iter().find(|task|task.session_id==self.session.id) {
                        let approval=ApprovalRequest::new(task.id,self.approval_tool.trim(),self.approval_summary.trim());
                        match self.workspace.save_approval(&approval) {
                            Ok(())=>{
                                let _=self.workspace.record_event(&AuditEvent::new("local-user","approval.requested","approval",Some(approval.id),&approval.summary));
                                self.approval_tool.clear();self.approval_summary.clear();self.status="Approval request recorded; no action was executed".into();
                            },
                            Err(error)=>self.status=format!("Could not record approval: {error:#}"),
                        }
                    } else { self.status="Create a task in this session before recording an approval".into(); },
                    Err(error)=>self.status=format!("Could not load tasks: {error:#}"),
                }
            }
            match self.workspace.approvals() {
                Ok(approvals)=>for mut approval in approvals.into_iter().filter(|item|item.decision==ApprovalDecision::Pending).take(5) {
                    ui.group(|ui|{
                        ui.label(egui::RichText::new(&approval.tool_name).strong());
                        ui.label(egui::RichText::new(&approval.summary).small());
                        ui.horizontal(|ui|{
                            if ui.small_button("Record approve").clicked() {
                                match approval.decide(ApprovalDecision::Approved,"local-user").and_then(|_|self.workspace.save_approval(&approval)) {
                                    Ok(())=>{let _=self.workspace.record_event(&AuditEvent::new("local-user","approval.approved","approval",Some(approval.id),&approval.summary));self.status="Approval decision recorded; execution remains unavailable".into();},
                                    Err(error)=>self.status=format!("Could not record decision: {error:#}"),
                                }
                            }
                            if ui.small_button("Record deny").clicked() {
                                match approval.decide(ApprovalDecision::Denied,"local-user").and_then(|_|self.workspace.save_approval(&approval)) {
                                    Ok(())=>{let _=self.workspace.record_event(&AuditEvent::new("local-user","approval.denied","approval",Some(approval.id),&approval.summary));self.status="Denial recorded".into();},
                                    Err(error)=>self.status=format!("Could not record decision: {error:#}"),
                                }
                            }
                        });
                    });
                },
                Err(error)=>{ui.colored_label(egui::Color32::LIGHT_RED,format!("Approval ledger error: {error:#}"));}
            }
            ui.separator();
            ui.label("PROJECTS");
            ui.add(egui::TextEdit::singleline(&mut self.project_name).hint_text("Project name"));
            ui.add(egui::TextEdit::singleline(&mut self.project_path).hint_text("Absolute project folder path"));
            if ui.add_enabled(!self.project_name.trim().is_empty() && !self.project_path.trim().is_empty(), egui::Button::new("＋ Register project")).clicked() {
                let project=Project::new(self.project_name.trim(),self.project_path.trim());
                match self.workspace.save_project(&project) {
                    Ok(())=>{ let _=self.workspace.record_event(&AuditEvent::new("local-user","project.registered","project",Some(project.id),format!("Registered {}",project.name))); self.project_name.clear(); self.project_path.clear(); self.status="Project registered locally; no files were executed or modified".into(); }
                    Err(error)=>self.status=format!("Could not register project: {error:#}"),
                }
            }
            match self.workspace.projects() {
                Ok(projects)=>for project in projects { ui.group(|ui|{ui.label(egui::RichText::new(&project.name).strong());ui.label(egui::RichText::new(&project.root_path).small().weak());});},
                Err(error)=>{ui.colored_label(egui::Color32::LIGHT_RED,format!("Project store error: {error:#}"));}
            }
            ui.separator();
            ui.label("RECENT ACTIVITY");
            match self.workspace.audit_events(5) {
                Ok(events) if events.is_empty()=>{ui.label(egui::RichText::new("No recorded activity").weak().small());},
                Ok(events)=>for event in events {ui.label(egui::RichText::new(format!("{} · {}",event.action,event.detail)).small());},
                Err(error)=>{ui.colored_label(egui::Color32::LIGHT_RED,format!("Audit log error: {error:#}"));}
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

        if let Some(session_id) = self.confirm_delete {
            egui::Window::new("Delete session?")
                .collapsible(false)
                .resizable(false)
                .show(context, |ui| {
                    ui.label("This permanently deletes the selected local session and its messages.");
                    ui.horizontal(|ui| {
                        if ui.button("Delete permanently").clicked() {
                            match self.store.delete(session_id) {
                                Ok(()) => {
                                    if self.session.id == session_id {
                                        self.session = match self.store.list().ok().and_then(|mut sessions| sessions.drain(..).next()) {
                                            Some(session) => session,
                                            None => match self.store.create() {
                                                Ok(session) => session,
                                                Err(error) => {
                                                    self.status = format!("Deleted session, but could not create a replacement: {error:#}");
                                                    self.confirm_delete = None;
                                                    return;
                                                }
                                            },
                                        };
                                        self.rename_title = self.session.title.clone();
                                    }
                                    self.status = "Session deleted".into();
                                }
                                Err(error) => self.status = format!("Could not delete session: {error:#}"),
                            }
                            self.confirm_delete = None;
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_delete = None;
                        }
                    });
                });
        }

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
