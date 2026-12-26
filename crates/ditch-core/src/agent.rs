use crate::{
    session::now_ms, tool_schemas, AgentMode, Approval, InferenceClient, Message, MessageMeta,
    MessagePart, MessageRole, PendingApproval, ServerEvent, SessionStore, StreamEvent, ToolAction,
    ToolCallStatus, ToolExecutor,
};
use anyhow::{Context, Result};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const MAX_AGENT_STEPS: usize = 12;
const APPROVAL_TTL_MS: u128 = 120_000;

pub trait AgentHost: Send + Sync {
    fn emit(&self, event: ServerEvent);
    fn request_approval(
        &self,
        approval: PendingApproval,
        cancel: CancellationToken,
    ) -> impl std::future::Future<Output = bool> + Send;
}

#[allow(clippy::too_many_arguments)]
pub async fn run_agent_turn<H: AgentHost>(
    host: &H,
    store: &SessionStore,
    client: &InferenceClient,
    tools: &ToolExecutor,
    session_id: Uuid,
    model_override: Option<String>,
    mode: AgentMode,
    cancel: CancellationToken,
) -> Result<()> {
    let schemas = tool_schemas(mode == AgentMode::Build);
    let mut system_prompt = match mode {
        AgentMode::Build => {
            "You are Ditch dGPU, a concise local-first engineering agent. Use tools to inspect and edit the workspace. Keep edits minimal and verify with tests when relevant.".to_owned()
        }
        AgentMode::Plan => {
            "You are Ditch dGPU in Plan mode. Inspect the workspace with read-only tools and present a concise, concrete plan. Do not attempt to modify files or run commands.".to_owned()
        }
    };
    if let Some(agents_md) = crate::load_agents_md(tools.root()) {
        system_prompt.push_str("\n\n--- Workspace Rules (AGENTS.md) ---\n");
        system_prompt.push_str(&agents_md);
    }
    let skills = crate::discover_skills(tools.root());
    if !skills.is_empty() {
        system_prompt.push_str("\n\n--- Available Skills ---\n");
        for sk in skills {
            system_prompt.push_str(&format!(
                "- {} ({}): {}\n",
                sk.name, sk.path, sk.description
            ));
        }
    }

    for _step in 0..MAX_AGENT_STEPS {
        if cancel.is_cancelled() {
            host.emit(ServerEvent::Error {
                session_id: Some(session_id),
                message: "Cancelled by user.".into(),
            });
            break;
        }

        let session = store
            .load(session_id)
            .context("loading session for agent step")?;
        let mut history = Vec::with_capacity(session.messages.len() + 1);
        history.push(Message::new(MessageRole::System, system_prompt.as_str()));
        history.extend(session.messages.clone());

        let assistant_id = Uuid::new_v4();
        let active_model = model_override
            .clone()
            .or_else(|| session.model.clone())
            .unwrap_or_else(|| client.config().model.clone());

        let summary = match client
            .stream_complete(
                &history,
                Some(&active_model),
                &schemas,
                cancel.clone(),
                |ev| match ev {
                    StreamEvent::TextDelta(delta) => host.emit(ServerEvent::MessageDelta {
                        session_id,
                        message_id: assistant_id,
                        delta,
                    }),
                    StreamEvent::ReasoningDelta(delta) => host.emit(ServerEvent::ReasoningDelta {
                        session_id,
                        message_id: assistant_id,
                        delta,
                    }),
                    StreamEvent::Usage(_) => {}
                },
            )
            .await
        {
            Ok(s) => s,
            Err(err) => {
                let msg = format!("{err:#}");
                let mut session = store.load(session_id)?;
                let error_msg = Message::assistant_with_parts(
                    vec![MessagePart::Error {
                        message: msg.clone(),
                    }],
                    MessageMeta {
                        model: Some(active_model),
                        ..Default::default()
                    },
                );
                session.push(error_msg);
                store.save(&session)?;
                host.emit(ServerEvent::Error {
                    session_id: Some(session_id),
                    message: msg,
                });
                return Ok(());
            }
        };

        let mut parts = Vec::new();
        let reasoning_len = summary.reasoning.len();
        if !summary.reasoning.is_empty() {
            parts.push(MessagePart::Reasoning {
                text: summary.reasoning,
            });
        }
        if !summary.text.is_empty() {
            parts.push(MessagePart::Text { text: summary.text });
        }

        let mut tool_results: Vec<(String, String)> = Vec::new();
        for tc in &summary.tool_calls {
            let call_id = if tc.id.is_empty() {
                Uuid::new_v4().to_string()
            } else {
                tc.id.clone()
            };
            let parsed = ToolAction::parse(&tc.name, &tc.arguments);
            let started = Instant::now();

            let (status, output, diff) = match parsed {
                Err(err) => (ToolCallStatus::Failed, Some(format!("{err:#}")), None),
                Ok(action) if mode == AgentMode::Plan && action.requires_approval() => (
                    ToolCallStatus::Denied,
                    Some("Blocked in Plan mode. Switch to Build mode to make changes.".into()),
                    None,
                ),
                Ok(action) => {
                    let approval = if action.requires_approval() {
                        let req = PendingApproval {
                            id: Uuid::new_v4(),
                            session_id,
                            tool_call_id: call_id.clone(),
                            tool_name: action.name().into(),
                            summary: action.summary(),
                            args_json: tc.arguments.clone(),
                            args_sha256: action.args_sha256(),
                            diff_preview: tools.preview_diff(&action),
                            expires_at_unix_ms: now_ms() + APPROVAL_TTL_MS,
                        };
                        host.emit(ServerEvent::ToolUpdated {
                            session_id,
                            message_id: assistant_id,
                            tool_call_id: call_id.clone(),
                            name: tc.name.clone(),
                            args_json: tc.arguments.clone(),
                            status: ToolCallStatus::AwaitingApproval,
                            output: None,
                            diff: req.diff_preview.clone(),
                            duration_ms: None,
                        });
                        if host.request_approval(req, cancel.clone()).await {
                            Approval::Approved
                        } else {
                            Approval::Denied
                        }
                    } else {
                        Approval::NotRequired
                    };

                    if approval == Approval::Denied {
                        (ToolCallStatus::Denied, Some("Denied by user.".into()), None)
                    } else {
                        host.emit(ServerEvent::ToolUpdated {
                            session_id,
                            message_id: assistant_id,
                            tool_call_id: call_id.clone(),
                            name: tc.name.clone(),
                            args_json: tc.arguments.clone(),
                            status: ToolCallStatus::Running,
                            output: None,
                            diff: None,
                            duration_ms: None,
                        });
                        match tools.execute_async(action, approval, cancel.clone()).await {
                            Ok(res) => (ToolCallStatus::Succeeded, Some(res.content), res.diff),
                            Err(err) => (ToolCallStatus::Failed, Some(format!("{err:#}")), None),
                        }
                    }
                }
            };

            let duration_ms = started.elapsed().as_millis() as u64;
            host.emit(ServerEvent::ToolUpdated {
                session_id,
                message_id: assistant_id,
                tool_call_id: call_id.clone(),
                name: tc.name.clone(),
                args_json: tc.arguments.clone(),
                status,
                output: output.clone(),
                diff: diff.clone(),
                duration_ms: Some(duration_ms),
            });

            parts.push(MessagePart::ToolCall {
                id: call_id.clone(),
                name: tc.name.clone(),
                args_json: tc.arguments.clone(),
                status,
                output: output.clone(),
                diff,
                duration_ms: Some(duration_ms),
            });
            tool_results.push((call_id, output.unwrap_or_default()));
        }

        let meta = MessageMeta {
            model: Some(active_model),
            prompt_tokens: summary.usage.prompt_tokens,
            completion_tokens: summary.usage.completion_tokens,
            reasoning_tokens: if reasoning_len > 0 {
                Some((reasoning_len as u64).div_ceil(4))
            } else {
                None
            },
            tokens_per_sec: summary.tokens_per_sec,
            duration_ms: Some(summary.duration_ms),
            ..Default::default()
        };

        let mut assistant_msg = Message::assistant_with_parts(parts.clone(), meta.clone());
        assistant_msg.id = assistant_id;

        let mut session = store.load(session_id)?;
        session.push(assistant_msg);
        for (call_id, content) in &tool_results {
            session.push(Message::tool_result(call_id.clone(), content.clone()));
        }
        store.save(&session)?;

        host.emit(ServerEvent::MessageCompleted {
            session_id,
            message_id: assistant_id,
            parts,
            meta,
        });

        if tool_results.is_empty() {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    Ok(())
}
