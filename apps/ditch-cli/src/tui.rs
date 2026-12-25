use anyhow::Result;
use crossterm::{
    event::{self,Event,KeyCode,KeyEventKind,KeyModifiers},
    execute,terminal::{disable_raw_mode,enable_raw_mode,EnterAlternateScreen,LeaveAlternateScreen},
};
use ditch_core::{
    AgentPlan,ApprovalDecision,AuditEvent,CheckResult,EvidenceKind,InferenceClient,InferenceConfig,Message,MessageRole,
    PlanStep,Project,Session,SessionStore,StepStatus,Task,TaskStatus,VerificationCheck,VerificationEvidence,
    VerificationReport,StepRisk,WorkspaceStore,
};
use ratatui::{
    layout::{Constraint,Direction,Layout},
    style::{Color,Modifier,Style},
    text::{Line,Span},
    widgets::{Block,Borders,List,ListItem,Paragraph,Wrap},
    Terminal,
};
use std::{io,sync::mpsc::{self,Receiver},time::Duration};

struct TerminalGuard;
impl TerminalGuard {
    fn enter()->Result<Self>{enable_raw_mode()?;execute!(io::stdout(),EnterAlternateScreen)?;Ok(Self)}
}
impl Drop for TerminalGuard {
    fn drop(&mut self){let _=disable_raw_mode();let _=execute!(io::stdout(),LeaveAlternateScreen);}
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum View{Chat,Tasks,Plans,Approvals,Verification,Projects,Activity}
impl View{
    fn title(self)->&'static str{match self{Self::Chat=>"CHAT",Self::Tasks=>"TASKS",Self::Plans=>"PLANS",Self::Approvals=>"APPROVALS",Self::Verification=>"VERIFY",Self::Projects=>"PROJECTS",Self::Activity=>"ACTIVITY"}}
    fn next(self)->Self{match self{Self::Chat=>Self::Tasks,Self::Tasks=>Self::Plans,Self::Plans=>Self::Approvals,Self::Approvals=>Self::Verification,Self::Verification=>Self::Projects,Self::Projects=>Self::Activity,Self::Activity=>Self::Chat}}
    fn previous(self)->Self{match self{Self::Chat=>Self::Activity,Self::Tasks=>Self::Chat,Self::Plans=>Self::Tasks,Self::Approvals=>Self::Plans,Self::Verification=>Self::Approvals,Self::Projects=>Self::Verification,Self::Activity=>Self::Projects}}
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum InputMode{Chat,Task,Criterion,PlanObjective,PlanStep,PlanAction,PlanOutcome,ProjectName,ProjectPath,VerificationName,VerificationEvidence}
pub fn run(store:SessionStore)->Result<()>{
    let _guard=TerminalGuard::enter()?;
    let mut terminal=Terminal::new(ratatui::backend::CrosstermBackend::new(io::stdout()))?;
    let mut session=match store.list()?.into_iter().next(){Some(s)=>s,None=>store.create()?};
    let workspace=WorkspaceStore::open(store.root().parent().unwrap_or(store.root()).join("workspace.jsonl"))?;
    let client=InferenceClient::new(InferenceConfig::default())?;
    let mut view=View::Chat;let mut mode=InputMode::Chat;
    let mut input=String::new();let mut plan_objective=String::new();let mut plan_step=String::new();let mut plan_action=String::new();let mut project_name=String::new();let mut verification_name=String::new();let mut status="Ready · F1–F7 navigate · Ctrl+N new session · Ctrl+T task · Ctrl+S criterion · Ctrl+L plan · Ctrl+O project · Ctrl+V verify · Enter send · Esc quit".to_owned();
    let mut pending=false;let mut response_rx:Option<Receiver<Result<String,String>>>=None;
    let mut selected_task:Option<uuid::Uuid>=None;let mut selected_approval:Option<uuid::Uuid>=None;
    let mut message_scroll=session.messages.len().saturating_sub(15) as u16;
    loop{
        if let Some(result)=response_rx.as_ref().and_then(|rx|rx.try_recv().ok()){
            response_rx=None;pending=false;
            match result{Ok(answer)=>{session.push(Message::new(MessageRole::Assistant,answer));store.save(&session)?;message_scroll=session.messages.len().saturating_sub(15) as u16;status="Response saved locally".into();},
                Err(e)=>status=format!("Inference unavailable: {e}")}
        }
        let tasks=workspace.tasks()?.into_iter().filter(|t|t.session_id==session.id).collect::<Vec<_>>();
        if selected_task.is_none()||!tasks.iter().any(|t|Some(t.id)==selected_task){selected_task=tasks.first().map(|t|t.id);}
        let approvals=workspace.approvals()?;
        let pending_approvals=approvals.iter().filter(|a|a.decision==ApprovalDecision::Pending).collect::<Vec<_>>();
        if selected_approval.is_none()||!pending_approvals.iter().any(|a|Some(a.id)==selected_approval){selected_approval=pending_approvals.first().map(|a|a.id);}
        let messages=session.messages.iter().skip(message_scroll as usize).map(|m|{
            let (label,color)=match m.role{MessageRole::User=>("YOU",Color::Cyan),MessageRole::Assistant=>("DITCH",Color::Green),MessageRole::System=>("SYSTEM",Color::Yellow)};
            ListItem::new(vec![Line::from(Span::styled(label,Style::default().fg(color).add_modifier(Modifier::BOLD))),
                Line::from(m.content.as_str()),Line::from("")])
        }).collect::<Vec<_>>();
        let task_items=tasks.iter().map(|t|ListItem::new(vec![
            Line::from(Span::styled(format!("{:?}",t.status),Style::default().fg(match t.status{TaskStatus::Completed=>Color::Green,TaskStatus::Failed|TaskStatus::Cancelled=>Color::Red,_=>Color::Yellow}))),
            Line::from(t.title.as_str())])).collect::<Vec<_>>();
        let approval_items=pending_approvals.iter().map(|a|ListItem::new(vec![
            Line::from(Span::styled(&a.tool_name,Style::default().add_modifier(Modifier::BOLD))),
            Line::from(a.summary.as_str())])).collect::<Vec<_>>();
        let events=workspace.audit_events(100)?;
        let plans=workspace.plans()?;
        let verifications=workspace.verifications()?;
        let projects=workspace.projects()?;
        terminal.draw(|frame|{
            let area=frame.area();
            let rows=Layout::default().direction(Direction::Vertical)
                .constraints([Constraint::Length(3),Constraint::Min(8),Constraint::Length(5),Constraint::Length(2)]).split(area);
            frame.render_widget(Paragraph::new(Line::from(vec![
                Span::styled(" DITCH ",Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(format!("  {}  ·  {}",view.title(),session.title)),
                Span::styled(format!("   {} messages",session.messages.len()),Style::default().fg(Color::DarkGray)),
            ])).block(Block::default().borders(Borders::BOTTOM)),rows[0]);
            let body=Layout::default().direction(Direction::Horizontal).constraints([Constraint::Percentage(27),Constraint::Percentage(73)]).split(rows[1]);
            let nav=Layout::default().direction(Direction::Vertical).constraints([Constraint::Length(3),Constraint::Min(4)]).split(body[0]);
            frame.render_widget(Paragraph::new(" F1 Chat F2 Tasks F3 Plans\n F4 Approvals F5 Verify F6 Projects F7 Log ").block(Block::default().title(" Navigate ").borders(Borders::ALL)),nav[0]);
            match view{
                View::Chat=>{
                    frame.render_widget(List::new(task_items.clone()).block(Block::default().title(" Current-session tasks ").borders(Borders::ALL)),nav[1]);
                    frame.render_widget(List::new(messages).block(Block::default().title(" Conversation ").borders(Borders::ALL)),body[1]);
                }
                View::Tasks=>{
                    let panes=Layout::default().direction(Direction::Horizontal)
                        .constraints([Constraint::Percentage(42),Constraint::Percentage(58)]).split(body[1]);
                    frame.render_widget(List::new(task_items.clone()).block(Block::default().title(" Tasks · j/k select ").borders(Borders::ALL)),panes[0]);
                    let detail=tasks.iter().find(|task|Some(task.id)==selected_task).map(|task|{
                        let mut lines=vec![Line::from(Span::styled(&task.title,Style::default().add_modifier(Modifier::BOLD))),
                            Line::from(format!("Status: {:?}",task.status)),Line::from(task.description.as_str()),Line::from(""),
                            Line::from("ACCEPTANCE CRITERIA")];
                        if task.steps.is_empty(){lines.push(Line::from("No criteria yet · Ctrl+S adds one"));}
                        for step in &task.steps{
                            lines.push(Line::from(format!("{:?} · {}",step.status,step.title)));
                            for evidence in &step.evidence{lines.push(Line::from(Span::styled(format!("  Evidence: {evidence}"),Style::default().fg(Color::DarkGray))));}
                        }
                        lines.push(Line::from(""));
                        lines.push(Line::from("p plan · s start · v verify · r pass criterion · x complete · c cancel"));
                        lines
                    }).unwrap_or_else(||vec![Line::from("Select a task to inspect its details.")]);
                    frame.render_widget(Paragraph::new(detail).wrap(Wrap{trim:false})
                        .block(Block::default().title(" Task details ").borders(Borders::ALL)),panes[1]);
                }
                View::Plans=>{
                    let items=plans.iter().filter(|p|tasks.iter().any(|task|task.id==p.task_id)).map(|p|{
                        let mut lines=vec![Line::from(Span::styled(&p.objective,Style::default().add_modifier(Modifier::BOLD)))];
                        for (i,step) in p.steps.iter().enumerate(){lines.push(Line::from(format!("{}. {} · {:?}",i+1,step.title,step.risk)));
                            lines.push(Line::from(Span::styled(format!("   {} → {}",step.action,step.expected_outcome),Style::default().fg(Color::DarkGray))));}
                        ListItem::new(lines)
                    }).collect::<Vec<_>>();
                    frame.render_widget(List::new(items).block(Block::default().title(" Saved plans · Ctrl+L creates a one-step draft ").borders(Borders::ALL)),body[1]);
                }
                View::Approvals=>{
                    frame.render_widget(List::new(approval_items).block(Block::default().title(" Pending approvals · a approve · d deny ").borders(Borders::ALL)),body[1]);
                }
                View::Verification=>{
                    let items=verifications.iter().filter(|r|tasks.iter().any(|task|task.id==r.task_id)).map(|r|{
                        let mut lines=vec![Line::from(Span::styled(if r.is_successful(){"PASS"}else{"REVIEW"},
                            Style::default().fg(if r.is_successful(){Color::Green}else{Color::Yellow})))];
                        for check in &r.checks{lines.push(Line::from(format!("{:?} · {}",check.result,check.name)));
                            for evidence in &check.evidence{lines.push(Line::from(Span::styled(evidence.description.as_str(),Style::default().fg(Color::DarkGray))));}}
                        ListItem::new(lines)
                    }).collect::<Vec<_>>();
                    frame.render_widget(List::new(items).block(Block::default().title(" Verification reports · Ctrl+V records a manual check ").borders(Borders::ALL)),body[1]);
                }
                View::Projects=>{
                    let items=projects.iter().map(|p|ListItem::new(vec![
                        Line::from(Span::styled(&p.name,Style::default().add_modifier(Modifier::BOLD))),
                        Line::from(Span::styled(p.root_path.as_str(),Style::default().fg(Color::DarkGray)))
                    ])).collect::<Vec<_>>();
                    frame.render_widget(List::new(items).block(Block::default().title(" Registered project folders · Ctrl+O adds a folder ").borders(Borders::ALL)),body[1]);
                }
                View::Activity=>{
                    let items=events.iter().map(|e|ListItem::new(vec![Line::from(Span::styled(&e.action,Style::default().fg(Color::Cyan))),
                        Line::from(e.detail.as_str())])).collect::<Vec<_>>();
                    frame.render_widget(List::new(items).block(Block::default().title(" Recent activity ").borders(Borders::ALL)),body[1]);
                }
            }
            let prompt_title=match mode{InputMode::Chat=>" Message · Enter sends · Shift+Enter newline ",InputMode::Task=>" New task title · Enter saves · Esc cancels ",InputMode::Criterion=>" Acceptance criterion · Enter saves · Esc cancels ",InputMode::PlanObjective=>" Plan objective · Enter continues ",InputMode::PlanStep=>" First step title · Enter continues ",InputMode::PlanAction=>" Step action · Enter continues ",InputMode::PlanOutcome=>" Expected outcome · Enter saves ",InputMode::ProjectName=>" Project display name · Enter continues ",InputMode::ProjectPath=>" Absolute folder path · Enter registers ",InputMode::VerificationName=>" Verification check name · Enter continues ",InputMode::VerificationEvidence=>" Evidence description · Enter saves report "};
            frame.render_widget(Paragraph::new(input.as_str()).wrap(Wrap{trim:false})
                .block(Block::default().title(prompt_title).borders(Borders::ALL)),rows[2]);
            frame.render_widget(Paragraph::new(status.as_str()).style(Style::default().fg(Color::DarkGray)),rows[3]);
        })?;
        if !event::poll(Duration::from_millis(100))?{continue}
        if let Event::Key(key)=event::read()?{
            if key.kind!=KeyEventKind::Press{continue}
            if key.code==KeyCode::Esc{if mode!=InputMode::Chat{mode=InputMode::Chat;input.clear();status="Input cancelled".into();continue}else{break}}
            if mode!=InputMode::Chat{
                match key.code{
                    KeyCode::Enter=>{
                        let value=input.trim().to_owned();
                        if value.is_empty(){status="Input cannot be empty".into();}
                        else{match mode{
                            InputMode::Task=>{
                                let task=Task::new(session.id,value,"Created from terminal workspace");
                                match workspace.save_task(&task){Ok(())=>{selected_task=Some(task.id);let _=workspace.record_event(&AuditEvent::new("local-user","task.created","task",Some(task.id),&task.title));status="Task created".into();},
                                    Err(e)=>status=format!("Could not create task: {e:#}")}
                            }
                            InputMode::Criterion=>{
                                if let Some(mut task)=tasks.iter().find(|t|Some(t.id)==selected_task).cloned(){
                                    task.add_step(value,vec![]);
                                    match workspace.save_task(&task){Ok(())=>{let _=workspace.record_event(&AuditEvent::new("local-user","task.criterion_added","task",Some(task.id),"Added acceptance criterion"));status="Acceptance criterion saved".into();},
                                        Err(e)=>status=format!("Could not save criterion: {e:#}")}
                                }else{status="Select a task first".into();}
                            }
                            InputMode::PlanObjective=>{plan_objective=value;input.clear();mode=InputMode::PlanStep;status="Enter the first step title".into();continue;}
                            InputMode::PlanStep=>{plan_step=value;input.clear();mode=InputMode::PlanAction;status="Describe the action. It will not be executed here.".into();continue;}
                            InputMode::PlanAction=>{plan_action=value;input.clear();mode=InputMode::PlanOutcome;status="Describe the expected outcome".into();continue;}
                            InputMode::PlanOutcome=>{
                                if let Some(task)=tasks.iter().find(|t|Some(t.id)==selected_task){
                                    let plan=AgentPlan{id:uuid::Uuid::new_v4(),task_id:task.id,objective:plan_objective.clone(),
                                        steps:vec![PlanStep{id:uuid::Uuid::new_v4(),title:plan_step.clone(),action:plan_action.clone(),
                                            expected_outcome:value,depends_on:vec![],risk:StepRisk::ReadOnly}]};
                                    match workspace.save_plan(&plan){
                                        Ok(())=>{let _=workspace.record_event(&AuditEvent::new("local-user","plan.created","plan",Some(plan.id),&plan.objective));status="Plan saved; no action was executed".into();},
                                        Err(e)=>status=format!("Could not save plan: {e:#}")
                                    }
                                }else{status="Create and select a task before making a plan".into();}
                                plan_objective.clear();plan_step.clear();plan_action.clear();
                            }
                            InputMode::ProjectName=>{project_name=value;input.clear();mode=InputMode::ProjectPath;status="Enter an existing absolute directory path".into();continue;}
                            InputMode::ProjectPath=>{
                                let project=Project::new(project_name.clone(),value);
                                match workspace.save_project(&project){
                                    Ok(())=>{let _=workspace.record_event(&AuditEvent::new("local-user","project.registered","project",Some(project.id),&project.name));status="Project registered locally".into();},
                                    Err(e)=>status=format!("Could not register project: {e:#}")
                                }
                                project_name.clear();
                            }
                            InputMode::VerificationName=>{verification_name=value;input.clear();mode=InputMode::VerificationEvidence;status="Describe the manual evidence for this check".into();continue;}
                            InputMode::VerificationEvidence=>{
                                if let Some(task)=tasks.iter().find(|t|Some(t.id)==selected_task){
                                    let report=VerificationReport::new(task.id,vec![VerificationCheck{id:uuid::Uuid::new_v4(),name:verification_name.clone(),
                                        result:CheckResult::Passed,evidence:vec![VerificationEvidence{kind:EvidenceKind::ManualReview,description:value,locator:None,content_digest:None}]}]);
                                    match workspace.save_verification(&report){
                                        Ok(())=>{let _=workspace.record_event(&AuditEvent::new("local-user","verification.recorded","verification",Some(report.id),&verification_name));status="Manual verification report saved".into();},
                                        Err(e)=>status=format!("Could not save verification report: {e:#}")
                                    }
                                }else{status="Create and select a task before recording verification".into();}
                                verification_name.clear();
                            }
                            InputMode::Chat=>{}
                        }}
                        input.clear();mode=InputMode::Chat;
                    }
                    KeyCode::Backspace=>{input.pop();}
                    KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL)=>input.push(c),
                    _=>{}
                }
                continue
            }
            match key.code{
                KeyCode::F(1)=>view=View::Chat,KeyCode::F(2)=>view=View::Tasks,KeyCode::F(3)=>view=View::Plans,KeyCode::F(4)=>view=View::Approvals,KeyCode::F(5)=>view=View::Verification,KeyCode::F(6)=>view=View::Projects,KeyCode::F(7)=>view=View::Activity,
                KeyCode::Tab=>view=view.next(),KeyCode::BackTab=>view=view.previous(),
                KeyCode::Char('q') if key.modifiers.contains(KeyModifiers::CONTROL)=>break,
                KeyCode::Char('n') if key.modifiers.contains(KeyModifiers::CONTROL)&&!pending=>{
                    session=store.create()?;view=View::Chat;status="New session created".into();
                }
                KeyCode::Char('p') if key.modifiers.contains(KeyModifiers::CONTROL)&&!pending=>{
                    let sessions=store.list()?;if sessions.len()>1{let current=sessions.iter().position(|s|s.id==session.id).unwrap_or(0);session=sessions[(current+1)%sessions.len()].clone();view=View::Chat;status=format!("Opened {}",session.title);}
                    else{status="No other sessions".into();}
                }
                KeyCode::Char('t') if key.modifiers.contains(KeyModifiers::CONTROL)=>{mode=InputMode::Task;view=View::Tasks;input.clear();}
                KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL)=>{mode=InputMode::Criterion;view=View::Tasks;input.clear();}
                KeyCode::Char('l') if key.modifiers.contains(KeyModifiers::CONTROL)=>{
                    if selected_task.is_some(){mode=InputMode::PlanObjective;view=View::Plans;input.clear();}
                    else{status="Create and select a task before creating a plan".into();}
                }
                KeyCode::Char('o') if key.modifiers.contains(KeyModifiers::CONTROL)=>{mode=InputMode::ProjectName;view=View::Projects;input.clear();}
                KeyCode::Char('v') if key.modifiers.contains(KeyModifiers::CONTROL)=>{
                    if selected_task.is_some(){mode=InputMode::VerificationName;view=View::Verification;input.clear();}
                    else{status="Create and select a task before recording verification".into();}
                }
                KeyCode::Char('j')|KeyCode::Down if view==View::Tasks||view==View::Approvals=>{
                    if view==View::Tasks&&!tasks.is_empty(){let i=tasks.iter().position(|t|Some(t.id)==selected_task).unwrap_or(0);selected_task=Some(tasks[(i+1)%tasks.len()].id);}
                    if view==View::Approvals&&!pending_approvals.is_empty(){let i=pending_approvals.iter().position(|a|Some(a.id)==selected_approval).unwrap_or(0);selected_approval=Some(pending_approvals[(i+1)%pending_approvals.len()].id);}
                }
                KeyCode::Char('k')|KeyCode::Up if view==View::Tasks||view==View::Approvals=>{
                    if view==View::Tasks&&!tasks.is_empty(){let i=tasks.iter().position(|t|Some(t.id)==selected_task).unwrap_or(0);selected_task=Some(tasks[if i==0{tasks.len()-1}else{i-1}].id);}
                    if view==View::Approvals&&!pending_approvals.is_empty(){let i=pending_approvals.iter().position(|a|Some(a.id)==selected_approval).unwrap_or(0);selected_approval=Some(pending_approvals[if i==0{pending_approvals.len()-1}else{i-1}].id);}
                }
                KeyCode::Char('p') if view==View::Tasks=>{
                    if let Some(mut task)=tasks.iter().find(|t|Some(t.id)==selected_task).cloned(){
                        if task.status==TaskStatus::Queued{match task.transition(TaskStatus::Planning).and_then(|_|workspace.save_task(&task)){
                            Ok(())=>status="Task moved to planning".into(),Err(e)=>status=format!("Could not update task: {e:#}")}}
                    }
                }
                KeyCode::Char('s') if view==View::Tasks=>{
                    if let Some(mut task)=tasks.iter().find(|t|Some(t.id)==selected_task).cloned(){
                        if task.status==TaskStatus::Planning{match task.transition(TaskStatus::Running).and_then(|_|workspace.save_task(&task)){
                            Ok(())=>status="Task marked running".into(),Err(e)=>status=format!("Could not update task: {e:#}")}}
                    }
                }
                KeyCode::Char('v') if view==View::Tasks=>{
                    if let Some(mut task)=tasks.iter().find(|t|Some(t.id)==selected_task).cloned(){
                        if task.status==TaskStatus::Running{match task.transition(TaskStatus::Verifying).and_then(|_|workspace.save_task(&task)){
                            Ok(())=>status="Task moved to verification".into(),Err(e)=>status=format!("Could not update task: {e:#}")}}
                    }
                }
                KeyCode::Char('x') if view==View::Tasks=>{
                    if let Some(mut task)=tasks.iter().find(|t|Some(t.id)==selected_task).cloned(){
                        if task.status==TaskStatus::Verifying{match task.transition(TaskStatus::Completed).and_then(|_|workspace.save_task(&task)){
                            Ok(())=>status="Task completed".into(),Err(e)=>status=format!("Cannot complete task: {e:#}")}}
                    }
                }
                KeyCode::Char('c') if view==View::Tasks=>{
                    if let Some(mut t)=tasks.iter().find(|t|Some(t.id)==selected_task).cloned(){if t.status==TaskStatus::Queued{match t.transition(TaskStatus::Cancelled).and_then(|_|workspace.save_task(&t)){Ok(())=>{let _=workspace.record_event(&AuditEvent::new("local-user","task.cancelled","task",Some(t.id),&t.title));status="Task cancelled".into();},Err(e)=>status=format!("Could not cancel task: {e:#}")}}else{status="Only queued tasks can be cancelled here".into();}}
                }
                KeyCode::Char('a') if view==View::Approvals=>{
                    if let Some(mut a)=approvals.iter().find(|a|Some(a.id)==selected_approval&&a.decision==ApprovalDecision::Pending).cloned(){
                        match a.decide(ApprovalDecision::Approved,"local-user").and_then(|_|workspace.save_approval(&a)){Ok(())=>{let _=workspace.record_event(&AuditEvent::new("local-user","approval.approved","approval",Some(a.id),&a.summary));status="Approval decision recorded; nothing was executed".into();},Err(e)=>status=format!("Could not save decision: {e:#}")}}
                }
                KeyCode::Char('d') if view==View::Approvals=>{
                    if let Some(mut a)=approvals.iter().find(|a|Some(a.id)==selected_approval&&a.decision==ApprovalDecision::Pending).cloned(){
                        match a.decide(ApprovalDecision::Denied,"local-user").and_then(|_|workspace.save_approval(&a)){Ok(())=>{let _=workspace.record_event(&AuditEvent::new("local-user","approval.denied","approval",Some(a.id),&a.summary));status="Approval denied".into();},Err(e)=>status=format!("Could not save decision: {e:#}")}}
                }
                KeyCode::Char('r') if view==View::Tasks=>{
                    if let Some(mut t)=tasks.iter().find(|t|Some(t.id)==selected_task).cloned(){
                        if let Some(step)=t.steps.iter().find(|s|s.status==StepStatus::Pending).cloned(){
                            match t.record_step_result(step.id,StepStatus::Passed,vec!["Manually marked passed in TUI".into()]).and_then(|_|workspace.save_task(&t)){
                                Ok(())=>{let _=workspace.record_event(&AuditEvent::new("local-user","task.step_passed","task",Some(t.id),&step.title));status="Acceptance criterion marked passed".into();},
                                Err(e)=>status=format!("Could not update criterion: {e:#}")}
                        }else{status="No pending criterion to mark passed".into();}
                    }
                }
                KeyCode::Char('n') if view==View::Tasks=>{mode=InputMode::Criterion;input.clear();}
                KeyCode::Char('g') if view==View::Chat=>message_scroll=0,
                KeyCode::Char('G') if view==View::Chat=>message_scroll=session.messages.len().saturating_sub(20) as u16,
                KeyCode::Up if view==View::Chat=>message_scroll=message_scroll.saturating_sub(1),
                KeyCode::Down if view==View::Chat=>message_scroll=(message_scroll+1).min(session.messages.len().saturating_sub(1) as u16),
                KeyCode::Enter if view==View::Chat&&!pending=>{
                    let prompt=input.trim().to_owned();if prompt.is_empty(){continue}
                    input.clear();session.push(Message::new(MessageRole::User,prompt));store.save(&session)?;message_scroll=session.messages.len().saturating_sub(15) as u16;
                    let client=client.clone();let history=session.messages.clone();let(tx,rx)=mpsc::channel();response_rx=Some(rx);pending=true;status="Waiting for inference…".into();
                    std::thread::spawn(move||{let result=tokio::runtime::Builder::new_current_thread().enable_all().build()
                        .map_err(|e|format!("Could not initialize request executor: {e}"))
                        .and_then(|rt|rt.block_on(client.complete(&history)).map_err(|e|format!("{e:#}")));let _=tx.send(result);});
                }
                KeyCode::Char(c) if view==View::Chat&&!pending&&!key.modifiers.contains(KeyModifiers::CONTROL)=>input.push(c),
                KeyCode::Backspace if view==View::Chat&&!pending=>{input.pop();}
                _=>{}
            }
        }
    }
    Ok(())
}
