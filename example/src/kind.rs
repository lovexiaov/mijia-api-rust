//! Coarse device category derived from the MIoT spec type.
//!
//! The UI uses this to pick a template without having to fetch the full spec
//! for every device up front. Unknown devices fall back to `generic` and are
//! still fully usable through the property list.

pub fn device_kind(spec_type: &str, model: &str) -> &'static str {
    let category = spec_type.split(':').nth(3).unwrap_or("");

    match category {
        "light" => "light",
        "switch" => "switch",
        "outlet" | "plug" => "plug",
        "temperature-humidity-sensor" => "climate-sensor",
        "air-conditioner" => "air-conditioner",
        "hood" => "hood",
        "air-fryer" => "air-fryer",
        "scale" => "scale",
        "speaker" => "speaker",
        "television" => "tv",
        "video-doorbell" => "doorbell",
        _ => {
            let model = model.to_ascii_lowercase();
            if model.contains("light") {
                "light"
            } else if model.contains("aircondition") {
                "air-conditioner"
            } else if model.contains("sensor_ht") {
                "climate-sensor"
            } else if model.contains("plug") {
                "plug"
            } else if model.contains("switch") {
                "switch"
            } else if model.contains("fryer") {
                "air-fryer"
            } else if model.contains("hood") {
                "hood"
            } else if model.contains("scale") {
                "scale"
            } else if model.contains("speaker") {
                "speaker"
            } else if model.starts_with("xiaomi.tv") {
                "tv"
            } else if model.contains("cateye") || model.contains("doorbell") {
                "doorbell"
            } else {
                "generic"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_category_wins() {
        assert_eq!(
            device_kind(
                "urn:miot-spec-v2:device:speaker:0000A015:xiaomi-l05c:1",
                "xiaomi.wifispeaker.l05c"
            ),
            "speaker"
        );
        assert_eq!(
            device_kind(
                "urn:miot-spec-v2:device:light:0000A001:test:1",
                "vendor.plug.x"
            ),
            "light"
        );
    }

    #[test]
    fn model_is_the_fallback() {
        assert_eq!(device_kind("", "xiaomi.wifispeaker.l05c"), "speaker");
        assert_eq!(device_kind("", "xiaomi.tv.v1"), "tv");
        assert_eq!(device_kind("", "unknown.device"), "generic");
    }
}
