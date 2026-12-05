import Foundation

/// Any JSON value, used for device property payloads whose type depends on the
/// MIoT spec (`bool`, `int`, `float`, `string`, …).
enum JSONValue: Codable, Hashable {
    case null
    case bool(Bool)
    case int(Int)
    case double(Double)
    case string(String)
    case array([JSONValue])
    case object([String: JSONValue])

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        if container.decodeNil() {
            self = .null
        } else if let value = try? container.decode(Bool.self) {
            self = .bool(value)
        } else if let value = try? container.decode(Int.self) {
            self = .int(value)
        } else if let value = try? container.decode(Double.self) {
            self = .double(value)
        } else if let value = try? container.decode(String.self) {
            self = .string(value)
        } else if let value = try? container.decode([JSONValue].self) {
            self = .array(value)
        } else if let value = try? container.decode([String: JSONValue].self) {
            self = .object(value)
        } else {
            throw DecodingError.dataCorruptedError(
                in: container,
                debugDescription: "不支持的 JSON 值"
            )
        }
    }

    func encode(to encoder: Encoder) throws {
        var container = encoder.singleValueContainer()
        switch self {
        case .null:
            try container.encodeNil()
        case .bool(let value):
            try container.encode(value)
        case .int(let value):
            try container.encode(value)
        case .double(let value):
            try container.encode(value)
        case .string(let value):
            try container.encode(value)
        case .array(let value):
            try container.encode(value)
        case .object(let value):
            try container.encode(value)
        }
    }

    var boolValue: Bool? {
        if case .bool(let value) = self { return value }
        return nil
    }

    var intValue: Int? {
        switch self {
        case .int(let value): return value
        case .double(let value): return Int(value)
        case .string(let value): return Int(value)
        default: return nil
        }
    }

    var doubleValue: Double? {
        switch self {
        case .int(let value): return Double(value)
        case .double(let value): return value
        case .string(let value): return Double(value)
        default: return nil
        }
    }

    var stringValue: String? {
        if case .string(let value) = self { return value }
        return nil
    }

    /// Bridge to `JSONSerialization`, which is how params cross the C ABI.
    var anyValue: Any {
        switch self {
        case .null: return NSNull()
        case .bool(let value): return value
        case .int(let value): return value
        case .double(let value): return value
        case .string(let value): return value
        case .array(let value): return value.map(\.anyValue)
        case .object(let value): return value.mapValues(\.anyValue)
        }
    }

    var displayText: String {
        switch self {
        case .null: return "—"
        case .bool(let value): return value ? "开" : "关"
        case .int(let value): return String(value)
        case .double(let value):
            return value.rounded() == value
                ? String(Int(value))
                : String(format: "%.1f", value)
        case .string(let value): return value
        case .array(let value):
            return value.map(\.displayText).joined(separator: ", ")
        case .object:
            return "…"
        }
    }
}

struct APIError: LocalizedError, CustomStringConvertible {
    let message: String

    init(_ message: String) {
        self.message = message
    }

    var errorDescription: String? { message }
    var description: String { message }
}

struct Health: Decodable {
    let ok: Bool?
    let available: Bool?
    let version: String?
    let abi: Int?
    let upstreamCommit: String?
    let dryRun: Bool?
}

struct Device: Identifiable, Decodable, Equatable {
    let did: String
    let name: String
    let model: String?
    let online: Bool?
    let home: String?
    let room: String?
    let specType: String?
    var state: [String: JSONValue]?

    var id: String { did }
    var isOnline: Bool { online ?? true }

    /// Derived locally; the core returns the raw cloud record, whose category
    /// mapping lives in `example/src/kind.rs`.
    var kind: String { DeviceKind.of(specType: specType, model: model) }

    enum CodingKeys: String, CodingKey {
        case did, name, model, home, room, state, specType
        case online = "isOnline"
    }
}

/// Mirrors `device_kind` from the web console's `kind.rs`.
enum DeviceKind {
    static func of(specType: String?, model: String?) -> String {
        let parts = (specType ?? "").split(separator: ":")
        let category = parts.count > 3 ? String(parts[3]) : ""

        switch category {
        case "light": return "light"
        case "switch": return "switch"
        case "outlet", "plug": return "plug"
        case "temperature-humidity-sensor": return "climate-sensor"
        case "air-conditioner": return "air-conditioner"
        case "hood": return "hood"
        case "air-fryer": return "air-fryer"
        case "scale": return "scale"
        case "speaker": return "speaker"
        case "television": return "tv"
        case "video-doorbell": return "doorbell"
        default:
            let model = (model ?? "").lowercased()
            if model.contains("light") { return "light" }
            if model.contains("aircondition") { return "air-conditioner" }
            if model.contains("sensor_ht") { return "climate-sensor" }
            if model.contains("plug") { return "plug" }
            if model.contains("switch") { return "switch" }
            if model.contains("fryer") { return "air-fryer" }
            if model.contains("hood") { return "hood" }
            if model.contains("scale") { return "scale" }
            if model.contains("speaker") { return "speaker" }
            if model.hasPrefix("xiaomi.tv") { return "tv" }
            if model.contains("cateye") || model.contains("doorbell") { return "doorbell" }
            return "generic"
        }
    }
}

struct Scene: Identifiable, Decodable, Equatable {
    let sceneId: String
    let name: String
    let homeId: String?

    var id: String { sceneId }
}

struct DeviceInfo: Decodable {
    let did: String
    let name: String
    let model: String?
    let specType: String?
    let kind: String?
    let properties: [MiotProperty]
    let actions: [MiotAction]
    let values: [String: JSONValue]?
}

struct MiotProperty: Decodable, Identifiable, Hashable {
    let name: String
    let service: String?
    let description: String?
    let type: String?
    let rw: String?
    let range: [Double]?
    let valueList: [ValueEntry]?

    var id: String { name }

    var isReadable: Bool { (rw ?? "").contains("r") }
    var isWritable: Bool { (rw ?? "").contains("w") }

    /// Only scalar properties get a native control; nested payloads fall back to
    /// their current value as read-only text.
    var isSimple: Bool {
        ["bool", "int", "uint", "float", "string"].contains(type ?? "")
    }

    var title: String {
        let parts = (description ?? "")
            .split(separator: "/")
            .map { $0.trimmingCharacters(in: .whitespaces) }
        if parts.count >= 2, !parts[1].isEmpty {
            return parts[1]
        }
        if let first = parts.first, !first.isEmpty {
            return first
        }
        return name
    }
}

struct ValueEntry: Decodable, Identifiable, Hashable {
    let value: JSONValue
    let description: String?
    let descZhCn: String?

    var id: String { "\(value)-\(label)" }

    var label: String {
        let zh = (descZhCn ?? "").trimmingCharacters(in: .whitespaces)
        if !zh.isEmpty { return zh }
        let en = (description ?? "").trimmingCharacters(in: .whitespaces)
        return en.isEmpty ? value.displayText : en
    }
}

struct MiotAction: Decodable, Identifiable, Hashable {
    let name: String
    let service: String?
    let description: String?
    let input: [String]?

    var id: String { "\(service ?? "")/\(name)" }

    var title: String {
        let parts = (description ?? "")
            .split(separator: "/")
            .map { $0.trimmingCharacters(in: .whitespaces) }
        if parts.count >= 2, !parts[1].isEmpty {
            return parts[1]
        }
        if let first = parts.first, !first.isEmpty {
            return first
        }
        return name
    }

    enum CodingKeys: String, CodingKey {
        case name, service, description
        case input = "in"
    }
}

struct BatchValues: Decodable {
    let values: [String: JSONValue]
    let errors: [String: JSONValue]?
}

struct WriteResult: Decodable {
    let code: Int?
    let dryRun: Bool?
}

struct SceneResult: Decodable {
    let code: Int?
    let dryRun: Bool?
    let scene: String?
}

struct LoginBegin: Decodable {
    let refreshed: Bool?
    let qrUrl: String?
    let loginUrl: String?
    let message: String?
}
