use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::backend::app_server::WorkspaceSession;
use crate::backend::events::AppServerEvent;
use crate::engine::error_mapper::extract_error_message;
use crate::session_management::{self, AutoSessionMetadata};
use crate::state::AppState;

pub(crate) fn normalize_custom_spec_root(custom_spec_root: Option<&str>) -> Option<String> {
    let trimmed = custom_spec_root?.trim();
    if trimmed.is_empty() {
        return None;
    }
    if !Path::new(trimmed).is_absolute() {
        return None;
    }
    Some(trimmed.to_string())
}

struct BackgroundCallbackGuard {
    session: std::sync::Arc<WorkspaceSession>,
    thread_id: String,
    mirror_events: bool,
    active: bool,
}

impl BackgroundCallbackGuard {
    fn new(
        session: std::sync::Arc<WorkspaceSession>,
        thread_id: String,
        mirror_events: bool,
    ) -> Self {
        Self {
            session,
            thread_id,
            mirror_events,
            active: true,
        }
    }

    async fn cleanup(&mut self) {
        if !self.active {
            return;
        }
        self.active = false;
        let mut callbacks = self.session.background_thread_callbacks.lock().await;
        callbacks.remove(&self.thread_id);
        drop(callbacks);
        if self.mirror_events {
            self.session
                .set_background_thread_event_mirroring(&self.thread_id, false)
                .await;
        }
    }
}

fn string_field(value: &Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(text) = value.get(*key).and_then(|candidate| candidate.as_str()) {
            return Some(text.to_string());
        }
    }
    None
}

fn text_from_content_value(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        return Some(text.to_string()).filter(|candidate| !candidate.trim().is_empty());
    }

    if let Some(items) = value.as_array() {
        let text = items
            .iter()
            .filter_map(text_from_content_value)
            .collect::<Vec<_>>()
            .join("");
        return Some(text).filter(|candidate| !candidate.trim().is_empty());
    }

    let item = value.as_object()?;
    string_field(
        value,
        &[
            "delta",
            "text",
            "output_text",
            "outputText",
            "content",
            "summary",
        ],
    )
    .or_else(|| item.get("content").and_then(text_from_content_value))
    .or_else(|| item.get("parts").and_then(text_from_content_value))
    .or_else(|| item.get("output").and_then(text_from_content_value))
    .filter(|candidate| !candidate.trim().is_empty())
}

fn collect_agent_message_texts(value: &Value, output: &mut Vec<String>) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_agent_message_texts(item, output);
            }
        }
        Value::Object(item) => {
            if is_agent_message_item(value) {
                if let Some(text) = text_from_content_value(value) {
                    output.push(text);
                }
                return;
            }

            for key in [
                "item", "message", "turn", "result", "output", "items", "messages",
            ] {
                if let Some(next) = item.get(key) {
                    collect_agent_message_texts(next, output);
                }
            }
        }
        _ => {}
    }
}

fn build_internal_collaboration_mode(
    instructions: &str,
    model: Option<&str>,
    effort: Option<&str>,
) -> Option<Value> {
    let model = model.map(str::trim).filter(|value| !value.is_empty())?;
    let mut settings = serde_json::Map::new();
    settings.insert(
        "developer_instructions".to_string(),
        Value::String(instructions.to_string()),
    );
    settings.insert("model".to_string(), Value::String(model.to_string()));
    if let Some(effort) = effort.map(str::trim).filter(|value| !value.is_empty()) {
        settings.insert(
            "reasoning_effort".to_string(),
            Value::String(effort.to_string()),
        );
    }
    Some(json!({
        "mode": "default",
        "settings": Value::Object(settings),
    }))
}

fn extract_agent_message_collection_text(value: &Value) -> Option<String> {
    let mut chunks = Vec::new();
    collect_agent_message_texts(value, &mut chunks);
    let text = chunks
        .into_iter()
        .map(|chunk| chunk.trim().to_string())
        .filter(|chunk| !chunk.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    Some(text).filter(|candidate| !candidate.trim().is_empty())
}

fn extract_codex_text_delta(event: &Value) -> Option<String> {
    let method = event.get("method").and_then(|value| value.as_str())?;
    let is_agent_delta = matches!(
        method,
        "item/agentMessage/delta"
            | "item/agentMessage/textDelta"
            | "item/agentMessage/text/delta"
            | "text:delta"
            | "text/delta"
    );
    if !is_agent_delta {
        return None;
    }

    let params = event.get("params")?;
    string_field(
        params,
        &["delta", "text", "output_text", "outputText", "content"],
    )
    .or_else(|| params.get("part").and_then(text_from_content_value))
    .or_else(|| params.get("item").and_then(text_from_content_value))
    .or_else(|| params.get("message").and_then(text_from_content_value))
    .or_else(|| params.get("content").and_then(text_from_content_value))
}

fn is_agent_message_item(item: &Value) -> bool {
    let item_type = item
        .get("type")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(
        item_type.as_str(),
        "agentmessage" | "agent_message" | "assistantmessage" | "assistant_message"
    ) {
        return true;
    }

    let role = item
        .get("role")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    role == "assistant" && (item_type.is_empty() || item_type == "message")
}

fn extract_agent_message_snapshot_text(event: &Value) -> Option<String> {
    let method = event.get("method").and_then(|value| value.as_str())?;
    if !matches!(method, "item/updated" | "item/completed") {
        return None;
    }

    let item = event.get("params").and_then(|params| params.get("item"))?;
    if !is_agent_message_item(item) {
        return None;
    }
    text_from_content_value(item)
}

fn extract_turn_completed_text(event: &Value) -> Option<String> {
    let method = event.get("method").and_then(|value| value.as_str())?;
    if method != "turn/completed" {
        return None;
    }

    let params = event.get("params")?;
    string_field(
        params,
        &["text", "summary", "output_text", "outputText", "content"],
    )
    .or_else(|| extract_agent_message_collection_text(params))
    .or_else(|| params.get("result").and_then(text_from_content_value))
    .or_else(|| {
        params
            .get("turn")
            .and_then(extract_agent_message_collection_text)
    })
    .or_else(|| {
        params
            .get("result")
            .and_then(extract_agent_message_collection_text)
    })
    .or_else(|| {
        params
            .get("items")
            .and_then(extract_agent_message_collection_text)
    })
    .or_else(|| params.get("output").and_then(text_from_content_value))
    .or_else(|| params.get("content").and_then(text_from_content_value))
    .filter(|text| !text.trim().is_empty())
}

pub(crate) async fn run_codex_prompt_sync(
    workspace_id: &str,
    text: &str,
    model: Option<String>,
    effort: Option<String>,
    access_mode: Option<String>,
    custom_spec_root: Option<String>,
    auto_session: Option<AutoSessionMetadata>,
    app: &AppHandle,
    state: &AppState,
) -> Result<String, String> {
    crate::codex::ensure_codex_session(workspace_id, state, app).await?;

    let session = {
        let sessions = state.sessions.lock().await;
        sessions
            .get(workspace_id)
            .ok_or("workspace not connected")?
            .clone()
    };

    let thread_result = session
        .send_request(
            "thread/start",
            json!({
                "cwd": session.entry.path,
                "approvalPolicy": "never"
            }),
        )
        .await?;

    if thread_result.get("error").is_some() {
        return Err(extract_error_message(
            thread_result.get("error"),
            "Unknown error starting Codex thread",
        ));
    }

    let helper_thread_id = thread_result
        .get("result")
        .and_then(|r| r.get("threadId"))
        .or_else(|| {
            thread_result
                .get("result")
                .and_then(|r| r.get("thread"))
                .and_then(|t| t.get("id"))
        })
        .or_else(|| thread_result.get("threadId"))
        .or_else(|| thread_result.get("thread").and_then(|t| t.get("id")))
        .and_then(|value| value.as_str())
        .ok_or_else(|| "Failed to get thread id for Codex prompt".to_string())?
        .to_string();

    if let Some(metadata) = auto_session.clone() {
        let _ = session_management::record_auto_session_metadata_core(
            &state.workspaces,
            state.storage_path.as_path(),
            workspace_id.to_string(),
            helper_thread_id.clone(),
            metadata,
        )
        .await;
    }

    let _ = app.emit(
        "app-server-event",
        AppServerEvent {
            workspace_id: workspace_id.to_string(),
            message: json!({
                "method": "codex/backgroundThread",
                "params": {
                    "threadId": helper_thread_id,
                    "action": "hide"
                }
            }),
        },
    );

    let (tx, mut rx) = mpsc::unbounded_channel::<Value>();
    {
        let mut callbacks = session.background_thread_callbacks.lock().await;
        callbacks.insert(helper_thread_id.clone(), tx);
    }
    let mut callback_guard =
        BackgroundCallbackGuard::new(session.clone(), helper_thread_id.clone(), false);

    let access_mode = access_mode.unwrap_or_else(|| "read-only".to_string());
    let mut writable_roots = vec![session.entry.path.clone()];
    if let Some(spec_root) = custom_spec_root {
        if !spec_root.is_empty()
            && spec_root != session.entry.path
            && !writable_roots.iter().any(|root| root == &spec_root)
        {
            writable_roots.push(spec_root);
        }
    }
    let sandbox_policy = match access_mode.as_str() {
        "full-access" => json!({ "type": "dangerFullAccess" }),
        "current" => json!({
            "type": "workspaceWrite",
            "writableRoots": writable_roots,
            "networkAccess": true
        }),
        _ => json!({ "type": "readOnly" }),
    };
    let turn_result = session
        .send_request(
            "turn/start",
            json!({
                "threadId": helper_thread_id,
                "input": [{ "type": "text", "text": text }],
                "cwd": session.entry.path,
                "approvalPolicy": "never",
                "sandboxPolicy": sandbox_policy,
                "model": model,
                "effort": effort,
            }),
        )
        .await;

    let turn_result = match turn_result {
        Ok(result) => result,
        Err(error) => {
            callback_guard.cleanup().await;
            let _ = session
                .send_request(
                    "thread/archive",
                    json!({ "threadId": helper_thread_id.as_str() }),
                )
                .await;
            return Err(error);
        }
    };

    if turn_result.get("error").is_some() {
        callback_guard.cleanup().await;
        let _ = session
            .send_request(
                "thread/archive",
                json!({ "threadId": helper_thread_id.as_str() }),
            )
            .await;
        return Err(extract_error_message(
            turn_result.get("error"),
            "Unknown error starting Codex turn",
        ));
    }

    let mut response_text = String::new();
    let collect_result = timeout(Duration::from_secs(600), async {
        while let Some(event) = rx.recv().await {
            let method = event.get("method").and_then(|m| m.as_str()).unwrap_or("");
            if let Some(delta) = extract_codex_text_delta(&event) {
                response_text.push_str(&delta);
                continue;
            }
            match method {
                "item/updated" | "item/completed" => {
                    if let Some(snapshot_text) = extract_agent_message_snapshot_text(&event) {
                        response_text = snapshot_text;
                    }
                }
                "turn/completed" => {
                    if response_text.trim().is_empty() {
                        if let Some(result_text) = extract_turn_completed_text(&event) {
                            response_text = result_text;
                        }
                    }
                    break;
                }
                "turn/error" => {
                    return Err(extract_error_message(
                        event.get("params").and_then(|params| params.get("error")),
                        "Unknown Codex turn error",
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    })
    .await;

    callback_guard.cleanup().await;

    let _ = session
        .send_request("thread/archive", json!({ "threadId": helper_thread_id }))
        .await;

    match collect_result {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return Err(error),
        Err(_) => return Err("Timeout waiting for Codex response".to_string()),
    }

    let trimmed = response_text.trim().to_string();
    if trimmed.is_empty() {
        return Err("Codex returned empty response".to_string());
    }
    Ok(trimmed)
}

/// Run a Codex turn on an existing, user-addressable thread and wait for the
/// final assistant text. Unlike `run_codex_prompt_sync`, this keeps the thread
/// alive and visible so TeamRun participants can return to their own history.
pub(crate) async fn run_codex_prompt_on_thread_sync(
    workspace_id: &str,
    thread_id: &str,
    text: &str,
    internal_instructions: Option<&str>,
    model: Option<String>,
    effort: Option<String>,
    access_mode: Option<String>,
    response_timeout: Duration,
    app: &AppHandle,
    state: &AppState,
) -> Result<String, String> {
    crate::codex::ensure_codex_session(workspace_id, state, app).await?;
    let session = {
        let sessions = state.sessions.lock().await;
        sessions
            .get(workspace_id)
            .ok_or("workspace not connected")?
            .clone()
    };
    // Team participants can outlive a Workspace App Server process. Reattach
    // the persisted Codex thread before issuing the background turn.
    crate::shared::codex_core::confirm_thread_ready_after_start_core(
        &state.sessions,
        workspace_id.to_string(),
        None,
        thread_id.to_string(),
    )
    .await?;
    let mut effective_model = model.and_then(|value| {
        let trimmed = value.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    });
    if effective_model.is_none() {
        effective_model = crate::codex::resolve_workspace_fallback_model(state, workspace_id).await;
    }

    let (tx, mut rx) = mpsc::unbounded_channel::<Value>();
    {
        let mut callbacks = session.background_thread_callbacks.lock().await;
        if callbacks.contains_key(thread_id) {
            return Err(format!("Thread is already running: {thread_id}"));
        }
        callbacks.insert(thread_id.to_string(), tx);
    }
    session
        .set_background_thread_event_mirroring(thread_id, true)
        .await;
    let mut callback_guard =
        BackgroundCallbackGuard::new(session.clone(), thread_id.to_string(), true);

    let sandbox_policy = match access_mode.as_deref().unwrap_or("read-only") {
        "full-access" => json!({ "type": "dangerFullAccess" }),
        "current" => json!({
            "type": "workspaceWrite",
            "writableRoots": [session.entry.path.clone()],
            "networkAccess": true
        }),
        _ => json!({ "type": "readOnly" }),
    };
    let collaboration_mode = internal_instructions
        .filter(|instructions| {
            session.collaboration_mode_supported() && !instructions.trim().is_empty()
        })
        .and_then(|instructions| {
            build_internal_collaboration_mode(
                instructions,
                effective_model.as_deref(),
                effort.as_deref(),
            )
        });
    let input_text = match internal_instructions {
        Some(instructions) if !instructions.trim().is_empty() && collaboration_mode.is_none() => {
            format!("{instructions}\n\nUser request:\n{text}")
        }
        _ => text.to_string(),
    };
    let mut turn_params = json!({
        "threadId": thread_id,
        "input": [{ "type": "text", "text": input_text }],
        "cwd": session.entry.path,
        "approvalPolicy": "never",
        "sandboxPolicy": sandbox_policy,
        "model": effective_model,
        "effort": effort,
    });
    if let Some(collaboration_mode) = collaboration_mode {
        turn_params["collaborationMode"] = collaboration_mode;
    }
    let turn_result = session.send_request("turn/start", turn_params).await;

    let turn_result = match turn_result {
        Ok(result) => result,
        Err(error) => {
            callback_guard.cleanup().await;
            return Err(error);
        }
    };
    if turn_result.get("error").is_some() {
        callback_guard.cleanup().await;
        return Err(extract_error_message(
            turn_result.get("error"),
            "Unknown error starting Codex team turn",
        ));
    }

    let mut response_text = String::new();
    let collect_result = timeout(response_timeout, async {
        while let Some(event) = rx.recv().await {
            let method = event.get("method").and_then(|m| m.as_str()).unwrap_or("");
            if let Some(delta) = extract_codex_text_delta(&event) {
                response_text.push_str(&delta);
                continue;
            }
            match method {
                "item/updated" | "item/completed" => {
                    if let Some(snapshot_text) = extract_agent_message_snapshot_text(&event) {
                        response_text = snapshot_text;
                    }
                }
                "turn/completed" => {
                    if response_text.trim().is_empty() {
                        if let Some(result_text) = extract_turn_completed_text(&event) {
                            response_text = result_text;
                        }
                    }
                    break;
                }
                "turn/error" => {
                    return Err(extract_error_message(
                        event.get("params").and_then(|params| params.get("error")),
                        "Unknown Codex team turn error",
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    })
    .await;
    callback_guard.cleanup().await;

    match collect_result {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return Err(error),
        Err(_) => {
            return Err(format!(
                "Timeout waiting for Codex team response after {} seconds",
                response_timeout.as_secs()
            ))
        }
    }
    let trimmed = response_text.trim().to_string();
    if trimmed.is_empty() {
        return Err("Codex team participant returned an empty response".to_string());
    }
    Ok(trimmed)
}

#[cfg(test)]
mod tests {
    use super::{
        build_internal_collaboration_mode, extract_agent_message_snapshot_text,
        extract_codex_text_delta, extract_turn_completed_text,
    };
    use serde_json::json;

    #[test]
    fn extracts_codex_agent_message_delta_aliases() {
        for method in [
            "item/agentMessage/delta",
            "item/agentMessage/textDelta",
            "item/agentMessage/text/delta",
        ] {
            let event = json!({
                "method": method,
                "params": {
                    "threadId": "thread-1",
                    "delta": "hello"
                }
            });
            assert_eq!(extract_codex_text_delta(&event), Some("hello".to_string()));
        }

        let nested = json!({
            "method": "item/agentMessage/textDelta",
            "params": {
                "threadId": "thread-1",
                "item": {
                    "text": "nested text"
                }
            }
        });
        assert_eq!(
            extract_codex_text_delta(&nested),
            Some("nested text".to_string())
        );
    }

    #[test]
    fn extracts_completed_agent_message_snapshot_text() {
        let event = json!({
            "method": "item/completed",
            "params": {
                "threadId": "thread-1",
                "item": {
                    "id": "item-1",
                    "type": "agentMessage",
                    "text": "{\"nodes\":[]}"
                }
            }
        });

        assert_eq!(
            extract_agent_message_snapshot_text(&event),
            Some("{\"nodes\":[]}".to_string())
        );
    }

    #[test]
    fn extracts_updated_agent_message_content_array_text() {
        let event = json!({
            "method": "item/updated",
            "params": {
                "threadId": "thread-1",
                "item": {
                    "id": "item-1",
                    "type": "message",
                    "role": "assistant",
                    "content": [
                        { "type": "output_text", "text": "{\"profile\":" },
                        { "type": "output_text", "text": "{}}" }
                    ]
                }
            }
        });

        assert_eq!(
            extract_agent_message_snapshot_text(&event),
            Some("{\"profile\":{}}".to_string())
        );
    }

    #[test]
    fn extracts_completed_assistant_message_snapshot_text_aliases() {
        let event = json!({
            "method": "item/completed",
            "params": {
                "threadId": "thread-1",
                "item": {
                    "id": "item-1",
                    "type": "assistantMessage",
                    "content": [{ "type": "output_text", "text": "assistant snapshot" }]
                }
            }
        });

        assert_eq!(
            extract_agent_message_snapshot_text(&event),
            Some("assistant snapshot".to_string())
        );
    }

    #[test]
    fn ignores_completed_tool_snapshots_as_assistant_text() {
        let event = json!({
            "method": "item/completed",
            "params": {
                "threadId": "thread-1",
                "item": {
                    "id": "tool-1",
                    "type": "toolCall",
                    "text": "not assistant text"
                }
            }
        });

        assert_eq!(extract_agent_message_snapshot_text(&event), None);
    }

    #[test]
    fn extracts_turn_completed_result_text_as_last_resort() {
        let event = json!({
            "method": "turn/completed",
            "params": {
                "threadId": "thread-1",
                "result": {
                    "summary": "final summary"
                }
            }
        });

        assert_eq!(
            extract_turn_completed_text(&event),
            Some("final summary".to_string())
        );
    }

    #[test]
    fn extracts_turn_completed_output_array_text_as_last_resort() {
        let event = json!({
            "method": "turn/completed",
            "params": {
                "threadId": "thread-1",
                "output": [
                    {
                        "type": "message",
                        "role": "assistant",
                        "content": [
                            { "type": "output_text", "text": "{\"nodes\":" },
                            { "type": "output_text", "text": "[]}" }
                        ]
                    }
                ]
            }
        });

        assert_eq!(
            extract_turn_completed_text(&event),
            Some("{\"nodes\":[]}".to_string())
        );
    }

    #[test]
    fn extracts_turn_completed_turn_items_agent_message_text() {
        let event = json!({
            "method": "turn/completed",
            "params": {
                "threadId": "thread-1",
                "turn": {
                    "id": "turn-1",
                    "status": "completed",
                    "items": [
                        { "type": "userMessage", "text": "do not use this prompt" },
                        {
                            "type": "agentMessage",
                            "text": "{\"nodes\":[{\"id\":\"project-core\"}]}"
                        }
                    ]
                }
            }
        });

        assert_eq!(
            extract_turn_completed_text(&event),
            Some("{\"nodes\":[{\"id\":\"project-core\"}]}".to_string())
        );
    }

    #[test]
    fn extracts_turn_completed_result_turn_assistant_content_text() {
        let event = json!({
            "method": "turn/completed",
            "params": {
                "threadId": "thread-1",
                "result": {
                    "turn": {
                        "items": [
                            {
                                "role": "assistant",
                                "type": "message",
                                "content": [
                                    { "type": "output_text", "text": "{\"profile\":" },
                                    { "type": "output_text", "text": "{}}" }
                                ]
                            }
                        ]
                    }
                }
            }
        });

        assert_eq!(
            extract_turn_completed_text(&event),
            Some("{\"profile\":{}}".to_string())
        );
    }

    #[test]
    fn turn_completed_items_do_not_treat_user_text_as_assistant_output() {
        let event = json!({
            "method": "turn/completed",
            "params": {
                "threadId": "thread-1",
                "turn": {
                    "items": [
                        { "type": "userMessage", "text": "user prompt" },
                        { "type": "toolCall", "output": "tool output" }
                    ]
                }
            }
        });

        assert_eq!(extract_turn_completed_text(&event), None);
    }

    #[test]
    fn internal_collaboration_mode_is_disabled_without_a_model() {
        assert!(build_internal_collaboration_mode("Leader policy", None, None).is_none());
    }

    #[test]
    fn internal_collaboration_mode_contains_required_model() {
        let payload = build_internal_collaboration_mode("Leader policy", Some("gpt-5.6-sol"), None)
            .expect("model-backed collaboration mode");

        assert_eq!(
            payload["settings"]["developer_instructions"],
            "Leader policy"
        );
        assert_eq!(payload["settings"]["model"], "gpt-5.6-sol");
        assert!(payload["settings"].get("reasoning_effort").is_none());
    }
}
