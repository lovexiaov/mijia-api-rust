//! Persisted AI provider configuration.
//!
//! Settings live in a small JSON file next to `auth.json` so the user can
//! switch model / endpoint / API key from the console without restarting.
//! Environment variables remain the fallback when no file exists. The API key
//! is never returned to the browser except in masked form.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::state::{ApiError, ApiResult};

/// Built-in presets shown in the console settings panel.
pub fn presets() -> Value {
    json!([
        {
            "id": "deepseek", "name": "DeepSeek",
            "base_url": "https://api.deepseek.com", "model": "deepseek-flash",
            "key_hint": "platform.deepseek.com 创建 API Key"
        },
        {
            "id": "openai", "name": "OpenAI",
            "base_url": "https://api.openai.com/v1", "model": "gpt-4o-mini",
            "key_hint": "platform.openai.com 创建 API Key"
        },
        {
            "id": "kimi", "name": "Kimi / Moonshot",
            "base_url": "https://api.moonshot.cn/v1", "model": "kimi-k2-0711-preview",
            "key_hint": "platform.moonshot.cn 创建 API Key"
        },
        {
            "id": "qwen", "name": "通义千问（兼容模式）",
            "base_url": "https://dashscope.aliyuncs.com/compatible-mode/v1", "model": "qwen-plus",
            "key_hint": "阿里云百炼开通兼容模式"
        },
        {
            "id": "ollama", "name": "Ollama（本地）",
            "base_url": "http://127.0.0.1:11434/v1", "model": "qwen2.5",
            "key_hint": "本地模型不需要真实 Key，随便填一个即可"
        },
        {
            "id": "custom", "name": "自定义 / OpenAI 兼容",
            "base_url": "", "model": "",
            "key_hint": "自行填写兼容 /chat/completions 的端点"
        }
    ])
}

/// On-disk shape. `None` means "not configured here, fall back to env".
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AiSettingsPatch {
    pub provider: Option<String>,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub write_kinds: Option<Vec<String>>,
}

/// Fully resolved settings used by the chat handler.
#[derive(Debug, Clone)]
pub struct AiSettings {
    pub provider: String,
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub write_kinds: Vec<String>,
}

impl AiSettings {
    fn from_env() -> Self {
        let api_key = env::var("LLM_API_KEY")
            .or_else(|_| env::var("DEEPSEEK_API_KEY"))
            .unwrap_or_default();
        let base_url = env::var("LLM_BASE_URL")
            .or_else(|_| env::var("DEEPSEEK_BASE_URL"))
            .unwrap_or_else(|_| "https://api.deepseek.com".to_string());
        let model = env::var("LLM_MODEL")
            .or_else(|_| env::var("DEEPSEEK_MODEL"))
            .unwrap_or_else(|_| "deepseek-flash".to_string());
        let write_kinds = env::var("MIJIA_AI_ALLOW_WRITE_KINDS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|kind| !kind.is_empty())
            .map(str::to_string)
            .collect();
        Self {
            provider: env::var("LLM_PROVIDER").unwrap_or_else(|_| "custom".to_string()),
            api_key,
            base_url: trim_slash(&base_url),
            model,
            write_kinds,
        }
    }

    fn apply(&mut self, patch: &AiSettingsPatch) {
        if let Some(provider) = &patch.provider {
            if !provider.trim().is_empty() {
                self.provider = provider.trim().to_string();
            }
        }
        if let Some(key) = &patch.api_key {
            if !key.trim().is_empty() {
                self.api_key = key.trim().to_string();
            }
        }
        if let Some(url) = &patch.base_url {
            if !url.trim().is_empty() {
                self.base_url = trim_slash(url);
            }
        }
        if let Some(model) = &patch.model {
            if !model.trim().is_empty() {
                self.model = model.trim().to_string();
            }
        }
        if let Some(kinds) = &patch.write_kinds {
            self.write_kinds = kinds
                .iter()
                .map(|kind| kind.trim().to_string())
                .filter(|kind| !kind.is_empty())
                .collect();
        }
    }
}

fn trim_slash(value: &str) -> String {
    value.trim().trim_end_matches('/').to_string()
}

/// Mask a key for display: keep the first 3 and last 4 characters only.
pub fn mask_key(key: &str) -> String {
    let len = key.chars().count();
    if len <= 8 {
        return "****".to_string();
    }
    let first: String = key.chars().take(3).collect();
    let last: String = key.chars().skip(len - 4).collect();
    format!("{first}****{last}")
}

pub struct AiConfigStore {
    path: PathBuf,
    patch: RwLock<AiSettingsPatch>,
}

impl AiConfigStore {
    pub fn new(auth_path: Option<&str>) -> Self {
        let path = config_path(auth_path);
        let patch = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<AiSettingsPatch>(&text).ok())
            .unwrap_or_default();
        Self {
            path,
            patch: RwLock::new(patch),
        }
    }

    /// Settings consumed by the chat handler; file values win over env.
    pub fn effective(&self) -> AiSettings {
        let mut settings = AiSettings::from_env();
        if let Ok(patch) = self.patch.read() {
            settings.apply(&patch);
        }
        settings
    }

    /// GET response: no secret in clear text.
    pub fn public(&self) -> Value {
        let settings = self.effective();
        let patch = self.patch.read().ok();
        let has_file = patch.as_ref().map(|p| p.api_key.is_some()).unwrap_or(false);
        json!({
            "provider": settings.provider,
            "api_key": if settings.api_key.is_empty() {
                String::new()
            } else {
                mask_key(&settings.api_key)
            },
            "api_key_set": !settings.api_key.is_empty(),
            "api_key_from_file": has_file,
            "base_url": settings.base_url,
            "model": settings.model,
            "write_kinds": settings.write_kinds,
            "source": if has_file { "file" } else if !settings.api_key.is_empty() { "env" } else { "none" },
            "config_path": self.path.to_string_lossy(),
            "providers": presets(),
        })
    }

    /// PUT body: replace stored settings; `reset: true` removes the file and
    /// returns to environment-based configuration.
    pub fn update(&self, body: &Value) -> Result<(), ApiError> {
        if body.get("reset").and_then(Value::as_bool) == Some(true) {
            match fs::remove_file(&self.path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(ApiError::internal(format!("删除 AI 配置文件失败: {error}")))
                }
            }
            if let Ok(mut patch) = self.patch.write() {
                *patch = AiSettingsPatch::default();
            }
            return Ok(());
        }

        let mut next = self
            .patch
            .read()
            .ok()
            .map(|guard| guard.clone())
            .unwrap_or_else(AiSettingsPatch::default);
        if let Some(provider) = body.get("provider").and_then(Value::as_str) {
            next.provider = Some(provider.to_string());
        }
        if let Some(key) = body.get("api_key").and_then(Value::as_str) {
            // Empty / masked value means "keep the current key".
            if !key.is_empty() && key != mask_key(&self.effective().api_key) {
                next.api_key = Some(key.to_string());
            }
        }
        if let Some(url) = body.get("base_url").and_then(Value::as_str) {
            next.base_url = Some(trim_slash(url));
        }
        if let Some(model) = body.get("model").and_then(Value::as_str) {
            next.model = Some(model.to_string());
        }
        if let Some(kinds) = body.get("write_kinds") {
            let kinds = kinds
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            next.write_kinds = Some(kinds);
        }

        let text = serde_json::to_string_pretty(&next)
            .map_err(|error| ApiError::internal(format!("序列化 AI 配置失败: {error}")))?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| ApiError::internal(format!("创建配置目录失败: {error}")))?;
        }
        fs::write(&self.path, text.as_bytes())
            .map_err(|error| ApiError::internal(format!("写入 AI 配置失败: {error}")))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600));
        }
        if let Ok(mut patch) = self.patch.write() {
            *patch = next;
        }
        Ok(())
    }
}

fn config_path(auth_path: Option<&str>) -> PathBuf {
    if let Ok(path) = env::var("MIJIA_AI_CONFIG") {
        if !path.trim().is_empty() {
            return PathBuf::from(path);
        }
    }
    if let Some(auth) = auth_path {
        let auth = PathBuf::from(auth);
        if let Some(parent) = auth.parent() {
            return parent.join("ai-config.json");
        }
    }
    let home = env::var("HOME")
        .or_else(|_| env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".config/mijia-api/ai-config.json")
}

#[utoipa::path(
    get,
    path = "/api/ai/config",
    tag = "ai",
    responses((status = 200, description = "当前 AI 配置（API Key 已脱敏）", body = Object))
)]
pub async fn get_config(state: axum::extract::State<crate::state::AppState>) -> ApiResult {
    Ok(axum::Json(state.ai_config.public()))
}

#[utoipa::path(
    put,
    path = "/api/ai/config",
    tag = "ai",
    request_body = Value,
    responses((status = 200, description = "更新后的 AI 配置", body = Object))
)]
pub async fn put_config(
    axum::extract::State(state): axum::extract::State<crate::state::AppState>,
    axum::Json(body): axum::Json<Value>,
) -> ApiResult {
    state.ai_config.update(&body)?;
    Ok(axum::Json(state.ai_config.public()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_masked() {
        assert_eq!(mask_key("sk-1234567890abcd"), "sk-****abcd");
        assert_eq!(mask_key("short"), "****");
    }

    #[test]
    fn file_values_override_env() {
        let store = AiConfigStore {
            path: PathBuf::from("/tmp/unused-ai-config.json"),
            patch: RwLock::new(AiSettingsPatch {
                api_key: Some("file-key".to_string()),
                base_url: Some("http://localhost:11434/v1/".to_string()),
                model: Some("local-model".to_string()),
                write_kinds: Some(vec!["plug".to_string()]),
                provider: Some("ollama".to_string()),
            }),
        };
        let effective = store.effective();
        assert_eq!(effective.api_key, "file-key");
        assert_eq!(effective.base_url, "http://localhost:11434/v1");
        assert_eq!(effective.model, "local-model");
        assert_eq!(effective.write_kinds, vec!["plug"]);
        assert_eq!(effective.provider, "ollama");
    }
}
