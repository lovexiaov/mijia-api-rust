use serde_json::{json, Value};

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

    client.sleep();
    Ok(json!({ "code": code, "accepted": code == 1 }))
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

    let mut method = json!({
        "did": info["did"],
        "siid": action["method"]["siid"],
        "aiid": action["method"]["aiid"],
    });

    match params {
        Some(Value::Array(items)) => {
            method["value"] = Value::Array(items);
        }
        Some(Value::Object(map)) => {
            for (k, v) in map {
                let k = k.trim_start_matches('_').to_string();
                method[&k] = v;
            }
        }
        _ => {}
    }

    let result = client.action(method)?;
    let code = result["code"].as_i64().unwrap_or(0);
    if code != 0 && code != 1 {
        return Err(format!(
            "执行失败, code: {code}, message: {}",
            error_message(code)
        ));
    }

    client.sleep();
    Ok(action_payload(&result))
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
        -704030013 => "Property不可读",
        -704030023 => "Property不可写",
        -704040003 => "Property不存在",
        -704040005 => "Action不存在",
        -704042011 => "设备离线",
        -704053100 => "设备在当前状态下无法执行此操作",
        -704083036 => "设备操作超时（电池设备可能处于休眠）",
        -704220035 => "Action参数错误",
        -704220043 => "Property值错误",
        _ => "未知错误",
    }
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
}
