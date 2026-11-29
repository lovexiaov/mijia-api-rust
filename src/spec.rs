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
                "description": description(&act),
                "method": { "siid": siid, "aiid": aiid },
            }));
        }
    }

    dedup(&mut properties, "piid");
    dedup(&mut actions, "aiid");

    json!({
        "version": 2,
        "name": content["description"].clone(),
        "spec_type": spec_type,
        "properties": properties,
        "actions": actions,
    })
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
