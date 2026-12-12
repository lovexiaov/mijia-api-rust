use serde_json::{json, Map, Value};

use crate::client::Client;

pub fn find_device(client: &mut Client, key: &str) -> Result<Value, String> {
    let devices = client.all_devices()?;

    if let Some(device) = devices.iter().find(|d| d["did"].as_str() == Some(key)) {
        return Ok(device.clone());
    }

    let matches: Vec<Value> = devices
        .iter()
        .filter(|d| d["name"].as_str() == Some(key))
        .cloned()
        .collect();

    match matches.len() {
        0 => Err(format!("未找到设备: {key}")),
        1 => Ok(matches[0].clone()),
        _ => Err(format!(
            "设备名 '{key}' 不唯一，请改用 did: {}",
            matches
                .iter()
                .filter_map(|d| d["did"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

pub fn device_info(client: &mut Client, key: &str) -> Result<Value, String> {
    let device = find_device(client, key)?;
    let spec_type = device["spec_type"].as_str().unwrap_or("").to_string();
    if spec_type.is_empty() {
        return Err(format!(
            "设备 {} 没有 spec_type（可能不支持）",
            device["name"].as_str().unwrap_or(key)
        ));
    }

    let spec = client.get_spec(&spec_type)?;
    Ok(json!({
        "did": device["did"],
        "name": device["name"],
        "model": device["model"],
        "spec_type": spec_type,
        "properties": spec["properties"],
        "actions": spec["actions"],
    }))
}

fn find_prop(info: &Value, name: &str) -> Option<Value> {
    let props = info["properties"].as_array()?;
    if let Some(found) = props.iter().find(|p| p["name"].as_str() == Some(name)) {
        return Some(found.clone());
    }
    let dashed = name.replace('_', "-");
    props
        .iter()
        .find(|p| p["name"].as_str() == Some(dashed.as_str()))
        .cloned()
}

/// Declared argument names of an action, in MIoT spec order.
fn action_in_names(action: &Value) -> Vec<String> {
    action["in"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Look up an action argument in caller-supplied object params.
///
/// Callers may spell a spec argument either bare (`text-content`) or with a
/// leading underscore (`_text-content`) to mark it as an explicit extra field.
fn object_param<'a>(map: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    map.get(name).or_else(|| {
        let prefixed = format!("_{name}");
        map.get(&prefixed)
    })
}

/// Object params that are not spec-declared action arguments: extra fields the
/// caller wants merged verbatim into the request (`silent-execution`, etc.).
fn object_extras(params: &Option<Value>, action: &Value) -> Option<Map<String, Value>> {
    let Some(Value::Object(map)) = params else {
        return None;
    };
    let declared = action_in_names(action);
    let extras: Map<String, Value> = map
        .iter()
        .filter(|(k, _)| {
            !declared
                .iter()
                .any(|name| name == k.trim_start_matches('_'))
        })
        .map(|(k, v)| (k.trim_start_matches('_').to_string(), v.clone()))
        .collect();
    (!extras.is_empty()).then_some(extras)
}

fn find_action(info: &Value, name: &str) -> Option<Value> {
    let actions = info["actions"].as_array()?;
    if let Some(found) = actions.iter().find(|a| a["name"].as_str() == Some(name)) {
        return Some(found.clone());
    }
    let dashed = name.replace('_', "-");
    actions
        .iter()
        .find(|a| a["name"].as_str() == Some(dashed.as_str()))
        .cloned()
}

fn first_item(value: &Value) -> Value {
    match value {
        Value::Array(items) => items.first().cloned().unwrap_or(Value::Null),
        other => other.clone(),
    }
}

fn result_items(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(items) => items.clone(),
        Value::Object(_) => vec![value.clone()],
        _ => Vec::new(),
    }
}

pub fn get_prop(client: &mut Client, key: &str, prop_name: &str) -> Result<Value, String> {
    let info = device_info(client, key)?;
    let prop = find_prop(&info, prop_name).ok_or_else(|| format!("不支持的属性: {prop_name}"))?;

    let rw = prop["rw"].as_str().unwrap_or("");
    if !rw.contains('r') {
        return Err(format!("属性 {prop_name} 不可读取"));
    }

    let params = json!([{
        "did": info["did"],
        "siid": prop["method"]["siid"],
        "piid": prop["method"]["piid"],
    }]);
    let result = client.get_props(params)?;
    let item = first_item(&result);

    let code = item["code"].as_i64().unwrap_or(0);
    if code != 0 {
        return Err(format!(
            "读取失败, code: {code}, message: {}",
            error_message(code)
        ));
    }

    client.sleep();
    Ok(json!({ "value": item["value"].clone() }))
}

/// Read many properties in as few cloud round-trips as possible.
///
/// The cloud endpoint accepts an array of `{did, siid, piid}` and returns one
/// result per item, so a detail page with ~20 properties can be fetched in a
/// single request instead of ~20. Items the server does not answer (and
/// read-only violations) are reported per property instead of failing the
/// whole batch, which keeps the progressive UI behaviour intact.
pub fn get_props(client: &mut Client, key: &str, names: &[String]) -> Result<Value, String> {
    const MAX_BATCH: usize = 150;

    let info = device_info(client, key)?;
    let did = info["did"].clone();
    let mut values = Map::new();
    let mut errors = Map::new();
    let mut wanted: Vec<(String, i64, i64)> = Vec::new();

    for name in names {
        let Some(prop) = find_prop(&info, name) else {
            errors.insert(name.clone(), json!("不支持的属性"));
            continue;
        };
        let rw = prop["rw"].as_str().unwrap_or("");
        if !rw.contains('r') {
            errors.insert(name.clone(), json!(format!("属性 {name} 不可读取")));
            continue;
        }
        let (Some(siid), Some(piid)) = (
            prop["method"]["siid"].as_i64(),
            prop["method"]["piid"].as_i64(),
        ) else {
            errors.insert(name.clone(), json!("属性缺少 siid/piid"));
            continue;
        };
        wanted.push((name.clone(), siid, piid));
    }

    for chunk in wanted.chunks(MAX_BATCH) {
        let params = Value::Array(
            chunk
                .iter()
                .map(|(_, siid, piid)| json!({ "did": did, "siid": siid, "piid": piid }))
                .collect(),
        );
        match client.get_props(params) {
            Ok(result) => {
                let items = result_items(&result);
                for (name, siid, piid) in chunk {
                    let item = items.iter().find(|item| {
                        item["siid"].as_i64() == Some(*siid) && item["piid"].as_i64() == Some(*piid)
                    });
                    match item {
                        Some(item) => {
                            let code = item["code"].as_i64().unwrap_or(0);
                            if code == 0 {
                                values.insert(
                                    name.clone(),
                                    item.get("value").cloned().unwrap_or(Value::Null),
                                );
                            } else {
                                errors.insert(
                                    name.clone(),
                                    json!(format!(
                                        "读取失败, code: {code}, message: {}",
                                        error_message(code)
                                    )),
                                );
                            }
                        }
                        None => {
                            errors.insert(name.clone(), json!("云端未返回该属性"));
                        }
                    }
                }
            }
            Err(error) => {
                for (name, _, _) in chunk {
                    errors.insert(name.clone(), json!(error));
                }
            }
        }
    }

    if !wanted.is_empty() {
        client.sleep();
    }
    Ok(json!({ "values": Value::Object(values), "errors": Value::Object(errors) }))
}

/// Write many properties in one cloud round-trip.
///
/// Used by preset-style controls (mode + temperature + fan) so the user waits
/// once instead of once per property. Validation errors are reported per
/// property; valid items are still submitted.
pub fn set_props(
    client: &mut Client,
    key: &str,
    items: &[(String, Value)],
) -> Result<Value, String> {
    const MAX_BATCH: usize = 150;

    let info = device_info(client, key)?;
    let did = info["did"].clone();
    let mut values = Map::new();
    let mut errors = Map::new();
    let mut wanted: Vec<(String, i64, i64, Value)> = Vec::new();

    for (name, value) in items {
        let Some(prop) = find_prop(&info, name) else {
            errors.insert(name.clone(), json!("不支持的属性"));
            continue;
        };
        let rw = prop["rw"].as_str().unwrap_or("");
        if !rw.contains('w') {
            errors.insert(name.clone(), json!(format!("属性 {name} 不可写入")));
            continue;
        }
        let value = match coerce(&prop, value) {
            Ok(value) => value,
            Err(error) => {
                errors.insert(name.clone(), json!(error));
                continue;
            }
        };
        let (Some(siid), Some(piid)) = (
            prop["method"]["siid"].as_i64(),
            prop["method"]["piid"].as_i64(),
        ) else {
            errors.insert(name.clone(), json!("属性缺少 siid/piid"));
            continue;
        };
        wanted.push((name.clone(), siid, piid, value));
    }

    for chunk in wanted.chunks(MAX_BATCH) {
        let params = Value::Array(
            chunk
                .iter()
                .map(|(_, siid, piid, value)| {
                    json!({ "did": did, "siid": siid, "piid": piid, "value": value })
                })
                .collect(),
        );
        match client.set_props(params) {
            Ok(result) => {
                let items = result_items(&result);
                for (name, siid, piid, value) in chunk {
                    let item = items.iter().find(|item| {
                        item["siid"].as_i64() == Some(*siid) && item["piid"].as_i64() == Some(*piid)
                    });
                    match item {
                        Some(item) => {
                            let code = item["code"].as_i64().unwrap_or(0);
                            if code == 0 || code == 1 {
                                values.insert(name.clone(), value.clone());
                            } else {
                                errors.insert(
                                    name.clone(),
                                    json!(format!(
                                        "设置失败, code: {code}, message: {}",
                                        error_message(code)
                                    )),
                                );
                            }
                        }
                        None => {
                            errors.insert(name.clone(), json!("云端未返回该属性"));
                        }
                    }
                }
            }
            Err(error) => {
                for (name, _, _, _) in chunk {
                    errors.insert(name.clone(), json!(error));
                }
            }
        }
    }

    if !wanted.is_empty() && !client.is_dry_run() {
        client.sleep();
    }
    Ok(json!({
        "values": Value::Object(values),
        "errors": Value::Object(errors),
        "dry_run": client.is_dry_run()
    }))
}

pub fn set_prop(
    client: &mut Client,
    key: &str,
    prop_name: &str,
    value: Value,
) -> Result<Value, String> {
    let info = device_info(client, key)?;
    let prop = find_prop(&info, prop_name).ok_or_else(|| format!("不支持的属性: {prop_name}"))?;

    let rw = prop["rw"].as_str().unwrap_or("");
    if !rw.contains('w') {
        return Err(format!("属性 {prop_name} 不可写入"));
    }

    let value = coerce(&prop, &value)?;
    let params = json!([{
        "did": info["did"],
        "siid": prop["method"]["siid"],
        "piid": prop["method"]["piid"],
        "value": value,
    }]);
    let result = client.set_props(params)?;
    let item = first_item(&result);

    let code = item["code"].as_i64().unwrap_or(0);
    if code != 0 && code != 1 {
        return Err(format!(
            "设置失败, code: {code}, message: {}",
            error_message(code)
        ));
    }

    if !client.is_dry_run() {
        client.sleep();
    }
    Ok(json!({
        "code": code,
        "accepted": code == 1,
        "dry_run": client.is_dry_run()
    }))
}

/// Build the positional argument array the cloud actually reads.
///
/// Array params are already positional. Object params (what typed bindings send)
/// are mapped onto the action's declared `in` order — the cloud resolves action
/// arguments by position, so a flat key merge carries none of them and the
/// device answers `-704220025 Action 参数个数不匹配`.
///
/// A positional array cannot express a gap, so mapping stops at the first
/// missing argument: trailing spec arguments are commonly optional
/// (`silent-execution`) and may be omitted, but a hole in the middle would
/// shift later values into the wrong slots.
fn positional_params(params: &Option<Value>, action: &Value) -> Option<Vec<Value>> {
    match params {
        Some(Value::Array(items)) => (!items.is_empty()).then(|| items.clone()),
        Some(Value::Object(map)) => {
            let mut items = Vec::new();
            for name in action_in_names(action) {
                match object_param(map, &name) {
                    Some(value) => items.push(value.clone()),
                    None => break,
                }
            }
            (!items.is_empty()).then_some(items)
        }
        _ => None,
    }
}

/// Rebuild a rejected action request with the MIoT-spec positional `in` field.
///
/// The first attempt is thrown away wholesale: on the object path its flattened
/// argument keys are indistinguishable from plain fields, and leaving them in
/// place would keep the argument count wrong. Undeclared fields (`state`,
/// `silent-execution`, ...) are replayed so they are not silently dropped.
fn in_retry(info: &Value, action: &Value, items: Vec<Value>, params: &Option<Value>) -> Value {
    let mut retry = json!({
        "did": info["did"],
        "siid": action["method"]["siid"],
        "aiid": action["method"]["aiid"],
        "in": Value::Array(items),
    });
    if let (Some(extra), Some(obj)) = (object_extras(params, action), retry.as_object_mut()) {
        for (k, v) in extra {
            if !obj.contains_key(&k) {
                obj.insert(k, v);
            }
        }
    }
    retry
}

/// Build the first request for an action.
///
/// Array params keep `value` as the primary field: it is what the upstream
/// mijia-api proxy is known to accept, and the caller-side retry below falls
/// back to `in` if the cloud disagrees.
///
/// Object params get no such benefit of the doubt. The cloud resolves action
/// arguments *positionally*, so flattening `{"text-content": "hi"}` into the
/// request body delivers zero arguments and the device answers
/// `-704220025 Action 参数个数不匹配` — the macOS menu bar's "播放文本" bug.
/// When the spec gives us the order, send `in` straight away instead of
/// burning a request that is already known to fail.
fn first_request(info: &Value, action: &Value, params: &Option<Value>) -> Value {
    match (params, positional_params(params, action)) {
        (Some(Value::Object(_)), Some(items)) => in_retry(info, action, items, params),
        _ => {
            let mut method = json!({
                "did": info["did"],
                "siid": action["method"]["siid"],
                "aiid": action["method"]["aiid"],
            });
            match params {
                Some(Value::Array(items)) => {
                    method["value"] = Value::Array(items.clone());
                }
                Some(Value::Object(map)) => {
                    for (k, v) in map {
                        let k = k.trim_start_matches('_').to_string();
                        method[&k] = v.clone();
                    }
                }
                _ => {}
            }
            method
        }
    }
}

pub fn run_action(
    client: &mut Client,
    key: &str,
    action_name: &str,
    params: Option<Value>,
) -> Result<Value, String> {
    let info = device_info(client, key)?;
    let action =
        find_action(&info, action_name).ok_or_else(|| format!("不支持的动作: {action_name}"))?;

    let positional = positional_params(&params, &action);
    // Object params already go out positionally; only the array path still needs
    // the `value` -> `in` fallback.
    let needs_fallback = !matches!(params, Some(Value::Object(_)));

    let mut result = client.action(first_request(&info, &action, &params))?;
    if needs_fallback {
        if let Some(items) = positional {
            if is_param_error(&result) {
                result = client.action(in_retry(&info, &action, items, &params))?;
            }
        }
    }

    let code = result["code"].as_i64().unwrap_or(0);
    if code != 0 && code != 1 {
        return Err(format!(
            "执行失败, code: {code}, message: {}",
            error_message(code)
        ));
    }

    if !client.is_dry_run() {
        client.sleep();
    }
    let mut payload = action_payload(&result);
    if client.is_dry_run() {
        payload["dry_run"] = json!(true);
    }
    Ok(payload)
}

/// Normalise an action response for callers.
///
/// Some actions (`message-router post`, `play-text`, ...) return their result
/// in `out`; without it the console can only show "已执行" and has no way to
/// display the response. Keep `code` / `accepted` for every action so existing
/// callers are unaffected.
fn action_payload(result: &Value) -> Value {
    let code = result["code"].as_i64().unwrap_or(0);
    let mut payload = json!({ "code": code, "accepted": code == 1 });
    if let Some(out) = result.get("out") {
        payload["out"] = out.clone();
    }
    payload
}

fn coerce(prop: &Value, value: &Value) -> Result<Value, String> {
    let value_type = prop["type"].as_str().unwrap_or("");
    let coerced = match value_type {
        "bool" => match value {
            Value::Bool(b) => Value::Bool(*b),
            Value::String(s) => match s.to_lowercase().as_str() {
                "true" | "1" => Value::Bool(true),
                "false" | "0" => Value::Bool(false),
                _ => return Err(format!("无效布尔值: {s}")),
            },
            Value::Number(n) => match n.as_i64() {
                Some(0) => Value::Bool(false),
                Some(1) => Value::Bool(true),
                _ => return Err(format!("无效布尔值: {n}")),
            },
            _ => return Err(format!("无效布尔值: {value}")),
        },
        "int" | "uint" => {
            let n = match value {
                Value::Number(n) => n.as_i64(),
                Value::String(s) => s.parse::<i64>().ok(),
                _ => None,
            }
            .ok_or_else(|| format!("无效整数: {value}"))?;
            Value::from(n)
        }
        "float" => {
            let n = match value {
                Value::Number(n) => n.as_f64(),
                Value::String(s) => s.parse::<f64>().ok(),
                _ => None,
            }
            .ok_or_else(|| format!("无效浮点数: {value}"))?;
            Value::from(n)
        }
        "string" => Value::String(
            value
                .as_str()
                .ok_or_else(|| format!("无效字符串: {value}"))?
                .to_string(),
        ),
        other => return Err(format!("不支持的类型: {other}")),
    };

    if let Some(range) = prop["range"].as_array() {
        if range.len() >= 2 {
            let min = range[0].as_f64().unwrap_or(f64::MIN);
            let max = range[1].as_f64().unwrap_or(f64::MAX);
            if let Some(x) = coerced.as_f64() {
                if x < min || x > max {
                    return Err(format!("{x} 超出数值范围 [{min}, {max}]"));
                }
            }
        }
    }

    Ok(coerced)
}

fn error_message(code: i64) -> &'static str {
    match code {
        -10000 => "未知错误",
        -10001 => "服务不可用",
        -10002 => "参数无效",
        -10005 => "权限不足",
        -10007 => "设备离线或者不存在",
        // MIoT spec error codes: the last three digits carry the reason even
        // when the service prefix varies between cloud paths.
        _ => error_suffix(code)
            .and_then(suffix_message)
            .unwrap_or("未知错误"),
    }
}

/// Extract `YYY` from a MIoT `-70xxxxYYY` error code.
fn error_suffix(code: i64) -> Option<i64> {
    if code < 0 && (-code) / 1_000_000 == 704 {
        Some((-code) % 1000)
    } else {
        None
    }
}

/// Reasons shared by every `-70xxxxYYY` service prefix.
///
/// Taken from the MIoT spec error table used by `hass-xiaomi-miot`; the
/// decimal suffix is stable even when the code prefix differs.
fn suffix_message(suffix: i64) -> Option<&'static str> {
    match suffix {
        0 => Some("未知错误"),
        1 => Some("设备不存在"),
        2 => Some("服务不存在"),
        3 => Some("Property不存在"),
        4 => Some("Event不存在"),
        5 => Some("Action不存在"),
        6 => Some("设备描述不存在"),
        7 => Some("设备云端数据不存在"),
        8 => Some("IID 无效（PID / SID / AID 等）"),
        9 => Some("场景不存在"),
        11 => Some("设备离线"),
        13 => Some("Property不可读"),
        15 => Some("Action执行失败"),
        23 => Some("Property不可写"),
        25 => Some("Action参数个数不匹配"),
        33 => Some("Property不可订阅"),
        34 => Some("Action返回值错误"),
        35 => Some("Action参数错误"),
        36 => Some("设备操作超时（电池设备可能处于休眠）"),
        43 => Some("Property值错误"),
        100 => Some("设备在当前状态下无法执行此操作"),
        101 => Some("红外设备不支持此操作"),
        901 => Some("Token不存在或已过期"),
        902 => Some("Token无效"),
        903 => Some("授权已过期"),
        904 => Some("未授权的语音设备"),
        905 => Some("设备未绑定"),
        999 => Some("功能未上线"),
        _ => None,
    }
}

fn is_param_error(result: &Value) -> bool {
    let code = result["code"].as_i64().unwrap_or(0);
    matches!(error_suffix(code), Some(25 | 35))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_payload_keeps_outputs() {
        let result = json!({ "code": 0, "out": ["ok", 1] });
        assert_eq!(
            action_payload(&result),
            json!({ "code": 0, "accepted": false, "out": ["ok", 1] })
        );

        let result = json!({ "code": 1 });
        assert_eq!(
            action_payload(&result),
            json!({ "code": 1, "accepted": true })
        );
    }

    #[test]
    fn error_message_falls_back_to_suffix() {
        assert_eq!(error_message(-704030013), "Property不可读");
        assert_eq!(error_message(-704030023), "Property不可写");
        assert_eq!(error_message(-704040003), "Property不存在");
        assert_eq!(error_message(-704042011), "设备离线");
        assert_eq!(
            error_message(-704083036),
            "设备操作超时（电池设备可能处于休眠）"
        );
        // Same reason under a different service prefix.
        assert_eq!(
            error_message(-704999036),
            "设备操作超时（电池设备可能处于休眠）"
        );
        assert_eq!(error_message(-704999011), "设备离线");
        assert_eq!(error_message(-123456), "未知错误");
    }

    #[test]
    fn parameter_errors_trigger_in_fallback() {
        assert!(is_param_error(&json!({ "code": -704220025 })));
        assert!(is_param_error(&json!({ "code": -704220035 })));
        assert!(!is_param_error(&json!({ "code": 0 })));
        assert!(!is_param_error(&json!({ "code": -704042011 })));
    }

    #[test]
    fn object_params_rebuild_positional_in_array() {
        // `play-text` style action: two declared arguments, spec order preserved.
        let action = json!({
            "name": "play-text",
            "in": ["text-content", "silent-execution"],
        });
        let params = json!({ "text-content": "asd", "silent-execution": true });
        assert_eq!(
            positional_params(&Some(params.clone()), &action),
            Some(vec![json!("asd"), json!(true)])
        );

        // Everything is spec-declared here, so nothing leaks into extras.
        assert!(object_extras(&Some(params), &action).is_none());
    }

    #[test]
    fn object_params_allow_omitting_trailing_optional_argument() {
        // `silent-execution` is optional: text alone is a valid prefix.
        let action = json!({
            "name": "play-text",
            "in": ["text-content", "silent-execution"],
        });
        let params = json!({ "text-content": "asd" });
        assert_eq!(
            positional_params(&Some(params), &action),
            Some(vec![json!("asd")])
        );
    }

    #[test]
    fn object_params_with_middle_gap_skip_positional_rebuild() {
        // A positional array cannot carry a hole: with `text-content` absent the
        // remaining value would slide into its slot, so no rebuild happens.
        let action = json!({
            "name": "play-text",
            "in": ["text-content", "silent-execution"],
        });
        let params = json!({ "silent-execution": true });
        assert_eq!(positional_params(&Some(params), &action), None);
    }

    #[test]
    fn in_retry_rebuilds_request_from_scratch() {
        let info = json!({ "did": "123" });
        let action = json!({
            "name": "play-text",
            "method": { "siid": 5, "aiid": 3 },
            "in": ["text-content", "silent-execution"],
        });
        let params = json!({ "text-content": "asd", "silent-execution": true, "state": "playing" });

        let retry = in_retry(
            &info,
            &action,
            vec![json!("asd"), json!(true)],
            &Some(params),
        );
        assert_eq!(retry["did"], json!("123"));
        assert_eq!(retry["siid"], json!(5));
        assert_eq!(retry["aiid"], json!(3));
        assert_eq!(retry["in"], json!(["asd", true]));
        // Undeclared fields survive; declared ones only live in `in`.
        assert_eq!(retry["state"], json!("playing"));
        assert!(retry.get("text-content").is_none());
        assert!(retry.get("silent-execution").is_none());
    }

    #[test]
    fn in_retry_without_extras_is_just_the_positional_call() {
        let info = json!({ "did": "123" });
        let action = json!({
            "name": "play-text",
            "method": { "siid": 5, "aiid": 3 },
            "in": ["text-content"],
        });
        let params = json!(["要播报的文字"]);
        let retry = in_retry(&info, &action, vec![json!("要播报的文字")], &Some(params));
        assert_eq!(
            retry,
            json!({ "did": "123", "siid": 5, "aiid": 3, "in": ["要播报的文字"] })
        );
    }

    #[test]
    fn first_request_uses_in_for_object_params() {
        let info = json!({ "did": "123" });
        let action = json!({
            "name": "play-text",
            "method": { "siid": 5, "aiid": 3 },
            "in": ["text-content"],
        });
        let params = json!({ "text-content": "asd" });
        let request = first_request(&info, &action, &Some(params));
        // This is the whole macOS fix: the first request already carries `in`.
        assert_eq!(request["in"], json!(["asd"]));
        assert!(request.get("text-content").is_none());
    }

    #[test]
    fn first_request_uses_value_for_array_params() {
        let info = json!({ "did": "123" });
        let action = json!({
            "name": "play-text",
            "method": { "siid": 5, "aiid": 3 },
            "in": ["text-content"],
        });
        let request = first_request(&info, &action, &Some(json!(["hi"])));
        // Array params keep the upstream `value` field for compatibility.
        assert_eq!(request["value"], json!(["hi"]));
        assert!(request.get("in").is_none());
    }

    #[test]
    fn first_request_without_spec_order_keeps_flat_object() {
        let info = json!({ "did": "123" });
        let action = json!({ "name": "play-text", "method": { "siid": 5, "aiid": 3 } });
        let request = first_request(&info, &action, &Some(json!({ "text-content": "asd" })));
        // No declared order, so there is nothing to build `in` from.
        assert!(request.get("in").is_none());
        assert_eq!(request["text-content"], json!("asd"));
    }

    #[test]
    fn first_request_without_params_is_bare_method() {
        let info = json!({ "did": "123" });
        let action = json!({ "name": "toggle", "method": { "siid": 2, "aiid": 1 } });
        let request = first_request(&info, &action, &None);
        assert_eq!(request, json!({ "did": "123", "siid": 2, "aiid": 1 }));
    }

    #[test]
    fn array_params_stay_positional() {
        let action = json!({ "name": "play-text", "in": ["text-content"] });
        let params = json!(["要播报的文字"]);
        assert_eq!(
            positional_params(&Some(params), &action),
            Some(vec![json!("要播报的文字")])
        );
        // No params at all means nothing to retry with.
        assert_eq!(positional_params(&None, &action), None);
        assert_eq!(positional_params(&Some(json!({})), &action), None);
    }

    #[test]
    fn object_params_keep_undeclared_fields_as_extras() {
        let action = json!({ "name": "play-text", "in": ["text-content"] });
        let params = json!({ "text-content": "asd", "state": "playing" });

        let map = params.as_object().unwrap();
        assert_eq!(object_param(map, "text-content"), Some(&json!("asd")));
        // Underscore-prefixed spelling resolves to the same argument.
        let dotted = json!({ "_text-content": "hey" });
        assert_eq!(
            object_param(dotted.as_object().unwrap(), "text-content"),
            Some(&json!("hey"))
        );

        let extras = object_extras(&Some(params), &action).unwrap();
        assert_eq!(extras.get("state"), Some(&json!("playing")));
        assert!(!extras.contains_key("text-content"));
    }

    #[test]
    fn object_params_without_spec_order_do_not_retry() {
        // No declared `in` order means we cannot build a positional array;
        // sending a guessed one would be worse than surfacing the cloud error.
        let action = json!({ "name": "play-text" });
        let params = json!({ "text-content": "asd" });
        assert_eq!(positional_params(&Some(params.clone()), &action), None);
        assert!(action_in_names(&action).is_empty());
        // The undeclared field still rides along as an extra.
        let extras = object_extras(&Some(params), &action).unwrap();
        assert_eq!(extras.get("text-content"), Some(&json!("asd")));
    }
}
