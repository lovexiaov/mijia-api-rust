//! Natural-language device control via an OpenAI-compatible tool-calling loop.
//!
//! The browser owns the conversation history and sends it back on every turn,
//! so this endpoint stays stateless. Write operations are split into two
//! phases when the core is not in dry-run mode: the model may *propose* them,
//! but nothing is sent to the cloud until the client posts them back in
//! `confirm_actions`.

use std::collections::HashMap;
use std::time::Duration;

use axum::extract::State;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::ai_config::AiSettings;
use crate::state::{call, ApiError, ApiResult, AppState};

/// Enough turns for "list → read → write → summarize" without letting a
/// misbehaving model spin forever.
const MAX_TURNS: usize = 6;
const LLM_TIMEOUT: Duration = Duration::from_secs(40);

impl AiSettings {
    /// When `write_kinds` is non-empty, write tools are restricted to those
    /// device kinds (e.g. `plug`). The HTTP API is localhost-only; this is an
    /// extra guard for demos where only a subset of devices may move.
    pub fn write_allowed(&self, kind: &str) -> bool {
        self.write_kinds.is_empty() || self.write_kinds.iter().any(|item| item == kind)
    }
}

#[derive(Deserialize)]
pub struct ChatBody {
    messages: Vec<Value>,
    #[serde(default)]
    confirm_actions: Vec<Value>,
    #[serde(default)]
    cancel: bool,
}

#[derive(Clone)]
struct Context {
    devices: Value,
    scenes: Value,
    kinds: HashMap<String, String>,
}

/// Tool list sent to the model. Parameters are deliberately narrow: the
/// model picks a device by did, and we resolve names server-side.
fn tools() -> Vec<Value> {
    fn function(name: &str, description: &str, parameters: Value) -> Value {
        json!({
            "type": "function",
            "function": {
                "name": name,
                "description": description,
                "parameters": parameters,
            },
        })
    }
    let device = json!({ "type": "string", "description": "设备 did 或完整名称" });
    vec![
        function(
            "list_devices",
            "列出当前账号下的所有设备、所在房间、类型和最近状态。",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        ),
        function(
            "device_info",
            "查看某个设备有哪些可读写属性和可执行动作。",
            json!({
                "type": "object",
                "properties": { "device": device },
                "required": ["device"],
                "additionalProperties": false,
            }),
        ),
        function(
            "get_prop",
            "读取设备某个属性的当前值，例如 temperature / on / brightness。",
            json!({
                "type": "object",
                "properties": {
                    "device": device,
                    "prop": { "type": "string", "description": "属性名" },
                },
                "required": ["device", "prop"],
                "additionalProperties": false,
            }),
        ),
        function(
            "list_scenes",
            "列出可用的智能场景。",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        ),
        function(
            "set_prop",
            "写入设备属性（写操作，可能需要用户确认）。布尔值用 true/false。",
            json!({
                "type": "object",
                "properties": {
                    "device": device,
                    "prop": { "type": "string", "description": "属性名" },
                    "value": { "description": "要写入的值，类型需与属性一致" },
                },
                "required": ["device", "prop", "value"],
                "additionalProperties": false,
            }),
        ),
        function(
            "run_action",
            "执行设备动作（写操作，可能需要用户确认）。",
            json!({
                "type": "object",
                "properties": {
                    "device": device,
                    "action": { "type": "string", "description": "动作名" },
                    "params": { "type": "object", "description": "动作参数，可选" },
                },
                "required": ["device", "action"],
                "additionalProperties": false,
            }),
        ),
        function(
            "run_scene",
            "运行一个智能场景（写操作，可能影响多个设备）。",
            json!({
                "type": "object",
                "properties": {
                    "scene": { "type": "string", "description": "场景 id 或名称" },
                },
                "required": ["scene"],
                "additionalProperties": false,
            }),
        ),
    ]
}

fn system_prompt(ctx: &Context, dry_run: bool, cfg: &AiSettings) -> String {
    let mut prompt = String::from(
        "你是米家控制台的设备助手。你可以查询设备状态、读写属性和运行场景。\n\
         规则：\n\
         1. 设备参数优先使用 did；只有用户明确说名称时才用名称。\n\
         2. 不确定属性名时先调用 device_info，不要猜测属性。\n\
         3. 写操作前先确认设备与值；一次只操作用户明确提到的设备。\n\
         4. 系统提示里已附带完整设备清单（含 did）。用户点名设备时直接用清单里的 did 调用写工具，\n\
            不要先调用 list_devices 或 device_info 做二次确认；工具自身会做类型校验。\n\
         5. 用简洁中文回答，说明实际做了什么；如果操作待确认，明确告知用户。\n",
    );
    if dry_run {
        prompt.push_str("6. 当前是试运行模式：写操作只会模拟，不会真的下发到设备。\n");
    }
    if !cfg.write_kinds.is_empty() {
        prompt.push_str(&format!(
            "7. 写操作仅允许这些设备类型：{}。其他类型只能查询。\n",
            cfg.write_kinds.join("、")
        ));
    }
    prompt.push_str("\n当前设备清单（did / 名称 / 房间 / 类型 / 最近状态）：\n");
    let devices = ctx.devices.as_array().into_iter().flatten().take(80);
    for device in devices {
        prompt.push_str(&format!(
            "- {} / {} / {} / {} / {}\n",
            device["did"].as_str().unwrap_or("?"),
            device["name"].as_str().unwrap_or("?"),
            device["room"].as_str().unwrap_or("-"),
            device["kind"].as_str().unwrap_or("generic"),
            device["state"],
        ));
    }
    prompt.push_str("\n可用场景：\n");
    let scenes = ctx.scenes.as_array().into_iter().flatten().take(40);
    for scene in scenes {
        prompt.push_str(&format!(
            "- {} / {}\n",
            scene["scene_id"].as_str().unwrap_or("?"),
            scene["name"].as_str().unwrap_or("?"),
        ));
    }
    prompt
}

async fn load_context(state: &AppState) -> Result<Context, ApiError> {
    let devices = call(state, "list_devices", json!({})).await?;
    let devices = devices
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|d| {
            let spec_type = d["spec_type"].as_str().unwrap_or("");
            let model = d["model"].as_str().unwrap_or("");
            let did = d["did"].as_str().unwrap_or("").to_string();
            json!({
                "did": d["did"],
                "name": d["name"],
                "room": d["room"],
                "kind": crate::kind::device_kind(spec_type, model),
                "state": state.snapshot(&did),
            })
        })
        .collect::<Vec<_>>();
    let kinds = devices
        .iter()
        .map(|d| {
            (
                d["did"].as_str().unwrap_or("").to_string(),
                d["kind"].as_str().unwrap_or("generic").to_string(),
            )
        })
        .collect();
    let scenes = call(state, "list_scenes", json!({}))
        .await
        .unwrap_or_else(|_| json!([]));
    Ok(Context {
        devices: Value::Array(devices),
        scenes,
        kinds,
    })
}

/// Call the OpenAI-compatible chat endpoint on the blocking pool (ureq is
/// synchronous), returning the assistant message object.
async fn ask_llm(
    cfg: &AiSettings,
    messages: &[Value],
    with_tools: bool,
) -> Result<Value, ApiError> {
    let cfg = cfg.clone();
    let messages = messages.to_vec();
    let body = if with_tools {
        json!({
            "model": cfg.model,
            "messages": messages,
            "tools": tools(),
            "tool_choice": "auto",
        })
    } else {
        json!({ "model": cfg.model, "messages": messages })
    };
    let body_text = serde_json::to_string(&body)
        .map_err(|error| ApiError::internal(format!("序列化模型请求失败: {error}")))?;
    tokio::task::spawn_blocking(move || {
        let url = format!("{}/chat/completions", cfg.base_url);
        let response = ureq::post(&url)
            .timeout(LLM_TIMEOUT)
            .set("Authorization", &format!("Bearer {}", cfg.api_key))
            .set("Content-Type", "application/json")
            .send_string(&body_text)
            .map_err(|error| {
                let detail = match error {
                    ureq::Error::Status(code, response) => {
                        let text = response.into_string().unwrap_or_default();
                        format!("HTTP {code}: {}", text.chars().take(400).collect::<String>())
                    }
                    other => other.to_string(),
                };
                ApiError::upstream(format!("模型服务请求失败: {detail}"))
            })?;
        let text = response
            .into_string()
            .map_err(|error| ApiError::upstream(format!("读取模型响应失败: {error}")))?;
        let data: Value = serde_json::from_str(&text)
            .map_err(|error| ApiError::upstream(format!("模型响应不是合法 JSON: {error}")))?;
        if let Some(error) = data.get("error") {
            return Err(ApiError::upstream(format!(
                "模型服务返回错误: {}",
                error["message"].as_str().unwrap_or(&error.to_string())
            )));
        }
        let mut message = data["choices"][0]["message"]
            .as_object()
            .cloned()
            .map(Value::Object)
            .ok_or_else(|| ApiError::upstream("模型响应缺少 choices[0].message"))?;
        normalize_tool_calls(&mut message);
        Ok(message)
    })
    .await
        .map_err(|error| ApiError::internal(format!("模型请求任务失败: {error}")))?
}

/// Some OpenAI-compatible gateways aggregate streamed `tool_call` deltas by
/// simply pushing each fragment into an array, e.g.
/// `[{"function":{"name":"set_prop","arguments":""}}, {"function":{"arguments":"{\"device\":...}"}}]`
/// instead of merging them into one call. Coalesce such fragments back into
/// complete calls keyed by `index`, so the loop sees one call per tool.
fn normalize_tool_calls(message: &mut Value) {
    let Some(calls) = message.get_mut("tool_calls").and_then(Value::as_array_mut) else {
        return;
    };
    let mut merged: Vec<Value> = Vec::new();
    for call in calls.iter() {
        let index = call["index"].as_u64().unwrap_or(0) as usize;
        while merged.len() <= index {
            merged.push(json!({
                "id": "",
                "type": "function",
                "index": merged.len(),
                "function": { "name": "", "arguments": "" },
            }));
        }
        let target = &mut merged[index];
        if let Some(id) = call["id"].as_str() {
            if !id.is_empty() {
                target["id"] = json!(id);
            }
        }
        if let Some(kind) = call["type"].as_str() {
            if !kind.is_empty() {
                target["type"] = json!(kind);
            }
        }
        if let Some(name) = call["function"]["name"].as_str() {
            if !name.is_empty() {
                target["function"]["name"] = json!(name);
            }
        }
        let mut arguments = String::new();
        if let Some(text) = call["function"]["arguments"].as_str() {
            arguments.push_str(text);
        } else if !call["function"]["arguments"].is_null() {
            arguments.push_str(&call["function"]["arguments"].to_string());
        }
        if !arguments.is_empty() {
            let prev = target["function"]["arguments"].as_str().unwrap_or("");
            target["function"]["arguments"] = json!(format!("{prev}{arguments}"));
        }
    }
    // Drop trailing calls that never received a name or arguments.
    merged.retain(|call| {
        call["function"]["name"].as_str().unwrap_or("").len() > 0
            || call["function"]["arguments"].as_str().unwrap_or("").len() > 0
    });
    *calls = merged;
}

/// Summary shown in the tool-call card and in the pending-confirmation card.
fn summarize(name: &str, args: &Value) -> String {
    match name {
        "list_devices" => "列出所有设备".to_string(),
        "list_scenes" => "列出所有场景".to_string(),
        "device_info" => format!("查看设备 {} 的规格", args["device"].as_str().unwrap_or("?")),
        "get_prop" => format!(
            "读取 {} 的 {}",
            args["device"].as_str().unwrap_or("?"),
            args["prop"].as_str().unwrap_or("?")
        ),
        "set_prop" => format!(
            "设置 {} 的 {} = {}",
            args["device"].as_str().unwrap_or("?"),
            args["prop"].as_str().unwrap_or("?"),
            args["value"]
        ),
        "run_action" => format!(
            "执行 {} 的动作 {}",
            args["device"].as_str().unwrap_or("?"),
            args["action"].as_str().unwrap_or("?")
        ),
        "run_scene" => format!("运行场景 {}", args["scene"].as_str().unwrap_or("?")),
        other => other.to_string(),
    }
}

fn is_write(name: &str) -> bool {
    matches!(name, "set_prop" | "run_action" | "run_scene")
}

/// Resolve a device argument against the context snapshot and return its kind.
fn device_kind(ctx: &Context, device: &str) -> Option<String> {
    if let Some(kind) = ctx.kinds.get(device) {
        return Some(kind.clone());
    }
    ctx.devices
        .as_array()
        .into_iter()
        .flatten()
        .find(|item| item["name"].as_str() == Some(device))
        .map(|item| item["kind"].as_str().unwrap_or("generic").to_string())
}

struct ToolOutcome {
    /// Payload placed into the `tool` result message.
    result: Value,
    status: &'static str,
    /// Set when a write was withheld until user confirmation.
    pending: bool,
}

async fn execute_tool(
    state: &AppState,
    ctx: &Context,
    cfg: &AiSettings,
    dry_run: bool,
    name: &str,
    args: &Value,
    force: bool,
) -> ToolOutcome {
    let device = args["device"].as_str().unwrap_or("");
    let kind = if device.is_empty() {
        None
    } else {
        device_kind(ctx, device)
    };

    if is_write(name) && !force {
        if !cfg.write_kinds.is_empty() {
            let allowed = kind
                .as_deref()
                .map(|kind| cfg.write_allowed(kind))
                .unwrap_or(false);
            if !allowed {
                return ToolOutcome {
                    result: json!({ "error": "该设备类型不在允许写入的清单中；请只操作允许的设备。" }),
                    status: "error",
                    pending: false,
                };
            }
        }
        if !dry_run {
            return ToolOutcome {
                result: json!({ "pending": true, "message": "等待用户确认，尚未执行。" }),
                status: "pending",
                pending: true,
            };
        }
    }

    let outcome = match name {
        "list_devices" => Ok(ctx.devices.clone()),
        "list_scenes" => Ok(ctx.scenes.clone()),
        "device_info" => match call(state, "device_info", json!({ "device": device })).await {
            Ok(info) => {
                state.remember_keys(device, &info);
                Ok(info)
            }
            Err(error) => Err(error),
        },
        "get_prop" => {
            let prop = args["prop"].as_str().unwrap_or("");
            match call(
                state,
                "get_prop",
                json!({ "device": device, "prop": prop }),
            )
            .await
            {
                Ok(result) => {
                    if let Some(value) = result.get("value") {
                        if !value.is_null() {
                            state.remember(device, prop, value.clone());
                        }
                    }
                    Ok(result)
                }
                Err(error) => Err(error),
            }
        }
        "set_prop" => {
            let prop = args["prop"].as_str().unwrap_or("");
            match call(
                state,
                "set_prop",
                json!({ "device": device, "prop": prop, "value": args["value"] }),
            )
            .await
            {
                Ok(result) => {
                    if result.get("code").and_then(Value::as_i64) == Some(1) {
                        state.remember(device, prop, args["value"].clone());
                    }
                    Ok(result)
                }
                Err(error) => Err(error),
            }
        }
        "run_action" => {
            let mut payload = json!({ "device": device, "action": args["action"] });
            if let Some(params) = args.get("params") {
                if !params.is_null() {
                    payload["params"] = params.clone();
                }
            }
            call(state, "run_action", payload).await
        }
        "run_scene" => {
            call(state, "run_scene", json!({ "scene": args["scene"] })).await
        }
        other => Err(ApiError::bad_request(format!("未知工具: {other}"))),
    };

    match outcome {
        Ok(result) => ToolOutcome {
            result,
            status: if dry_run && is_write(name) {
                "simulated"
            } else {
                "ok"
            },
            pending: false,
        },
        Err(error) => ToolOutcome {
            result: json!({ "error": error.message() }),
            status: "error",
            pending: false,
        },
    }
}

fn validate_messages(raw: Vec<Value>) -> Result<Vec<Value>, ApiError> {
    if raw.is_empty() || raw.len() > 60 {
        return Err(ApiError::bad_request("对话历史长度需在 1 到 60 条之间"));
    }
    for message in &raw {
        let role = message["role"].as_str().unwrap_or("");
        if !matches!(role, "user" | "assistant" | "system" | "tool") {
            return Err(ApiError::bad_request(format!("非法消息角色: {role}")));
        }
        // A tool-calling assistant turn commonly has `content: null`.
        let has_calls = message.get("tool_calls").is_some();
        if message["content"].is_null() && !(role == "assistant" && has_calls) {
            return Err(ApiError::bad_request("消息缺少 content"));
        }
        if role == "tool" && message["tool_call_id"].as_str().unwrap_or("").is_empty() {
            return Err(ApiError::bad_request("tool 消息缺少 tool_call_id"));
        }
    }
    Ok(raw)
}

/// Assistant messages must carry `tool_calls` verbatim so the API can match
/// each `tool` result to its call id.
fn assistant_message(message: &Value) -> Value {
    let mut result = json!({ "role": "assistant", "content": message["content"] });
    if let Some(calls) = message.get("tool_calls") {
        result["tool_calls"] = calls.clone();
    }
    result
}

fn tool_message(id: &str, result: &Value) -> Value {
    json!({
        "role": "tool",
        "tool_call_id": id,
        "content": serde_json::to_string(result).unwrap_or_else(|_| "{}".to_string()),
    })
}

pub async fn chat(State(state): State<AppState>, Json(body): Json<ChatBody>) -> ApiResult {
    let cfg = state.ai_config.effective();
    if cfg.api_key.trim().is_empty() {
        return Err(ApiError::bad_request(
            "未配置模型 API Key：请在 AI 助手设置中填写，或设置 LLM_API_KEY 环境变量",
        ));
    }
    let mut messages = validate_messages(body.messages)?;
    let build = call(&state, "build_info", json!({})).await?;
    let dry_run = build["dry_run"].as_bool().unwrap_or(false);
    let ctx = load_context(&state).await?;
    let system = json!({ "role": "system", "content": system_prompt(&ctx, dry_run, &cfg) });
    let mut outgoing = Vec::with_capacity(messages.len() + 1);
    outgoing.push(system);
    outgoing.extend(messages.iter().cloned());

    let mut trace: Vec<Value> = Vec::new();
    let mut pending: Vec<Value> = Vec::new();
    let reply: String;

    if body.cancel || !body.confirm_actions.is_empty() {
        // Second phase: execute only the actions the user explicitly approved
        // (or report the cancellation), replace their placeholder tool results,
        // then ask for a final answer.
        for action in &body.confirm_actions {
            let id = action["id"].as_str().unwrap_or("");
            let name = action["name"].as_str().unwrap_or("");
            let args = &action["arguments"];
            if id.is_empty() || !is_write(name) {
                continue;
            }
            let outcome = execute_tool(&state, &ctx, &cfg, dry_run, name, args, true).await;
            for message in outgoing.iter_mut() {
                if message["role"] == "tool" && message["tool_call_id"].as_str() == Some(id) {
                    message["content"] =
                        json!(serde_json::to_string(&outcome.result).unwrap_or_else(|_| "{}".into()));
                }
            }
            trace.push(json!({
                "id": id,
                "name": name,
                "arguments": args,
                "summary": summarize(name, args),
                "status": outcome.status,
                "result": outcome.result,
            }));
        }
        if body.cancel {
            for message in outgoing.iter_mut() {
                if message["role"] == "tool"
                    && message["content"]
                        .as_str()
                        .map(|text| text.contains("等待用户确认"))
                        .unwrap_or(false)
                {
                    message["content"] = json!("用户取消了此操作，尚未执行。");
                }
            }
            trace.push(json!({
                "name": "cancel",
                "summary": "用户取消了待确认的操作",
                "status": "ok",
                "result": { "cancelled": true },
            }));
        }
        let answer = ask_llm(&cfg, &outgoing, false).await?;
        reply = answer["content"].as_str().unwrap_or("").to_string();
        messages.push(assistant_message(&json!({ "content": reply })));
    } else {
        let mut turns = 0;
        loop {
            if turns >= MAX_TURNS {
                return Err(ApiError::bad_request(
                    "工具调用轮次超限，请简化请求后重试",
                ));
            }
            turns += 1;
            let answer = ask_llm(&cfg, &outgoing, true).await?;
            let calls = answer["tool_calls"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            if calls.is_empty() {
                reply = answer["content"].as_str().unwrap_or("").to_string();
                messages.push(assistant_message(&answer));
                break;
            }

            let assistant = assistant_message(&answer);
            outgoing.push(assistant.clone());
            messages.push(assistant);

            let mut has_pending = false;
            for call_value in &calls {
                let id = call_value["id"].as_str().unwrap_or("").to_string();
                let name = call_value["function"]["name"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                let args: Value = call_value["function"]["arguments"]
                    .as_str()
                    .and_then(|text| serde_json::from_str(text).ok())
                    .unwrap_or_else(|| call_value["function"]["arguments"].clone());
                let outcome =
                    execute_tool(&state, &ctx, &cfg, dry_run, &name, &args, false).await;
                let entry = json!({
                    "id": id,
                    "name": name,
                    "arguments": args,
                    "summary": summarize(&name, &args),
                    "status": outcome.status,
                    "result": outcome.result,
                });
                let tool_msg = tool_message(&id, &outcome.result);
                outgoing.push(tool_msg.clone());
                messages.push(tool_msg);
                if outcome.pending {
                    has_pending = true;
                    let mut action = entry.clone();
                    action["arguments"] = entry["arguments"].clone();
                    pending.push(action);
                }
                trace.push(entry);
            }

            if has_pending {
                reply = "以下操作会影响设备，请确认后才会执行：".to_string();
                break;
            }
        }
    }

    Ok(Json(json!({
        "reply": reply,
        "messages": messages,
        "tool_calls": trace,
        "pending": pending,
        "dry_run": dry_run,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_are_classified() {
        assert!(is_write("set_prop"));
        assert!(is_write("run_action"));
        assert!(is_write("run_scene"));
        assert!(!is_write("get_prop"));
        assert!(!is_write("list_devices"));
    }

    #[test]
    fn summaries_are_human_readable() {
        assert_eq!(summarize("list_devices", &json!({})), "列出所有设备");
        let text = summarize(
            "set_prop",
            &json!({ "device": "plug-1", "prop": "on", "value": false }),
        );
        assert!(text.contains("plug-1"));
        assert!(text.contains("false"));
    }

    #[test]
    fn write_kind_guard() {
        let cfg = AiSettings {
            provider: "custom".into(),
            api_key: "x".into(),
            base_url: "http://localhost".into(),
            model: "m".into(),
            write_kinds: vec!["plug".into()],
        };
        assert!(cfg.write_allowed("plug"));
        assert!(!cfg.write_allowed("speaker"));
        let open = AiSettings {
            write_kinds: vec![],
            ..cfg
        };
        assert!(open.write_allowed("speaker"));
    }

    #[test]
    fn messages_are_validated() {
        assert!(validate_messages(vec![]).is_err());
        assert!(validate_messages(vec![json!({ "role": "user", "content": "hi" })]).is_ok());
        assert!(validate_messages(vec![json!({ "role": "robot", "content": "hi" })]).is_err());
    }

    #[test]
    fn fragmented_tool_calls_are_merged() {
        let mut message = json!({
            "role": "assistant",
            "content": "",
            "tool_calls": [
                { "index": 0, "id": "call-1", "type": "function",
                  "function": { "name": "set_prop", "arguments": "{\"device\":" } },
                { "index": 0, "function": { "arguments": "\"582949583\",\"prop\":\"on-2\"}" } },
                { "index": 1, "id": "call-2", "type": "function",
                  "function": { "name": "list_devices", "arguments": "{}" } }
            ]
        });
        normalize_tool_calls(&mut message);
        let calls = message["tool_calls"].as_array().unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0]["id"], "call-1");
        assert_eq!(calls[0]["function"]["name"], "set_prop");
        assert_eq!(
            calls[0]["function"]["arguments"],
            "{\"device\":\"582949583\",\"prop\":\"on-2\"}"
        );
        assert_eq!(calls[1]["function"]["name"], "list_devices");
    }
}
