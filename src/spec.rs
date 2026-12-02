use std::collections::HashMap;

use serde_json::{json, Map, Value};

/// Port of mijiaAPI.devices.get_device_info's parsing stage.
pub fn parse(spec_type: &str, content: &Value) -> Value {
    let mut properties: Vec<Value> = Vec::new();
    let mut actions: Vec<Value> = Vec::new();

    let services = content["services"].as_array().cloned().unwrap_or_default();
    for svc in services {
        let svc_type = svc["type"].as_str().unwrap_or("");
        if short_name(svc_type) == "device-information" {
            continue;
        }
        let siid = svc["iid"].as_i64().unwrap_or(0);

        for prop in svc["properties"].as_array().cloned().unwrap_or_default() {
            let piid = prop["iid"].as_i64().unwrap_or(0);
            let format = prop["format"].as_str().unwrap_or("");
            let value_type = if format.starts_with("int") {
                "int"
            } else if format.starts_with("uint") {
                "uint"
            } else {
                format
            };

            let access = prop["access"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>();
            let mut rw = String::new();
            if access.iter().any(|a| a == "read") {
                rw.push('r');
            }
            if access.iter().any(|a| a == "write") {
                rw.push('w');
            }

            let value_list = prop
                .get("value-list")
                .and_then(|v| v.as_array())
                .map(|list| {
                    list.iter()
                        .map(|item| {
                            let mut m = Map::new();
                            m.insert("value".to_string(), item["value"].clone());
                            m.insert("description".to_string(), item["description"].clone());
                            if let Some(comment) = item.get("comment") {
                                m.insert("desc_zh_cn".to_string(), comment.clone());
                            }
                            Value::Object(m)
                        })
                        .collect::<Vec<_>>()
                });

            properties.push(json!({
                "name": short_name(prop["type"].as_str().unwrap_or("")),
                "service": short_name(svc_type),
                "description": description(&prop),
                "type": value_type,
                "rw": rw,
                "range": prop.get("value-range").cloned().unwrap_or(Value::Null),
                "value_list": value_list,
                "method": { "siid": siid, "piid": piid },
            }));
        }

        for act in svc["actions"].as_array().cloned().unwrap_or_default() {
            let aiid = act["iid"].as_i64().unwrap_or(0);
            actions.push(json!({
                "name": short_name(act["type"].as_str().unwrap_or("")),
                "service": short_name(svc_type),
                "description": description(&act),
                "in": action_param_keys(&act, "in", siid),
                "out": action_param_keys(&act, "out", siid),
                "method": { "siid": siid, "aiid": aiid },
            }));
        }
    }

    dedup(&mut properties, "piid");
    dedup(&mut actions, "aiid");
    resolve_action_params(&mut actions, &properties);

    json!({
        "version": 2,
        "name": content["description"].clone(),
        "spec_type": spec_type,
        "properties": properties,
        "actions": actions,
    })
}

/// Action `in` / `out` entries refer to property `iid`s in the same service.
/// Keep a stable `siid.piid` key here and resolve it to the final property
/// name after duplicate names have been deduped.
fn action_param_keys(act: &Value, key: &str, siid: i64) -> Vec<String> {
    act[key]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| item.as_i64())
        .map(|piid| format!("{siid}.{piid}"))
        .collect()
}

fn resolve_action_params(actions: &mut [Value], properties: &[Value]) {
    let names = properties
        .iter()
        .filter_map(|prop| {
            let siid = prop["method"]["siid"].as_i64()?;
            let piid = prop["method"]["piid"].as_i64()?;
            let name = prop["name"].as_str()?;
            Some((format!("{siid}.{piid}"), name.to_string()))
        })
        .collect::<HashMap<_, _>>();

    for action in actions {
        for key in ["in", "out"] {
            let Some(items) = action[key].as_array().cloned() else {
                continue;
            };
            let resolved = items
                .into_iter()
                .map(|item| {
                    let key = item.as_str().unwrap_or("");
                    json!(names.get(key).cloned().unwrap_or_else(|| key.to_string()))
                })
                .collect::<Vec<_>>();
            action[key] = Value::Array(resolved);
        }
    }
}

fn short_name(urn: &str) -> &str {
    urn.split(':').nth(3).unwrap_or(urn)
}

fn description(node: &Value) -> String {
    let desc = node["description"].as_str().unwrap_or("");
    let comment = node.get("comment").and_then(|v| v.as_str()).unwrap_or("");
    format!("{desc} / {comment}")
        .trim_end_matches([' ', '/'])
        .to_string()
}

fn dedup(items: &mut [Value], iid_key: &str) {
    let counts = count_names(items);
    for item in items.iter_mut() {
        let name = item["name"].as_str().unwrap_or("").to_string();
        if counts.get(&name).copied().unwrap_or(0) > 1 {
            let siid = item["method"]["siid"].as_i64().unwrap_or(0);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("name".to_string(), json!(format!("{name}-{siid}")));
            }
        }
    }

    let counts = count_names(items);
    for item in items.iter_mut() {
        let name = item["name"].as_str().unwrap_or("").to_string();
        if counts.get(&name).copied().unwrap_or(0) > 1 {
            let iid = item["method"][iid_key].as_i64().unwrap_or(0);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("name".to_string(), json!(format!("{name}-{iid}")));
            }
        }
    }
}

fn count_names(items: &[Value]) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for item in items {
        let name = item["name"].as_str().unwrap_or("").to_string();
        *counts.entry(name).or_insert(0) += 1;
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_params_resolve_to_final_property_names() {
        let content = json!({
            "description": "Speaker",
            "services": [
                {
                    "iid": 2,
                    "type": "urn:miot-spec-v2:service:speaker:0000781C:test:1",
                    "properties": [
                        {
                            "iid": 1,
                            "type": "urn:miot-spec-v2:property:volume:00000034:test:1",
                            "format": "uint8",
                            "access": ["read", "write"],
                            "value-range": [0, 100, 1]
                        }
                    ],
                    "actions": []
                },
                {
                    "iid": 4,
                    "type": "urn:miot-spec-v2:service:microphone:00007826:test:1",
                    "properties": [
                        {
                            "iid": 1,
                            "type": "urn:miot-spec-v2:property:mute:0000001A:test:1",
                            "format": "bool",
                            "access": ["read", "write"]
                        }
                    ],
                    "actions": []
                },
                {
                    "iid": 5,
                    "type": "urn:miot-spec-v2:service:intelligent-speaker:0000789B:test:1",
                    "properties": [
                        {
                            "iid": 1,
                            "type": "urn:miot-spec-v2:property:text-content:00000038:test:1",
                            "format": "string",
                            "access": []
                        },
                        {
                            "iid": 2,
                            "type": "urn:miot-spec-v2:property:silent-execution:00000039:test:1",
                            "format": "bool",
                            "access": []
                        }
                    ],
                    "actions": [
                        {
                            "iid": 4,
                            "type": "urn:miot-spec-v2:action:execute-text-directive:00002842:test:1",
                            "description": "Execute Text Directive",
                            "in": [1, 2],
                            "out": []
                        }
                    ]
                }
            ]
        });

        let parsed = parse("urn:miot-spec-v2:device:speaker:0000A015:test:1", &content);
        assert_eq!(parsed["properties"][1]["service"], "microphone");
        let action = &parsed["actions"][0];
        assert_eq!(action["service"], "intelligent-speaker");
        assert_eq!(action["in"], json!(["text-content", "silent-execution"]));
        assert_eq!(action["out"], json!([]));
    }
}
