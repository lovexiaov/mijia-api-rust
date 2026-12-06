import Foundation
import MijiaCore

/// In-process client over the Rust core's C ABI.
///
/// There is no local HTTP service and no child process: every call marshals
/// JSON across the C boundary on a private serial queue, while the core keeps
/// its own credential, caches, pacing and dry-run state. This is the same
/// `mijia_call` entry point exposed to the iOS/Android bindings.
final class CoreClient: @unchecked Sendable {
    // All mutable state (the core handle) is only touched on `queue`, so the
    // unchecked conformance is intentional.
    private let queue = DispatchQueue(label: "dev.mijia.core", qos: .userInitiated)
    private let authPath: String?

    private var core: MijiaClient?
    private(set) var dryRun: Bool

    private let decoder: JSONDecoder = {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        return decoder
    }()

    init(authPath: String?, dryRun: Bool) throws {
        self.authPath = authPath
        self.dryRun = dryRun
        Self.applyDryRunEnv(dryRun)
        self.core = try MijiaClient(authPath: authPath)
    }

    func close() {
        queue.sync {
            core?.close()
            core = nil
        }
    }

    /// Rebuild the core so a dry-run change takes effect.
    ///
    /// The Rust client reads `MIJIA_DRY_RUN` when it is constructed, so the
    /// switch is applied by replacing the context rather than mutating it.
    func recreate(dryRun: Bool) async throws {
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            queue.async {
                self.core?.close()
                self.core = nil
                Self.applyDryRunEnv(dryRun)
                do {
                    self.core = try MijiaClient(authPath: self.authPath)
                    self.dryRun = dryRun
                    continuation.resume()
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    // MARK: - Reads

    func health() async throws -> Health {
        let info = try await decode(BuildInfo.self, method: "build_info")
        let availability = try await decode(AvailableInfo.self, method: "available")
        return Health(
            ok: true,
            available: availability.available,
            version: info.version,
            abi: info.abi,
            upstreamCommit: info.upstreamCommit,
            dryRun: info.dryRun
        )
    }

    func devices() async throws -> [Device] {
        try await decode([Device].self, method: "list_devices")
    }

    func scenes() async throws -> [Scene] {
        try await decode([Scene].self, method: "list_scenes")
    }

    func deviceInfo(did: String) async throws -> DeviceInfo {
        try await decode(DeviceInfo.self, method: "device_info", params: ["device": did])
    }

    func props(did: String, names: [String]) async throws -> BatchValues {
        guard !names.isEmpty else {
            return BatchValues(values: [:], errors: nil)
        }
        return try await decode(
            BatchValues.self,
            method: "get_props",
            params: ["device": did, "props": names]
        )
    }

    // MARK: - Writes

    func setProp(did: String, prop: String, value: JSONValue) async throws -> WriteResult {
        try await decode(
            WriteResult.self,
            method: "set_prop",
            params: ["device": did, "prop": prop, "value": value.anyValue]
        )
    }

    func runAction(
        did: String,
        action: String,
        params: [String: JSONValue]?
    ) async throws -> WriteResult {
        var payload: [String: Any] = ["device": did, "action": action]
        if let params {
            payload["params"] = params.mapValues(\.anyValue)
        }
        return try await decode(WriteResult.self, method: "run_action", params: payload)
    }

    func runScene(scene: String) async throws -> SceneResult {
        try await decode(SceneResult.self, method: "run_scene", params: ["scene": scene])
    }

    // MARK: - Login

    func loginBegin() async throws -> LoginBegin {
        try await decode(LoginBegin.self, method: "login_begin")
    }

    /// A successful response means the user scanned and confirmed the QR code.
    /// The core blocks for up to `timeout` seconds while waiting. The caller
    /// keeps polling until the QR expires; a timeout here is not a failure.
    func loginPoll(timeout: TimeInterval = 30) async throws {
        let seconds = max(5, min(120, Int(timeout.rounded())))
        _ = try await callData("login_poll", params: ["timeout": seconds])
    }

    // MARK: - Transport

    private func decode<T: Decodable>(
        _ type: T.Type,
        method: String,
        params: [String: Any] = [:]
    ) async throws -> T {
        let data = try await callData(method, params: params)
        do {
            return try decoder.decode(T.self, from: data)
        } catch {
            throw MijiaError("无法解析 \(method) 响应: \(error.localizedDescription)")
        }
    }

    private func callData(_ method: String, params: [String: Any]) async throws -> Data {
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Data, Error>) in
            queue.async {
                guard let core = self.core else {
                    continuation.resume(throwing: MijiaError("核心已关闭"))
                    return
                }
                do {
                    continuation.resume(
                        returning: try core.callData(method, params: params)
                    )
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    private static func applyDryRunEnv(_ on: Bool) {
        setenv("MIJIA_DRY_RUN", on ? "1" : "0", 1)
    }
}

private struct BuildInfo: Decodable {
    let version: String?
    let abi: Int?
    let upstreamCommit: String?
    let dryRun: Bool?
}

private struct AvailableInfo: Decodable {
    let available: Bool?
}
