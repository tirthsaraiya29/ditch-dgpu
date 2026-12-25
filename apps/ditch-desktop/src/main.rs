use ditch_core::{
    AgentPlan, ApprovalDecision, ApprovalRequest, AuditEvent, CheckResult, EvidenceKind,
    InferenceClient, InferenceConfig, Message, MessageRole, PlanStep, Project, Session,
    SessionStore, StepRisk, StepStatus, Task, TaskStatus, VerificationCheck,
    VerificationEvidence, VerificationReport, WorkspaceStore,
};
use eframe::egui;
use std::sync::mpsc::{self, Receiver};
use uuid::Uuid;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([900.0, 620.0])
            .with_title("Ditch dGPU"),
        ..Default::default()
    };
    eframe::run_native("Ditch dGPU", options,
        Box::new(|_cc| Ok(Box::new(DitchDesktop::new()
            .unwrap_or_else(|error| panic!("Could not initialize Ditch: {error:#}"))))))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View { Chat, Tasks, Plans, Approvals, Verification, Projects, Activity, Settings }
impl View {
    fn label(self) -> &'static str {
        match self { Self::Chat=>"Chat",Self::Tasks=>"Tasks",Self::Plans=>"Plans",
            Self::Approvals=>"Approvals",Self::Verification=>"Verification",Self::Projects=>"Projects",Self::Activity=>"Activity",Self::Settings=>"Settings" }
    }
    fn icon(self) -> &'static str {
        match self { Self::Chat=>"◈",Self::Tasks=>"▤",Self::Plans=>"⌘",Self::Approvals=>"◇",
            Self::Verification=>"✓",Self::Projects=>"▦",Self::Activity=>"◷",Self::Settings=>"⚙" }
    }
}

struct DitchDesktop {
    store: SessionStore,
    workspace: WorkspaceStore,
    session: Session,
    view: View,
    client: InferenceClient,
    prompt: String,
    status: String,
    pending: bool,
    response_rx: Option<Receiver<Result<String,String>>>,
    session_query: String,
    rename_title: String,
    confirm_delete: Option<Uuid>,
    selected_task: Option<Uuid>,
    task_title: String,
    task_description: String,
    criterion_title: String,
    plan_objective: String,
    plan_step_title: String,
    plan_action: String,
    plan_outcome: String,
    approval_tool: String,
    approval_summary: String,
    verification_name: String,
    verification_evidence: String,
    verification_passed: bool,
    project_name: String,
    project_path: String,
}
impl DitchDesktop {
    fn new() -> anyhow::Result<Self> {
        let store=SessionStore::default_location()?;
        let session=match store.list()?.into_iter().next(){Some(s)=>s,None=>store.create()?};
        let workspace=WorkspaceStore::open(store.root().parent().unwrap_or(store.root()).join("workspace.jsonl"))?;
        Ok(Self {
            store,workspace,session:session.clone(),view:View::Chat,
            client:InferenceClient::new(InferenceConfig::default())?,prompt:String::new(),
            status:"Workspace ready · local records are available; inference requires a configured endpoint".into(),
            pending:false,response_rx:None,session_query:String::new(),rename_title:session.title.clone(),
            confirm_delete:None,selected_task:None,task_title:String::new(),
            task_description:String::new(),criterion_title:String::new(),plan_objective:String::new(),
            plan_step_title:String::new(),plan_action:String::new(),plan_outcome:String::new(),
            approval_tool:String::new(),approval_summary:String::new(),verification_name:String::new(),
            verification_evidence:String::new(),verification_passed:true,project_name:String::new(),project_path:String::new(),
        })
    }
    fn record(&self,action:&str,kind:&str,id:Option<Uuid>,detail:&str) {
        let _=self.workspace.record_event(&AuditEvent::new("local-user",action,kind,id,detail));
    }
    fn send(&mut self) {
        if self.pending{return}
        let prompt=self.prompt.trim().to_owned();
        if prompt.is_empty(){return}
        self.prompt.clear();
        self.session.push(Message::new(MessageRole::User,prompt));
        if let Err(error)=self.store.save(&self.session){self.status=format!("Could not save message: {error:#}");return}
        let client=self.client.clone();let history=self.session.messages.clone();
        let (tx,rx)=mpsc::channel();self.response_rx=Some(rx);self.pending=true;
        self.status="Request running in the background…".into();
        std::thread::spawn(move||{
            let result=tokio::runtime::Builder::new_current_thread().enable_all().build()
                .map_err(|e|format!("Could not initialize request executor: {e}"))
                .and_then(|runtime|runtime.block_on(client.complete(&history)).map_err(|e|format!("{e:#}")));
            let _=tx.send(result);
        });
    }
    fn poll_response(&mut self) {
        let result=self.response_rx.as_ref().and_then(|rx|rx.try_recv().ok());
        if let Some(result)=result {
            self.response_rx=None;self.pending=false;
            match result {
                Ok(answer)=>{self.session.push(Message::new(MessageRole::Assistant,answer));
                    self.status=match self.store.save(&self.session){Ok(())=>"Response saved".into(),Err(e)=>format!("Response received but save failed: {e:#}")};}
                Err(error)=>self.status=format!("Inference unavailable: {error}"),
            }
        }
    }
    fn tasks(&self)->Vec<Task>{self.workspace.tasks().unwrap_or_default().into_iter().filter(|t|t.session_id==self.session.id).collect()}
    fn selected_task(&self)->Option<Task>{let tasks=self.workspace.tasks().ok()?;tasks.into_iter().find(|t|Some(t.id)==self.selected_task)}
    fn save_task(&mut self,task:&Task,action:&str) {
        match self.workspace.save_task(task) {
            Ok(())=>{self.record(action,"task",Some(task.id),&task.title);self.status="Task updated and saved".into();}
            Err(e)=>self.status=format!("Could not save task: {e:#}"),
        }
    }
    fn decide_approval(&mut self,mut approval:ApprovalRequest,decision:ApprovalDecision) {
        match approval.decide(decision,"local-user").and_then(|_|self.workspace.save_approval(&approval)) {
            Ok(())=>{self.record(if decision==ApprovalDecision::Approved{"approval.approved"}else{"approval.denied"},"approval",Some(approval.id),&approval.summary);
                self.status=format!("Decision recorded: {decision:?}. No tool was executed.");}
            Err(e)=>self.status=format!("Could not record decision: {e:#}"),
        }
    }
    fn create_task(&mut self) {
        let title=self.task_title.trim().to_owned();
        let description=self.task_description.trim().to_owned();
        if title.is_empty()||description.is_empty(){self.status="A task needs both a title and description".into();return}
        let task=Task::new(self.session.id,title,description);
        match self.workspace.save_task(&task) {
            Ok(())=>{self.selected_task=Some(task.id);self.record("task.created","task",Some(task.id),&task.title);self.task_title.clear();self.task_description.clear();self.status="Task created".into();}
            Err(e)=>self.status=format!("Could not create task: {e:#}"),
        }
    }
    fn create_plan(&mut self,task:&Task) {
        let objective=self.plan_objective.trim().to_owned();
        let title=self.plan_step_title.trim().to_owned();
        let action=self.plan_action.trim().to_owned();
        let outcome=self.plan_outcome.trim().to_owned();
        if objective.is_empty()||title.is_empty()||action.is_empty()||outcome.is_empty(){self.status="Complete the objective and all first-step fields".into();return}
        let plan=AgentPlan{id:Uuid::new_v4(),task_id:task.id,objective:objective.clone(),steps:vec![PlanStep{
            id:Uuid::new_v4(),title,action,expected_outcome:outcome,depends_on:vec![],risk:StepRisk::ReadOnly}]};
        match self.workspace.save_plan(&plan) {
            Ok(())=>{self.record("plan.created","plan",Some(plan.id),&objective);self.plan_objective.clear();self.plan_step_title.clear();self.plan_action.clear();self.plan_outcome.clear();self.status="Plan saved locally. It is not executed by this application.".into();}
            Err(e)=>self.status=format!("Could not save plan: {e:#}"),
        }
    }
}

impl eframe::App for DitchDesktop {
    fn update(&mut self,ctx:&egui::Context,_frame:&mut eframe::Frame) {
        self.poll_response();
        if self.pending {ctx.request_repaint_after(std::time::Duration::from_millis(100));}
        let tasks=self.tasks();
        let approvals=self.workspace.approvals().unwrap_or_default();
        let pending_count=approvals.iter().filter(|a|a.decision==ApprovalDecision::Pending).count();
        egui::TopBottomPanel::top("topbar").exact_height(58.0).show(ctx,|ui|{
            ui.horizontal_centered(|ui|{
                ui.add_space(10.0);
                ui.heading(egui::RichText::new("DITCH").strong().color(egui::Color32::from_rgb(105,220,190)));
                ui.label(egui::RichText::new("dGPU  /  LOCAL AGENT WORKSPACE").small().weak());
                ui.separator();
                ui.label(egui::RichText::new(self.view.label()).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    if ui.button("＋ New chat").clicked() {
                        match self.store.create(){Ok(s)=>{self.session=s.clone();self.rename_title=s.title;self.view=View::Chat;self.status="New session created".into();},
                            Err(e)=>self.status=format!("Could not create session: {e:#}")}
                    }
                    ui.label(egui::RichText::new(if self.pending{"● Working"}else{"● Local"}).color(if self.pending{egui::Color32::YELLOW}else{egui::Color32::from_rgb(105,220,190)}));
                    ui.add_space(10.0);
                });
            });
        });
        egui::SidePanel::left("navigation").resizable(true).default_width(245.0).min_width(190.0).show(ctx,|ui|{
            ui.add_space(8.0);
            ui.label(egui::RichText::new("WORKSPACE").small().weak().strong());
            for view in [View::Chat,View::Tasks,View::Plans,View::Approvals,View::Verification,View::Projects,View::Activity,View::Settings] {
                let label=if view==View::Approvals{format!("{}  {}  ({pending_count})",view.icon(),view.label())}else{format!("{}  {}",view.icon(),view.label())};
                if ui.selectable_label(self.view==view,label).clicked(){self.view=view;}
            }
            ui.add_space(12.0);ui.separator();
            ui.label(egui::RichText::new("SESSIONS").small().weak().strong());
            ui.add(egui::TextEdit::singleline(&mut self.session_query).hint_text("Search conversations…"));
            match self.store.search(&self.session_query) {
                Ok(sessions)=>for s in sessions.into_iter().take(80) {
                    ui.horizontal(|ui|{
                        if ui.selectable_label(self.session.id==s.id,egui::RichText::new(&s.title).size(13.0)).clicked()&&!self.pending {
                            self.session=s.clone();self.rename_title=s.title;self.view=View::Chat;self.status="Session opened".into();
                        }
                        if ui.small_button("×").on_hover_text("Delete session").clicked()&&!self.pending{self.confirm_delete=Some(s.id);}
                    });
                },
                Err(e)=>{ui.colored_label(egui::Color32::LIGHT_RED,format!("Session error: {e:#}"));}
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new("CURRENT SESSION").small().weak().strong());
            ui.horizontal(|ui|{
                ui.add(egui::TextEdit::singleline(&mut self.rename_title).desired_width(130.0).hint_text("Session title"));
                if ui.small_button("Save").clicked(){match self.store.rename(self.session.id,self.rename_title.clone()){
                    Ok(s)=>{self.session=s;self.status="Session renamed".into();},Err(e)=>self.status=format!("Rename failed: {e:#}")}}
            });
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min),|ui|{
                ui.separator();
                ui.label(egui::RichText::new(format!("Store · {}",self.workspace.path().display())).small().weak());
                ui.label(egui::RichText::new("Local-first · runtime independent").small().weak());
            });
        });
        egui::TopBottomPanel::bottom("statusbar").exact_height(28.0).show(ctx,|ui|{
            ui.horizontal_centered(|ui|{
                ui.label(egui::RichText::new("●").color(if self.pending{egui::Color32::YELLOW}else{egui::Color32::from_rgb(105,220,190)}));
                ui.label(egui::RichText::new(&self.status).small());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    ui.label(egui::RichText::new(format!("{} tasks · {} pending approvals",tasks.len(),pending_count)).small().weak());
                });
            });
        });
        egui::CentralPanel::default().show(ctx,|ui|{
            egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin::same(18)).show(ui,|ui|{
                match self.view {
                    View::Chat=>self.chat_view(ui),
                    View::Tasks=>self.tasks_view(ui,&tasks),
                    View::Plans=>self.plans_view(ui,&tasks),
                    View::Approvals=>self.approvals_view(ui,&approvals),
                    View::Verification=>self.verification_view(ui,&tasks),
                    View::Projects=>self.projects_view(ui),
                    View::Activity=>self.activity_view(ui),
                    View::Settings=>self.settings_view(ui),
                }
            });
        });
        if let Some(id)=self.confirm_delete {
            egui::Window::new("Delete conversation?").collapsible(false).resizable(false).show(ctx,|ui|{
                ui.label("This permanently removes the local conversation and its messages.");
                ui.horizontal(|ui|{
                    if ui.button("Delete session").clicked(){
                        match self.store.delete(id){
                            Ok(())=>{if self.session.id==id{self.session=match self.store.list().ok().and_then(|mut v|v.drain(..).next()){
                                Some(s)=>s,None=>match self.store.create(){Ok(s)=>s,Err(e)=>{self.status=format!("Deleted, but replacement failed: {e:#}");self.confirm_delete=None;return;}}};self.rename_title=self.session.title.clone();}
                                self.status="Session deleted".into();}
                            Err(e)=>self.status=format!("Delete failed: {e:#}")}
                        self.confirm_delete=None;
                    }
                    if ui.button("Keep session").clicked(){self.confirm_delete=None;}
                });
            });
        }
    }
}

impl DitchDesktop {
    fn page_title(ui:&mut egui::Ui,title:&str,subtitle:&str) {
        ui.heading(title);ui.label(egui::RichText::new(subtitle).weak());ui.add_space(14.0);
    }
    fn chat_view(&mut self,ui:&mut egui::Ui) {
        ui.horizontal(|ui|{ui.heading(&self.session.title);ui.label(egui::RichText::new(format!("{} messages",self.session.messages.len())).small().weak());});
        ui.separator();
        let available=(ui.available_height()-150.0).max(120.0);
        egui::ScrollArea::vertical().auto_shrink([false,false]).max_height(available).stick_to_bottom(true).show(ui,|ui|{
            if self.session.messages.is_empty(){
                ui.add_space(60.0);
                ui.vertical_centered(|ui|{
                    ui.heading("What are we working on?");
                    ui.label(egui::RichText::new("Send a prompt to the configured compatible inference endpoint.").weak());
                    ui.add_space(10.0);
                    ui.label("Ditch keeps conversations local and separates the UI from the host runtime.");
                });
            }
            for message in &self.session.messages {
                let (role,color)=match message.role{MessageRole::User=>("YOU",egui::Color32::from_rgb(110,190,255)),
                    MessageRole::Assistant=>("DITCH",egui::Color32::from_rgb(105,220,190)),MessageRole::System=>("SYSTEM",egui::Color32::GRAY)};
                egui::Frame::group(ui.style()).inner_margin(egui::Margin::same(12)).show(ui,|ui|{
                    ui.label(egui::RichText::new(role).strong().color(color).small());
                    ui.add(egui::Label::new(&message.content).wrap());
                });
                ui.add_space(8.0);
            }
            if self.pending{ui.horizontal(|ui|{ui.spinner();ui.label("Waiting for inference…");});}
        });
        ui.separator();
        ui.label(egui::RichText::new("MESSAGE").small().weak().strong());
        let response=ui.add_enabled(!self.pending,egui::TextEdit::multiline(&mut self.prompt).desired_rows(4)
            .hint_text("Describe a task, ask a question, or explore an idea…").desired_width(f32::INFINITY));
        if response.has_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)&&i.modifiers.ctrl){self.send();}
        ui.horizontal(|ui|{
            if ui.add_enabled(!self.pending&&!self.prompt.trim().is_empty(),egui::Button::new("Send message  ↗")).clicked(){self.send();}
            if self.pending{ui.spinner();ui.label("Request in progress");}
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.label(egui::RichText::new("Ctrl + Enter to send").small().weak());});
        });
    }
    fn tasks_view(&mut self,ui:&mut egui::Ui,tasks:&[Task]) {
        Self::page_title(ui,"Tasks","Create, organize and track local work. Tasks are records only; execution requires the separate host/runtime.");
        ui.columns(2,|columns|{
            columns[0].heading("Create task");
            columns[0].add(egui::TextEdit::singleline(&mut self.task_title).hint_text("Task title").desired_width(f32::INFINITY));
            columns[0].add(egui::TextEdit::multiline(&mut self.task_description).desired_rows(3).hint_text("What needs to be accomplished?").desired_width(f32::INFINITY));
            if columns[0].add_enabled(!self.task_title.trim().is_empty()&&!self.task_description.trim().is_empty(),egui::Button::new("＋ Create task")).clicked(){self.create_task();}
            columns[0].separator();columns[0].heading("Tasks in this session");
            egui::ScrollArea::vertical().max_height(360.0).show(&mut columns[0],|ui|{
                for task in tasks {
                    let selected=self.selected_task==Some(task.id);
                    if ui.selectable_label(selected,format!("{}  ·  {:?}",task.title,task.status)).clicked(){self.selected_task=Some(task.id);}
                }
                if tasks.is_empty(){ui.label(egui::RichText::new("No tasks yet. Create one to get started.").weak());}
            });
            columns[1].heading("Task details");
            if let Some(task)=self.selected_task().filter(|t|t.session_id==self.session.id) {
                columns[1].label(egui::RichText::new(&task.title).strong().size(18.0));
                columns[1].label(&task.description);
                columns[1].label(format!("Status: {:?}",task.status));
                columns[1].horizontal_wrapped(|ui|{
                    for (label,next) in [("Start planning",TaskStatus::Planning),("Mark running",TaskStatus::Running),("Start verification",TaskStatus::Verifying),("Complete task",TaskStatus::Completed),("Cancel",TaskStatus::Cancelled),("Fail",TaskStatus::Failed)] {
                        if task.status.can_transition_to(next)&&ui.small_button(label).clicked(){
                            let mut updated=task.clone();
                            match updated.transition(next){Ok(())=>self.save_task(&updated,"task.status_changed"),Err(e)=>self.status=format!("Transition rejected: {e:#}")}
                        }
                    }
                });
                columns[1].separator();columns[1].heading("Acceptance criteria");
                for step in &task.steps {
                    columns[1].label(format!("{} · {:?}",step.title,step.status));
                    if !step.evidence.is_empty(){for evidence in &step.evidence{columns[1].label(egui::RichText::new(format!("Evidence: {evidence}")).small().weak());}}
                    if step.status==StepStatus::Pending&&columns[1].small_button(format!("Mark passed · {}",step.title)).clicked(){
                        let mut updated=task.clone();
                        match updated.record_step_result(step.id,StepStatus::Passed,vec!["Manually verified in desktop UI".into()]){
                            Ok(())=>self.save_task(&updated,"task.step_passed"),Err(e)=>self.status=format!("Could not pass step: {e:#}")}
                    }
                }
                columns[1].horizontal(|ui|{
                    ui.add(egui::TextEdit::singleline(&mut self.criterion_title).hint_text("New acceptance criterion").desired_width(220.0));
                    if ui.add_enabled(!self.criterion_title.trim().is_empty(),egui::Button::new("＋ Add")).clicked(){
                        let mut updated=task.clone();updated.add_step(self.criterion_title.trim(),vec![]);
                        match self.workspace.save_task(&updated){Ok(())=>{self.record("task.criterion_added","task",Some(task.id),&self.criterion_title);self.criterion_title.clear();self.status="Acceptance criterion added".into();},Err(e)=>self.status=format!("Could not add criterion: {e:#}")}
                    }
                });
            }else{columns[1].label(egui::RichText::new("Select a task to inspect its details and acceptance criteria.").weak());}
        });
    }
    fn plans_view(&mut self,ui:&mut egui::Ui,tasks:&[Task]) {
        Self::page_title(ui,"Plans","Dependency-aware plans are editable, persistent specifications. Saving a plan never runs its actions.");
        let task=self.selected_task().filter(|t|t.session_id==self.session.id).or_else(||tasks.first().cloned());
        ui.horizontal(|ui|{
            ui.label("Task");
            if let Some(t)=&task{ui.label(egui::RichText::new(&t.title).strong());}else{ui.label("Create a task first");}
        });
        ui.columns(2,|columns|{
            columns[0].heading("New plan");
            columns[0].add(egui::TextEdit::singleline(&mut self.plan_objective).hint_text("Plan objective").desired_width(f32::INFINITY));
            columns[0].add(egui::TextEdit::singleline(&mut self.plan_step_title).hint_text("First step title").desired_width(f32::INFINITY));
            columns[0].add(egui::TextEdit::singleline(&mut self.plan_action).hint_text("Action description").desired_width(f32::INFINITY));
            columns[0].add(egui::TextEdit::singleline(&mut self.plan_outcome).hint_text("Expected outcome").desired_width(f32::INFINITY));
            if let Some(t)=&task{if columns[0].add_enabled(!self.plan_objective.trim().is_empty()&&!self.plan_step_title.trim().is_empty()&&!self.plan_action.trim().is_empty()&&!self.plan_outcome.trim().is_empty(),egui::Button::new("＋ Save plan")).clicked(){self.create_plan(t);}}
            columns[1].heading("Saved plans");
            egui::ScrollArea::vertical().show(&mut columns[1],|ui|{
                match self.workspace.plans(){Ok(plans)=>{
                    for plan in plans.into_iter().filter(|p|tasks.iter().any(|t|t.id==p.task_id)){
                        ui.group(|ui|{
                            ui.label(egui::RichText::new(&plan.objective).strong());
                            for (index,step) in plan.steps.iter().enumerate(){ui.label(format!("{}. {}  ·  {:?}",index+1,step.title,step.risk));ui.label(egui::RichText::new(format!("{} → {}",step.action,step.expected_outcome)).small().weak());}
                            ui.label(egui::RichText::new(format!("{} steps · task {}",plan.steps.len(),plan.task_id)).small().weak());
                        });
                    }
                },Err(e)=>{ui.colored_label(egui::Color32::LIGHT_RED,format!("Plan store error: {e:#}"));}}
            });
        });
    }
    fn approvals_view(&mut self,ui:&mut egui::Ui,approvals:&[ApprovalRequest]) {
        Self::page_title(ui,"Approvals","Review and record decisions about proposed actions. Approval records do not grant execution capability in this build.");
        let tasks=self.tasks();
        ui.columns(2,|columns|{
            columns[0].heading("Request approval");
            let task=self.selected_task().filter(|t|t.session_id==self.session.id).or_else(||tasks.first().cloned());
            if let Some(t)=&task{columns[0].label(format!("For task: {}",t.title));}else{columns[0].label("Create a task first");}
            columns[0].add(egui::TextEdit::singleline(&mut self.approval_tool).hint_text("Tool / capability name").desired_width(f32::INFINITY));
            columns[0].add(egui::TextEdit::multiline(&mut self.approval_summary).desired_rows(4).hint_text("Exact proposed action and its expected effect").desired_width(f32::INFINITY));
            if let Some(t)=&task{if columns[0].add_enabled(!self.approval_tool.trim().is_empty()&&!self.approval_summary.trim().is_empty(),egui::Button::new("＋ Record request")).clicked(){
                let a=ApprovalRequest::new(t.id,self.approval_tool.trim(),self.approval_summary.trim());
                match self.workspace.save_approval(&a){Ok(())=>{self.record("approval.requested","approval",Some(a.id),&a.summary);self.approval_tool.clear();self.approval_summary.clear();self.status="Approval request recorded".into();},Err(e)=>self.status=format!("Could not save approval: {e:#}")}
            }}
            columns[1].heading("Decision queue");
            egui::ScrollArea::vertical().show(&mut columns[1],|ui|{
                for approval in approvals {
                    ui.group(|ui|{
                        ui.horizontal(|ui|{ui.label(egui::RichText::new(&approval.tool_name).strong());ui.label(format!("{:?}",approval.decision));});
                        ui.label(&approval.summary);
                        ui.label(egui::RichText::new(format!("Task · {}",approval.task_id)).small().weak());
                        if approval.decision==ApprovalDecision::Pending{
                            ui.horizontal(|ui|{
                                if ui.button("Approve record").clicked(){self.decide_approval(approval.clone(),ApprovalDecision::Approved);}
                                if ui.button("Deny").clicked(){self.decide_approval(approval.clone(),ApprovalDecision::Denied);}
                            });
                        }else{ui.label(egui::RichText::new(format!("Decision by {}",approval.decided_by.as_deref().unwrap_or("unknown"))).small().weak());}
                    });
                }
                if approvals.is_empty(){ui.label("No approval requests recorded.");}
            });
        });
    }
    fn projects_view(&mut self,ui:&mut egui::Ui) {
        Self::page_title(ui,"Projects","Register folders to organize work. Registration does not execute code or change project files.");
        ui.columns(2,|columns|{
            columns[0].heading("Register a folder");
            columns[0].add(egui::TextEdit::singleline(&mut self.project_name).hint_text("Display name").desired_width(f32::INFINITY));
            columns[0].add(egui::TextEdit::singleline(&mut self.project_path).hint_text("Absolute folder path").desired_width(f32::INFINITY));
            if columns[0].add_enabled(!self.project_name.trim().is_empty()&&!self.project_path.trim().is_empty(),egui::Button::new("＋ Register project")).clicked(){
                let p=Project::new(self.project_name.trim(),self.project_path.trim());
                match self.workspace.save_project(&p){Ok(())=>{self.record("project.registered","project",Some(p.id),&p.name);self.project_name.clear();self.project_path.clear();self.status="Project registered".into();},Err(e)=>self.status=format!("Could not register project: {e:#}")}
            }
            columns[1].heading("Registered projects");
            match self.workspace.projects(){Ok(projects)=>for p in projects{
                columns[1].group(|ui|{
                    ui.label(egui::RichText::new(&p.name).strong());ui.label(egui::RichText::new(&p.root_path).small().weak());
                    if ui.button("Unregister").clicked(){match self.workspace.delete_project(p.id){Ok(())=>{self.record("project.unregistered","project",Some(p.id),&p.name);self.status="Project unregistered; files were not deleted".into();},Err(e)=>self.status=format!("Could not unregister: {e:#}")}}
                });
            },Err(e)=>{columns[1].colored_label(egui::Color32::LIGHT_RED,format!("Project store error: {e:#}"));}}
        });
    }
    fn activity_view(&mut self,ui:&mut egui::Ui) {
        Self::page_title(ui,"Activity","Recent local workspace events. This is an audit trail of application-recorded actions, not a security enforcement log.");
        match self.workspace.audit_events(500){
            Ok(events)=>{egui::ScrollArea::vertical().show(ui,|ui|{
                if events.is_empty(){ui.label("No activity recorded yet.");}
                for e in events{ui.group(|ui|{ui.horizontal(|ui|{ui.label(egui::RichText::new(&e.action).strong());ui.label(egui::RichText::new(format!("{} · {}",e.actor,e.entity_type)).small().weak());});
                    ui.label(&e.detail);ui.label(egui::RichText::new(format!("{} · {:?}",e.timestamp_unix_ms,e.entity_id)).small().weak());});}
            });},
            Err(e)=>{ui.colored_label(egui::Color32::LIGHT_RED,format!("Could not load activity: {e:#}"));}
        }
    }
    fn verification_view(&mut self,ui:&mut egui::Ui,tasks:&[Task]){
        Self::page_title(ui,"Verification","Record explicit check results and evidence. These are manual records; this screen does not run tests or inspect files.");
        let task=self.selected_task().filter(|t|t.session_id==self.session.id).or_else(||tasks.first().cloned());
        ui.columns(2,|columns|{
            columns[0].heading("New verification check");
            if let Some(t)=&task{columns[0].label(format!("Task: {}",t.title));}else{columns[0].label("Create a task first");}
            columns[0].add(egui::TextEdit::singleline(&mut self.verification_name).hint_text("Check name").desired_width(f32::INFINITY));
            columns[0].add(egui::TextEdit::multiline(&mut self.verification_evidence).desired_rows(4).hint_text("Evidence description: what was checked and where the result can be inspected").desired_width(f32::INFINITY));
            columns[0].checkbox(&mut self.verification_passed,"Check passed");
            if let Some(t)=&task{
                if columns[0].add_enabled(!self.verification_name.trim().is_empty()&&!self.verification_evidence.trim().is_empty(),egui::Button::new("＋ Save verification report")).clicked(){
                    let result=if self.verification_passed{CheckResult::Passed}else{CheckResult::Failed};
                    let report=VerificationReport::new(t.id,vec![VerificationCheck{id:Uuid::new_v4(),name:self.verification_name.trim().to_owned(),result,
                        evidence:vec![VerificationEvidence{kind:EvidenceKind::ManualReview,description:self.verification_evidence.trim().to_owned(),locator:None,content_digest:None}]}]);
                    match self.workspace.save_verification(&report){
                        Ok(())=>{self.record("verification.recorded","verification",Some(report.id),&self.verification_name);self.verification_name.clear();self.verification_evidence.clear();self.status=if report.is_successful(){"Passing manual verification report saved".into()}else{"Failed verification report saved".into()};},
                        Err(e)=>self.status=format!("Could not save verification: {e:#}")
                    }
                }
            }
            columns[1].heading("Saved reports");
            match self.workspace.verifications(){
                Ok(reports)=>{egui::ScrollArea::vertical().show(&mut columns[1],|ui|{
                    for report in reports.into_iter().filter(|r|tasks.iter().any(|t|t.id==r.task_id)){
                        ui.group(|ui|{
                            ui.horizontal(|ui|{ui.label(egui::RichText::new(if report.is_successful(){"PASS"}else{"REVIEW"}).strong().color(if report.is_successful(){egui::Color32::LIGHT_GREEN}else{egui::Color32::YELLOW}));ui.label(format!("{} checks",report.checks.len()));});
                            for check in &report.checks{ui.label(format!("{:?} · {}",check.result,check.name));for evidence in &check.evidence{ui.label(egui::RichText::new(&evidence.description).small().weak());}}
                        });
                    }
                });},
                Err(e)=>{columns[1].colored_label(egui::Color32::LIGHT_RED,format!("Verification store error: {e:#}"));}
            }
        });
    }
    fn settings_view(&mut self,ui:&mut egui::Ui) {
        Self::page_title(ui,"Settings & diagnostics","Application configuration and capability boundaries.");
        ui.group(|ui|{
            ui.heading("Inference endpoint");
            ui.label(format!("Configured endpoint: {}",self.client.configured_endpoint()));
            ui.label("Provider: OpenAI-compatible HTTP API");
            ui.label("The inference engine/runtime is external to this desktop application.");
        });
        ui.add_space(10.0);
        ui.group(|ui|{
            ui.heading("Local data");
            ui.label(format!("Session store: {}",self.store.root().display()));
            ui.label(format!("Workspace journal: {}",self.workspace.path().display()));
            ui.label("Sessions, tasks, plans, approvals, verification records, projects and activity are stored locally.");
        });
        ui.add_space(10.0);
        ui.group(|ui|{
            ui.heading("Current limitations");
            ui.label("This UI does not discover or pair with a host, execute tools, run plans, or authorize side effects.");
            ui.label("Approval decisions are recorded for workflow review only.");
        });
    }
}
