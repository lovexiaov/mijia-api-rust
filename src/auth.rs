use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::crypto;

pub struct Auth {
    pub path: PathBuf,
    pub data: Map<String, Value>,
    pub dirty: bool,
}

impl Auth {
    pub fn load(path: &str) -> Auth {
        let p = PathBuf::from(path);
        let p = if p.is_dir() { p.join("auth.json") } else { p };
        let data = std::fs::read_to_string(&p)
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        Auth {
            path: p,
            data,
            dirty: false,
        }
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        self.data.get(key).and_then(|v| v.as_str())
    }

    pub fn set(&mut self, key: &str, value: Value) {
        self.data.insert(key.to_string(), value);
        self.dirty = true;
    }

    pub fn set_str(&mut self, key: &str, value: &str) {
        self.set(key, Value::String(value.to_string()));
    }

    pub fn has(&self, key: &str) -> bool {
        match self.data.get(key) {
            Some(Value::String(s)) => !s.is_empty(),
            Some(Value::Null) | None => false,
            Some(_) => true,
        }
    }

    pub fn save(&mut self) -> Result<(), String> {
        if !self.dirty {
            return Ok(());
        }
        self.data.insert(
            "saveTime".to_string(),
            Value::from(chrono::Utc::now().timestamp_millis()),
        );
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
        }
        let text = serde_json::to_string_pretty(&Value::Object(self.data.clone()))
            .map_err(|e| format!("序列化认证数据失败: {e}"))?;
        std::fs::write(&self.path, text).map_err(|e| format!("写入认证文件失败: {e}"))?;
        self.dirty = false;
        Ok(())
    }

    pub fn pass_o(&mut self) -> String {
        if let Some(v) = self.str("pass_o") {
            return v.to_string();
        }
        let v = crypto::random_chars(b"0123456789abcdef", 16);
        self.set_str("pass_o", &v);
        v
    }

    pub fn device_id(&mut self) -> String {
        if let Some(v) = self.str("deviceId") {
            return v.to_string();
        }
        let v = crypto::random_chars(
            b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_-",
            16,
        );
        self.set_str("deviceId", &v);
        v
    }

    pub fn user_agent(&mut self, country: &str) -> String {
        if let Some(v) = self.str("ua") {
            return v.to_string();
        }
        let id1 = crypto::random_chars(b"0123456789ABCDEF", 40);
        let id2 = crypto::random_chars(b"0123456789ABCDEF", 32);
        let id3 = crypto::random_chars(b"0123456789ABCDEF", 32);
        let id4 = crypto::random_chars(b"0123456789ABCDEF", 40);
        let pass_o = self.pass_o();
        let ua = format!(
            "Android-15-11.0.701-Xiaomi-23046RP50C-OS2.0.212.0.VMYCNXM-{id1}-{country}-{id3}-{id2}-SmartHome-MI_APP_STORE-{id1}|{id4}|{pass_o}-64"
        );
        self.set_str("ua", &ua);
        ua
    }
}
