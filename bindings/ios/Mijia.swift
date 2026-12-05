import Foundation
import MijiaCore

/// Error raised by the Rust core, carrying the message produced there.
public struct MijiaError: LocalizedError, CustomStringConvertible {
    public let message: String

    public init(_ message: String) {
        self.message = message
    }

    public var errorDescription: String? { message }
    public var description: String { message }
}

/// Thin Swift shell over the `mijia.h` C ABI.
///
/// The Rust core owns the protocol; this type only marshals JSON and converts
/// C error strings into Swift errors. One instance is safe to share between
/// threads: the core serializes calls internally with a mutex.
///
/// ```swift
/// let mijia = try MijiaClient(authPath: Bundle.main.path(forResource: "auth", ofType: "json"))
/// let devices = try mijia.listDevices()
/// let value = try mijia.getProp(device: "温湿度计", prop: "temperature")
/// ```
public final class MijiaClient {
    private var ctx: OpaquePointer?

    /// ABI version of the linked core.
    public static var abiVersion: UInt32 { mijia_abi_version() }

    /// Create a context.
    ///
    /// - Parameter authPath: path to `auth.json`; `nil` falls back to
    ///   `~/.config/mijia-api/auth.json`. On iOS an explicit path (usually in
    ///   Application Support) is normally required.
    public init(authPath: String? = nil) throws {
        var error: UnsafeMutablePointer<CChar>?

        let ctx: OpaquePointer? = authPath.withCStringOrNil { path in
            mijia_new(path, &error)
        }

        guard let ctx else {
            throw MijiaError(Self.take(error) ?? "mijia_new failed")
        }
        self.ctx = ctx
    }

    deinit {
        if let ctx {
            mijia_free(ctx)
        }
    }

    /// Invoke a core method. `params` is any JSON-serializable value
    /// (a dictionary, an array, or a raw JSON string).
    @discardableResult
    public func call(_ method: String, params: Any = [String: Any]()) throws -> Any {
        let data = try callData(method, params: params)
        return try JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed])
    }

    /// Same as `call`, but returns the raw JSON bytes so callers can decode
    /// directly into their own `Codable` types without an intermediate
    /// `JSONSerialization` object.
    public func callData(_ method: String, params: Any = [String: Any]()) throws -> Data {
        guard let ctx else {
            throw MijiaError("MijiaClient is closed")
        }

        let payload = try Self.encode(params)
        var error: UnsafeMutablePointer<CChar>?
        var raw: UnsafeMutablePointer<CChar>?

        method.withCString { m in
            payload.withCString { p in
                raw = mijia_call(ctx, m, p, &error)
            }
        }

        guard let raw else {
            throw MijiaError(Self.take(error) ?? "\(method) failed")
        }
        defer { mijia_free_string(raw) }

        return Data(bytes: raw, count: strlen(raw))
    }

    /// Release the core context early. Safe to call more than once.
    public func close() {
        if let ctx {
            mijia_free(ctx)
            self.ctx = nil
        }
    }

    // MARK: - Convenience wrappers

    public func ping() throws -> [String: Any] {
        try call("ping") as? [String: Any] ?? [:]
    }

    public func buildInfo() throws -> [String: Any] {
        try call("build_info") as? [String: Any] ?? [:]
    }

    public func available() throws -> Bool {
        let result = try call("available") as? [String: Any]
        return result?["available"] as? Bool ?? false
    }

    public func login() throws -> Any {
        try call("login")
    }

    public func loginBegin() throws -> Any {
        try call("login_begin")
    }

    public func loginPoll(timeout: Int = 120) throws -> Any {
        try call("login_poll", params: ["timeout": timeout])
    }

    public func listHomes() throws -> [Any] {
        try call("list_homes") as? [Any] ?? []
    }

    public func listDevices() throws -> [[String: Any]] {
        try call("list_devices") as? [[String: Any]] ?? []
    }

    public func listScenes() throws -> [Any] {
        try call("list_scenes") as? [Any] ?? []
    }

    public func runScene(_ scene: String) throws -> [String: Any] {
        try call("run_scene", params: ["scene": scene]) as? [String: Any] ?? [:]
    }

    public func listConsumables(homeId: String? = nil) throws -> [Any] {
        var params: [String: Any] = [:]
        if let homeId { params["home_id"] = homeId }
        return try call("list_consumables", params: params) as? [Any] ?? []
    }

    public func statistics(_ query: Any) throws -> Any {
        try call("statistics", params: ["params": query])
    }

    public func spec(_ specType: String) throws -> Any {
        try call("spec", params: ["spec_type": specType])
    }

    public func deviceInfo(_ device: String) throws -> [String: Any] {
        try call("device_info", params: ["device": device]) as? [String: Any] ?? [:]
    }

    public func getProp(device: String, prop: String) throws -> Any? {
        let result = try call("get_prop", params: ["device": device, "prop": prop]) as? [String: Any]
        return result?["value"]
    }

    public func setProp(device: String, prop: String, value: Any) throws -> [String: Any] {
        try call(
            "set_prop",
            params: ["device": device, "prop": prop, "value": value]
        ) as? [String: Any] ?? [:]
    }

    public func runAction(device: String, action: String, params: [String: Any]? = nil) throws -> [String: Any] {
        var payload: [String: Any] = ["device": device, "action": action]
        if let params { payload["params"] = params }
        return try call("run_action", params: payload) as? [String: Any] ?? [:]
    }

    // MARK: - Marshalling

    private static func encode(_ value: Any) throws -> String {
        if let text = value as? String { return text }
        guard JSONSerialization.isValidJSONObject(value) else {
            throw MijiaError("params is not JSON-serializable: \(type(of: value))")
        }
        let data = try JSONSerialization.data(withJSONObject: value, options: [.fragmentsAllowed])
        guard let text = String(data: data, encoding: .utf8) else {
            throw MijiaError("params is not valid UTF-8")
        }
        return text
    }

    private static func take(_ pointer: UnsafeMutablePointer<CChar>?) -> String? {
        guard let pointer else { return nil }
        defer { mijia_free_string(pointer) }
        return String(cString: pointer)
    }
}

private extension Optional where Wrapped == String {
    /// Run `body` with a C string, or `nil` when the wrapped value is `nil`.
    func withCStringOrNil<Result>(
        _ body: (UnsafePointer<CChar>?) -> Result
    ) -> Result {
        switch self {
        case .none:
            return body(nil)
        case .some(let value):
            return value.withCString { body($0) }
        }
    }
}
