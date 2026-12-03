mod auth;
mod client;
mod crypto;
mod device;
mod spec;

use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Mutex;

use serde_json::{json, Value};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// 上游实现对应的 commit，详见 UPSTREAM.md。
pub const UPSTREAM_REPO: &str = "https://github.com/Do1e/mijia-api";
pub const UPSTREAM_COMMIT: &str = "2cc61f2e4ae21d9e3736e450c968bbe53c87ebd1";
pub const UPSTREAM_VERSION: &str = "5.0.0";
const ABI_VERSION: u32 = 1;

pub struct MijiaCtx {
    client: Mutex<client::Client>,
}

#[no_mangle]
pub extern "C" fn mijia_abi_version() -> u32 {
    ABI_VERSION
}

/// Create a context.
///
/// # Safety
///
/// `auth_path` must be null or a valid NUL-terminated string. `err_out` must be
/// null or point to writable storage for a single pointer.
#[no_mangle]
pub unsafe extern "C" fn mijia_new(
    auth_path: *const c_char,
    err_out: *mut *mut c_char,
) -> *mut MijiaCtx {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let path = if auth_path.is_null() {
            default_auth_path()
        } else {
            let raw = unsafe { CStr::from_ptr(auth_path) }
                .to_string_lossy()
                .to_string();
            if raw.trim().is_empty() {
                default_auth_path()
            } else {
                raw
            }
        };
        Box::into_raw(Box::new(MijiaCtx {
            client: Mutex::new(client::Client::new(&path)),
        }))
    }));

    match result {
        Ok(ptr) => ptr,
        Err(_) => {
            unsafe { set_err(err_out, "初始化失败（内部 panic）") };
            std::ptr::null_mut()
        }
    }
}

/// Destroy a context returned by [`mijia_new`].
///
/// # Safety
///
/// `ctx` must be null or a pointer previously returned by [`mijia_new`] that
/// has not already been freed.
#[no_mangle]
pub unsafe extern "C" fn mijia_free(ctx: *mut MijiaCtx) {
    if ctx.is_null() {
        return;
    }
    unsafe {
        drop(Box::from_raw(ctx));
    }
}

/// Invoke a method with JSON params and receive JSON back.
///
/// # Safety
///
/// `ctx` must be a valid pointer from [`mijia_new`]. `method` and
/// `params_json` must be null or valid NUL-terminated strings. `err_out` must
/// be null or point to writable storage for a single pointer. The returned
/// pointer must be released with [`mijia_free_string`].
#[no_mangle]
pub unsafe extern "C" fn mijia_call(
    ctx: *mut MijiaCtx,
    method: *const c_char,
    params_json: *const c_char,
    err_out: *mut *mut c_char,
) -> *mut c_char {
    if ctx.is_null() {
        unsafe { set_err(err_out, "ctx 为空") };
        return std::ptr::null_mut();
    }
    if method.is_null() {
        unsafe { set_err(err_out, "method 为空") };
        return std::ptr::null_mut();
    }

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let method = unsafe { CStr::from_ptr(method) }
            .to_string_lossy()
            .to_string();
        let params = if params_json.is_null() {
            json!({})
        } else {
            let raw = unsafe { CStr::from_ptr(params_json) }.to_string_lossy();
            if raw.trim().is_empty() {
                json!({})
            } else {
                serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("params 不是合法 JSON: {e}"))?
            }
        };

        let ctx = unsafe { &*ctx };
        let mut guard = ctx.client.lock().unwrap_or_else(|e| e.into_inner());
        dispatch(&mut guard, &method, &params)
    }));

    match outcome {
        Ok(Ok(value)) => {
            let text = serde_json::to_string(&value).unwrap_or_else(|_| "null".to_string());
            to_cstring(text)
        }
        Ok(Err(message)) => {
            unsafe { set_err(err_out, &message) };
            std::ptr::null_mut()
        }
        Err(_) => {
            unsafe { set_err(err_out, "内部错误（panic）") };
            std::ptr::null_mut()
        }
    }
}

/// Release a string returned by this library.
///
/// # Safety
///
/// `text` must be null or a pointer previously returned by [`mijia_call`] /
/// [`mijia_new`] error output, not yet freed.
#[no_mangle]
pub unsafe extern "C" fn mijia_free_string(text: *mut c_char) {
    if text.is_null() {
        return;
    }
    unsafe {
        drop(CString::from_raw(text));
    }
}

/// Rust-native handle over the same core used by the C ABI.
///
/// Unlike the FFI layer this takes and returns [`Value`] directly, so Rust
/// callers do not need to marshal JSON strings. Calls are serialized by the
/// internal mutex, which makes `Mijia` `Send + Sync` and safe to share.
///
/// ```no_run
/// use mijia::Mijia;
///
/// let mijia = Mijia::new(Some("auth.json")).unwrap();
/// let devices = mijia.call("list_devices", &serde_json::json!({})).unwrap();
/// println!("{} devices", devices.as_array().map_or(0, |d| d.len()));
/// ```
pub struct Mijia {
    ctx: MijiaCtx,
}

impl Mijia {
    /// Create a handle.
    ///
    /// `auth_path` follows the same rules as [`mijia_new`]: a file or directory,
    /// and `None` / empty uses `~/.config/mijia-api/auth.json`.
    pub fn new(auth_path: Option<&str>) -> Result<Self, String> {
        let path = match auth_path {
            Some(path) if !path.trim().is_empty() => path.to_string(),
            _ => default_auth_path(),
        };
        Ok(Self {
            ctx: MijiaCtx {
                client: Mutex::new(client::Client::new(&path)),
            },
        })
    }

    /// ABI version of this core.
    pub const fn abi_version() -> u32 {
        ABI_VERSION
    }

    /// Invoke a method with JSON params and get JSON back.
    pub fn call(&self, method: &str, params: &Value) -> Result<Value, String> {
        let mut guard = self.ctx.client.lock().unwrap_or_else(|e| e.into_inner());
        dispatch(&mut guard, method, params)
    }
}

fn dispatch(client: &mut client::Client, method: &str, params: &Value) -> Result<Value, String> {
    match method {
        "ping" => Ok(json!({
            "ok": true,
            "abi": ABI_VERSION,
            "version": VERSION,
            "upstream_commit": UPSTREAM_COMMIT
        })),
        "build_info" => Ok(json!({
            "version": VERSION,
            "abi": ABI_VERSION,
            "upstream_repo": UPSTREAM_REPO,
            "upstream_commit": UPSTREAM_COMMIT,
            "upstream_version": UPSTREAM_VERSION,
            "dry_run": client.is_dry_run()
        })),
        "login" => client.login(),
        "login_begin" => client.login_begin(),
        "login_poll" => client.login_poll(param_u64(params, "timeout").unwrap_or(120)),
        "available" => Ok(json!({ "available": client.available() })),
        "list_homes" => client.homes(),
        "list_devices" => list_devices(client),
        "list_scenes" => client.scenes(),
        "run_scene" => client.run_scene(&param_str(params, "scene")?),
        "list_consumables" => client.consumables(params.get("home_id").and_then(|v| v.as_str())),
        "statistics" => {
            // 支持 {params: {...}} / {params: [{...}]} 批量形式，也支持直接传查询对象。
            let query = params
                .get("params")
                .cloned()
                .unwrap_or_else(|| params.clone());
            client.statistics(query)
        }
        "device_data" => {
            // 原始属性历史，支持 {params: {...}} 或直接传查询对象。
            let query = params
                .get("params")
                .cloned()
                .unwrap_or_else(|| params.clone());
            client.device_data(query)
        }
        "get_prop" => device::get_prop(
            client,
            &param_str(params, "device")?,
            &param_str(params, "prop")?,
        ),
        "get_props" => {
            let names = params
                .get("props")
                .or_else(|| params.get("names"))
                .and_then(|value| value.as_array())
                .ok_or_else(|| "缺少参数: props".to_string())?
                .iter()
                .filter_map(|value| value.as_str().map(str::to_string))
                .collect::<Vec<_>>();
            device::get_props(client, &param_str(params, "device")?, &names)
        }
        "set_prop" => device::set_prop(
            client,
            &param_str(params, "device")?,
            &param_str(params, "prop")?,
            params.get("value").cloned().unwrap_or(Value::Null),
        ),
        "set_props" => {
            let values = params
                .get("values")
                .and_then(|value| value.as_object())
                .ok_or_else(|| "缺少参数: values".to_string())?
                .iter()
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect::<Vec<_>>();
            device::set_props(client, &param_str(params, "device")?, &values)
        }
        "device_info" => device::device_info(client, &param_str(params, "device")?),
        "run_action" => device::run_action(
            client,
            &param_str(params, "device")?,
            &param_str(params, "action")?,
            params.get("params").cloned(),
        ),
        "spec" => client.get_spec(&param_str(params, "spec_type")?),
        other => Err(format!("未知方法: {other}")),
    }
}

fn list_devices(client: &mut client::Client) -> Result<Value, String> {
    let homes = client.homes()?;

    let mut locations: HashMap<String, (String, String)> = HashMap::new();
    for home in homes.as_array().cloned().unwrap_or_default() {
        let home_name = home["name"].as_str().unwrap_or("").to_string();
        for room in home["roomlist"].as_array().cloned().unwrap_or_default() {
            let room_name = room["name"].as_str().unwrap_or("").to_string();
            for did in room["dids"].as_array().cloned().unwrap_or_default() {
                if let Some(did) = did.as_str() {
                    locations.insert(did.to_string(), (home_name.clone(), room_name.clone()));
                }
            }
        }
    }

    let mut devices = client.all_devices()?;
    for device in devices.iter_mut() {
        let did = device["did"].as_str().unwrap_or("").to_string();
        let (home, room) = locations
            .get(&did)
            .cloned()
            .unwrap_or_else(|| ("未知".to_string(), "未知".to_string()));
        if let Some(obj) = device.as_object_mut() {
            obj.insert("home".to_string(), json!(home));
            obj.insert("room".to_string(), json!(room));
        }
    }
    Ok(Value::Array(devices))
}

fn param_str(params: &Value, key: &str) -> Result<String, String> {
    params
        .get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| format!("缺少参数: {key}"))
}

fn param_u64(params: &Value, key: &str) -> Option<u64> {
    params.get(key).and_then(|v| v.as_u64())
}

fn to_cstring(text: String) -> *mut c_char {
    // Error messages can embed response bodies; drop NULs so `CString` never
    // fails and silently reports "null".
    let text = text.replace('\0', "");
    CString::new(text)
        .unwrap_or_else(|_| CString::new("null").expect("static"))
        .into_raw()
}

unsafe fn set_err(err_out: *mut *mut c_char, message: &str) {
    if err_out.is_null() {
        return;
    }
    *err_out = to_cstring(message.to_string());
}

fn default_auth_path() -> String {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    format!("{home}/.config/mijia-api/auth.json")
}
