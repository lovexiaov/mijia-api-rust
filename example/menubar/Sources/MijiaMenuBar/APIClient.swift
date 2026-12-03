import Foundation

/// Thin async client for the local `mijia-web` JSON API.
///
/// The Rust service owns the protocol and the credential; this client only
/// transports JSON. Keeping the boundary at HTTP means the native SwiftUI app
/// and the web console share exactly the same backend behaviour.
struct MijiaAPI {
    let port: Int

    var baseURL: URL {
        URL(string: "http://127.0.0.1:\(port)") ?? URL(string: "http://127.0.0.1:8787")!
    }

    private let decoder: JSONDecoder = {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        return decoder
    }()

    // MARK: - Reads

    func health(timeout: TimeInterval = 6) async throws -> Health {
        try await get("/api/health", timeout: timeout)
    }

    func devices() async throws -> [Device] {
        try await get("/api/devices")
    }

    func scenes() async throws -> [Scene] {
        try await get("/api/scenes")
    }

    func deviceInfo(did: String) async throws -> DeviceInfo {
        try await get("/api/devices/\(escape(did))")
    }

    func props(did: String, names: [String]) async throws -> BatchValues {
        guard !names.isEmpty else {
            return BatchValues(values: [:], errors: nil)
        }
        return try await get(
            "/api/devices/\(escape(did))/props",
            query: [URLQueryItem(name: "names", value: names.joined(separator: ","))]
        )
    }

    // MARK: - Writes

    func setProp(did: String, prop: String, value: JSONValue) async throws -> WriteResult {
        try await send(
            "/api/devices/\(escape(did))/props/\(escape(prop))",
            method: "PUT",
            body: SetBody(value: value)
        )
    }

    func runAction(
        did: String,
        action: String,
        params: [String: JSONValue]?
    ) async throws -> WriteResult {
        try await send(
            "/api/devices/\(escape(did))/actions/\(escape(action))",
            method: "POST",
            body: ActionBody(params: params)
        )
    }

    func runScene(scene: String) async throws -> SceneResult {
        try await send(
            "/api/scenes/\(escape(scene))/run",
            method: "POST",
            body: EmptyBody()
        )
    }

    // MARK: - Login

    func loginBegin() async throws -> LoginBegin {
        try await send("/api/login/begin", method: "POST", body: EmptyBody())
    }

    /// A successful response means the user scanned and confirmed the QR code.
    /// Failures are expected while waiting, so callers retry a few times.
    func loginPoll(timeout: TimeInterval = 40) async throws {
        let _: JSONValue = try await send(
            "/api/login/poll",
            method: "POST",
            body: PollBody(timeout: 25),
            timeout: timeout
        )
    }

    // MARK: - Transport

    private func get<T: Decodable>(
        _ path: String,
        query: [URLQueryItem] = [],
        timeout: TimeInterval = 30
    ) async throws -> T {
        var request = makeRequest(path, method: "GET", query: query, timeout: timeout)
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        return try await perform(request)
    }

    private func send<T: Decodable, B: Encodable>(
        _ path: String,
        method: String,
        body: B,
        timeout: TimeInterval = 30
    ) async throws -> T {
        var request = makeRequest(path, method: method, timeout: timeout)
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONEncoder().encode(body)
        return try await perform(request)
    }

    private func makeRequest(
        _ path: String,
        method: String,
        query: [URLQueryItem] = [],
        timeout: TimeInterval
    ) -> URLRequest {
        var components = URLComponents()
        components.scheme = "http"
        components.host = "127.0.0.1"
        components.port = port
        components.percentEncodedPath = path
        components.queryItems = query.isEmpty ? nil : query
        guard let url = components.url else {
            preconditionFailure("无效的服务地址")
        }
        var request = URLRequest(url: url)
        request.httpMethod = method
        request.timeoutInterval = timeout
        request.cachePolicy = .reloadIgnoringLocalCacheData
        return request
    }

    private func perform<T: Decodable>(_ request: URLRequest) async throws -> T {
        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await URLSession.shared.data(for: request)
        } catch {
            throw APIError(error.localizedDescription)
        }

        guard let http = response as? HTTPURLResponse else {
            throw APIError("无效的服务响应")
        }
        guard (200..<300).contains(http.statusCode) else {
            let message = (try? decoder.decode(ErrorBody.self, from: data))?.error
                ?? "请求失败（HTTP \(http.statusCode)）"
            throw APIError(message)
        }
        do {
            return try decoder.decode(T.self, from: data)
        } catch {
            throw APIError("无法解析服务响应: \(error.localizedDescription)")
        }
    }

    private func escape(_ segment: String) -> String {
        var allowed = CharacterSet.urlPathAllowed
        allowed.remove(charactersIn: "/?#%")
        return segment.addingPercentEncoding(withAllowedCharacters: allowed) ?? segment
    }
}

private struct ErrorBody: Decodable {
    let error: String
}

private struct EmptyBody: Encodable {}

private struct SetBody: Encodable {
    let value: JSONValue
}

private struct ActionBody: Encodable {
    let params: [String: JSONValue]?
}

private struct PollBody: Encodable {
    let timeout: Int
}
