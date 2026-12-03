import Combine
import Foundation

/// Lifecycle owner for the local `mijia-web` child process, plus the native
/// SwiftUI state that mirrors its JSON API.
///
/// The menubar app deliberately does not reimplement the Mijia protocol: the
/// Rust service owns login, signing and device calls, while this model starts
/// it, keeps the UI in sync and forwards writes. The panel itself is pure
/// SwiftUI — no web view.
@MainActor
final class ServerModel: ObservableObject {
    enum Status: Equatable {
        case stopped
        case starting
        case running
        case failed(String)

        var isRunning: Bool {
            if case .running = self { return true }
            return false
        }

        var isStarting: Bool {
            if case .starting = self { return true }
            return false
        }

        var label: String {
            switch self {
            case .stopped: return "已停止"
            case .starting: return "启动中"
            case .running: return "运行中"
            case .failed: return "启动失败"
            }
        }
    }

    @Published private(set) var status: Status = .stopped
    @Published private(set) var dryRun: Bool
    @Published private(set) var version: String?
    @Published private(set) var available: Bool?
    @Published private(set) var devices: [Device] = []
    @Published private(set) var scenes: [Scene] = []
    @Published private(set) var isLoading = false
    @Published private(set) var ownsProcess = false
    @Published private(set) var isBusy = false
    @Published private(set) var logText = ""
    @Published var notice: String?
    @Published var errorMessage: String?

    let port: Int

    var api: MijiaAPI { MijiaAPI(port: port) }

    private let defaults = UserDefaults.standard
    private let webBinary: URL?
    private let authPath: String?
    private var process: Process?
    private var outputPipe: Pipe?
    private var errorPipe: Pipe?
    private var healthTask: Task<Void, Never>?
    private var logLines: [String] = []
    private var noticeToken = UUID()

    init() {
        let env = ProcessInfo.processInfo.environment
        let defaults = UserDefaults.standard
        let configuredPort = Int(env["MIJIA_MENUBAR_PORT"] ?? "")
            ?? (defaults.object(forKey: "port") as? Int)
            ?? 8787
        port = (1...65535).contains(configuredPort) ? configuredPort : 8787
        webBinary = Self.findWebBinary()
        authPath = Self.findAuth()
        if let flag = Self.envFlag("MIJIA_DRY_RUN") {
            dryRun = flag
        } else {
            dryRun = defaults.bool(forKey: "dryRun")
        }
    }

    var url: URL {
        URL(string: "http://127.0.0.1:\(port)/")
            ?? URL(string: "http://127.0.0.1:8787/")!
    }

    /// Only a server we spawned can be stopped, restarted or reconfigured safely.
    var canToggleDryRun: Bool {
        if isBusy { return false }
        return !status.isRunning || ownsProcess
    }

    var footerText: String {
        switch status {
        case .running:
            var parts: [String] = []
            if let version { parts.append("v\(version)") }
            if available == false {
                parts.append("需要登录")
            } else {
                parts.append("\(devices.count) 台设备")
            }
            if !ownsProcess { parts.append("外部实例") }
            return parts.joined(separator: " · ")
        case .starting:
            return "正在启动本地服务…"
        case .failed:
            return "服务未运行，查看日志了解原因"
        case .stopped:
            return "本地服务未启动"
        }
    }

    // MARK: - Lifecycle

    /// Attach to an already-running server, or spawn one on first launch.
    func bootstrap() async {
        if await isAlive() {
            status = .running
            startHealthLoop()
            await refresh()
            return
        }
        await start()
    }

    func startTask() {
        Task { await start() }
    }

    func refreshTask() {
        Task { await refresh() }
    }

    func start() async {
        guard !isBusy, !status.isRunning else { return }

        if await isAlive() {
            status = .running
            ownsProcess = false
            startHealthLoop()
            await refresh()
            return
        }

        guard let webBinary else {
            status = .failed("找不到 mijia-web。请先运行 ./start.sh --build 或 ./make-app.sh")
            return
        }

        isBusy = true
        status = .starting
        devices = []
        scenes = []
        logLines.removeAll()
        logText = ""

        let process = Process()
        process.executableURL = webBinary
        if let authPath {
            process.arguments = [authPath]
        }

        var env = ProcessInfo.processInfo.environment
        env["MIJIA_WEB_ADDR"] = "127.0.0.1:\(port)"
        env["MIJIA_DRY_RUN"] = dryRun ? "1" : "0"
        if let authPath {
            env["MIJIA_AUTH"] = authPath
        }
        if env["RUST_LOG"] == nil {
            env["RUST_LOG"] = "mijia_web=info,tower_http=warn"
        }
        process.environment = env

        let output = Pipe()
        let error = Pipe()
        process.standardOutput = output
        process.standardError = error
        capture(output)
        capture(error)
        process.terminationHandler = { [weak self] proc in
            Task { @MainActor [weak self] in
                self?.handleTermination(proc)
            }
        }

        do {
            try process.run()
        } catch {
            isBusy = false
            status = .failed("启动失败: \(error.localizedDescription)")
            appendLog("启动失败: \(error.localizedDescription)")
            return
        }

        self.process = process
        outputPipe = output
        errorPipe = error
        ownsProcess = true
        appendLog("已启动 \(webBinary.path)")
        appendLog("监听 127.0.0.1:\(port)" + (dryRun ? " · 试运行" : ""))

        if await waitForServer(timeout: 12) {
            status = .running
            await refresh()
            startHealthLoop()
            appendLog("服务已就绪")
        } else {
            let reason = process.isRunning ? "启动超时" : "进程已退出"
            status = .failed("\(reason)，端口 \(port) 可能被占用")
            appendLog("启动失败: \(reason)")
            if process.isRunning {
                process.terminate()
            }
        }
        isBusy = false
    }

    func stop() {
        healthTask?.cancel()
        healthTask = nil
        outputPipe?.fileHandleForReading.readabilityHandler = nil
        errorPipe?.fileHandleForReading.readabilityHandler = nil
        outputPipe = nil
        errorPipe = nil

        if let process {
            process.terminationHandler = nil
            process.terminate()
            self.process = nil
        }

        status = .stopped
        ownsProcess = false
        isBusy = false
        available = nil
        devices = []
        scenes = []
        isLoading = false
    }

    func restart() async {
        stop()
        for _ in 0..<20 {
            if !(await isAlive()) { break }
            try? await Task.sleep(nanoseconds: 150_000_000)
        }
        await start()
    }

    func setDryRun(_ value: Bool) {
        guard dryRun != value else { return }
        dryRun = value
        defaults.set(value, forKey: "dryRun")
        if ownsProcess && status.isRunning {
            Task { await restart() }
        }
    }

    func shutdown() {
        healthTask?.cancel()
        healthTask = nil
        outputPipe?.fileHandleForReading.readabilityHandler = nil
        errorPipe?.fileHandleForReading.readabilityHandler = nil
        if ownsProcess, let process {
            process.terminationHandler = nil
            process.terminate()
        }
        process = nil
        ownsProcess = false
    }

    // MARK: - Data

    func refresh() async {
        guard status.isRunning || ownsProcess else { return }
        guard await isAlive() else {
            if !isBusy && !status.isStarting {
                status = .stopped
                ownsProcess = false
                available = nil
                devices = []
                scenes = []
            }
            return
        }

        do {
            let health = try await api.health()
            version = health.version
            available = health.available
            if !ownsProcess, let value = health.dryRun {
                dryRun = value
            }
        } catch {
            // A transient health failure should not wipe the device list.
        }

        guard available != false else {
            devices = []
            scenes = []
            return
        }

        isLoading = true
        defer { isLoading = false }
        do {
            async let deviceList = api.devices()
            async let sceneList = api.scenes()
            let (loadedDevices, loadedScenes) = try await (deviceList, sceneList)
            devices = loadedDevices
            scenes = loadedScenes
            errorMessage = nil
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    func deviceInfo(_ did: String) async throws -> DeviceInfo {
        try await api.deviceInfo(did: did)
    }

    func readProps(_ did: String, names: [String]) async throws -> BatchValues {
        try await api.props(did: did, names: names)
    }

    /// Quick on/off toggle used by the device list.
    func toggle(device: Device, on: Bool) {
        Task {
            await setProp(device: device.did, prop: "on", value: .bool(on))
        }
    }

    func runSceneTask(_ scene: Scene) {
        Task {
            await runScene(scene)
        }
    }

    /// Returns `nil` on success, or a user-facing message on failure.
    @discardableResult
    func setProp(device: String, prop: String, value: JSONValue) async -> String? {
        let previous = devices.first(where: { $0.did == device })?.state?[prop]
        updateCachedState(device: device, prop: prop, value: value)
        do {
            let result = try await api.setProp(did: device, prop: prop, value: value)
            if result.dryRun == true {
                flash("试运行：\(prop) 未下发到设备")
            }
            return nil
        } catch {
            if let previous {
                updateCachedState(device: device, prop: prop, value: previous)
            } else {
                removeCachedState(device: device, prop: prop)
            }
            let message = error.localizedDescription
            errorMessage = message
            return message
        }
    }

    /// Returns `nil` on success, or a user-facing message on failure.
    @discardableResult
    func runAction(
        device: String,
        action: String,
        params: [String: JSONValue]?
    ) async -> String? {
        do {
            let result = try await api.runAction(did: device, action: action, params: params)
            if result.dryRun == true {
                flash("试运行：动作 \(action) 未下发")
            } else {
                flash("已执行 \(action)")
            }
            return nil
        } catch {
            let message = error.localizedDescription
            errorMessage = message
            return message
        }
    }

    /// Returns `nil` on success, or a user-facing message on failure.
    @discardableResult
    func runScene(_ scene: Scene) async -> String? {
        do {
            let result = try await api.runScene(scene: scene.sceneId)
            if result.dryRun == true {
                flash("试运行：场景「\(scene.name)」未执行")
            } else {
                flash("已执行「\(scene.name)」")
            }
            return nil
        } catch {
            let message = error.localizedDescription
            errorMessage = message
            return message
        }
    }

    func loginBegin() async throws -> LoginBegin {
        try await api.loginBegin()
    }

    func loginPoll() async throws {
        try await api.loginPoll()
    }

    func flash(_ text: String) {
        notice = text
        let token = UUID()
        noticeToken = token
        Task { [weak self] in
            try? await Task.sleep(nanoseconds: 4_000_000_000)
            guard let self, self.noticeToken == token else { return }
            self.notice = nil
        }
    }

    private func updateCachedState(device: String, prop: String, value: JSONValue) {
        guard let index = devices.firstIndex(where: { $0.did == device }) else { return }
        if devices[index].state == nil {
            devices[index].state = [:]
        }
        devices[index].state?[prop] = value
    }

    private func removeCachedState(device: String, prop: String) {
        guard let index = devices.firstIndex(where: { $0.did == device }) else { return }
        devices[index].state?.removeValue(forKey: prop)
    }

    // MARK: - Health

    private func isAlive() async -> Bool {
        do {
            _ = try await api.health(timeout: 1.5)
            return true
        } catch {
            return false
        }
    }

    private func waitForServer(timeout: TimeInterval) async -> Bool {
        let deadline = Date().addingTimeInterval(timeout)
        while Date() < deadline {
            if await isAlive() { return true }
            if let process, !process.isRunning { return false }
            try? await Task.sleep(nanoseconds: 250_000_000)
        }
        return false
    }

    private func startHealthLoop() {
        healthTask?.cancel()
        healthTask = Task { [weak self] in
            while !Task.isCancelled {
                do {
                    try await Task.sleep(nanoseconds: 5_000_000_000)
                } catch {
                    break
                }
                guard !Task.isCancelled else { break }
                await self?.poll()
            }
        }
    }

    private func poll() async {
        guard status.isRunning || ownsProcess else { return }
        if await isAlive() { return }
        if ownsProcess, process?.isRunning == true { return }
        status = .stopped
        ownsProcess = false
        available = nil
        devices = []
        scenes = []
    }

    // MARK: - Process plumbing

    private func capture(_ pipe: Pipe) {
        pipe.fileHandleForReading.readabilityHandler = { [weak self] handle in
            let data = handle.availableData
            guard !data.isEmpty else { return }
            let text = String(decoding: data, as: UTF8.self)
            Task { @MainActor [weak self] in
                self?.appendLog(text)
            }
        }
    }

    private func appendLog(_ text: String) {
        let lines = text.split(whereSeparator: \.isNewline).map(String.init)
        guard !lines.isEmpty else { return }
        logLines.append(contentsOf: lines)
        if logLines.count > 200 {
            logLines.removeFirst(logLines.count - 200)
        }
        logText = logLines.joined(separator: "\n")
    }

    private func handleTermination(_ proc: Process) {
        guard process === proc else { return }
        process = nil
        ownsProcess = false
        available = nil
        devices = []
        scenes = []
        if status.isRunning || status.isStarting {
            status = .stopped
        }
    }

    // MARK: - Discovery

    private static let repoRoot: URL = {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 {
            url.deleteLastPathComponent()
        }
        return url
    }()

    private static func findWebBinary() -> URL? {
        let fileManager = FileManager.default
        let env = ProcessInfo.processInfo.environment

        if let path = env["MIJIA_WEB_BIN"], fileManager.isExecutableFile(atPath: path) {
            return URL(fileURLWithPath: path)
        }
        if
            let bundled = Bundle.main.url(forResource: "mijia-web", withExtension: nil),
            fileManager.isExecutableFile(atPath: bundled.path)
        {
            return bundled
        }
        for candidate in ["target/release/mijia-web", "target/debug/mijia-web"] {
            let url = repoRoot.appendingPathComponent(candidate)
            if fileManager.isExecutableFile(atPath: url.path) {
                return url
            }
            let cwd = URL(fileURLWithPath: fileManager.currentDirectoryPath)
                .appendingPathComponent(candidate)
            if fileManager.isExecutableFile(atPath: cwd.path) {
                return cwd
            }
        }
        return nil
    }

    private static func findAuth() -> String? {
        let fileManager = FileManager.default
        let env = ProcessInfo.processInfo.environment
        if let path = env["MIJIA_AUTH"], !path.trimmingCharacters(in: .whitespaces).isEmpty {
            return path
        }
        if let path = UserDefaults.standard.string(forKey: "authPath"),
           !path.trimmingCharacters(in: .whitespaces).isEmpty {
            return path
        }

        let home = fileManager.homeDirectoryForCurrentUser
        let candidates = [
            repoRoot.appendingPathComponent("auth.json").path,
            repoRoot.deletingLastPathComponent().appendingPathComponent("mijia/poc/auth.json").path,
            home.appendingPathComponent(".config/mijia-api/auth.json").path,
            home.appendingPathComponent("Library/Application Support/Mijia/auth.json").path,
        ]
        return candidates.first { fileManager.fileExists(atPath: $0) }
    }

    private static func envFlag(_ name: String) -> Bool? {
        guard let raw = ProcessInfo.processInfo.environment[name] else { return nil }
        switch raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
        case "1", "true", "yes", "on": return true
        case "0", "false", "no", "off": return false
        default: return nil
        }
    }
}
