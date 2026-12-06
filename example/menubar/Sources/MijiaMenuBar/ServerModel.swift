import Combine
import Foundation

/// UI state plus a thin lifecycle wrapper around the Rust core.
///
/// The app no longer starts a local web service: `CoreClient` calls the core's
/// C ABI directly, so the menubar panel has no port, no child process and no
/// HTTP hop. Login, signing, property/action/scene semantics stay in Rust.
@MainActor
final class ServerModel: ObservableObject {
    enum Status: Equatable {
        case idle
        case ready
        case failed(String)

        var label: String {
            switch self {
            case .idle: return "初始化中"
            case .ready: return "就绪"
            case .failed: return "不可用"
            }
        }

        var isReady: Bool {
            if case .ready = self { return true }
            return false
        }
    }

    @Published private(set) var status: Status = .idle
    @Published private(set) var dryRun: Bool
    @Published private(set) var version: String?
    @Published private(set) var available: Bool?
    @Published private(set) var devices: [Device] = []
    @Published private(set) var scenes: [Scene] = []
    @Published private(set) var isLoading = false
    @Published private(set) var isBusy = false
    @Published private(set) var logText = ""
    @Published var notice: String?
    @Published var errorMessage: String?

    private let defaults = UserDefaults.standard
    private let core: CoreClient?
    private let initError: String?
    private var logLines: [String] = []
    private var noticeToken = UUID()
    private var statesLoading = false
    private var probedStates: Set<String> = []
    private var refreshQueued = false
    private var lastLoginError: String?

    /// Device kinds whose quick toggle uses the `on` property.
    private static let switchKinds: Set<String> = [
        "light", "switch", "plug", "air-conditioner", "hood", "air-fryer",
        "tv", "speaker", "doorbell",
    ]

    init() {
        let defaults = UserDefaults.standard

        let dryRunValue: Bool
        if let flag = Self.envFlag("MIJIA_DRY_RUN") {
            dryRunValue = flag
        } else {
            dryRunValue = defaults.bool(forKey: "dryRun")
        }
        dryRun = dryRunValue

        let authPath = Self.findAuth()
        do {
            core = try CoreClient(authPath: authPath, dryRun: dryRunValue)
            initError = nil
        } catch {
            core = nil
            initError = error.localizedDescription
        }
    }

    var canToggleDryRun: Bool {
        !isBusy
    }

    var footerText: String {
        switch status {
        case .failed:
            return "Rust 核心不可用"
        case .idle:
            return "正在初始化…"
        case .ready:
            var parts: [String] = []
            if let version { parts.append("v\(version)") }
            if available == false {
                parts.append("需要登录")
            } else {
                parts.append("\(devices.count) 台设备")
            }
            return parts.joined(separator: " · ")
        }
    }

    // MARK: - Lifecycle

    func bootstrap() async {
        if let initError {
            status = .failed(initError)
            appendLog("初始化失败: \(initError)")
            return
        }
        await refresh()
    }

    func refreshTask() {
        Task { await refresh() }
    }

    func refresh() async {
        guard let core else {
            if let initError {
                status = .failed(initError)
            }
            return
        }
        if isBusy {
            refreshQueued = true
            return
        }

        isBusy = true
        isLoading = devices.isEmpty && scenes.isEmpty
        defer {
            isBusy = false
            isLoading = false
            if refreshQueued {
                refreshQueued = false
                refreshTask()
            }
        }

        let health: Health
        do {
            health = try await core.health()
        } catch {
            let message = error.localizedDescription
            status = .failed(message)
            errorMessage = message
            appendLog("读取核心状态失败: \(message)")
            return
        }

        version = health.version
        available = health.available
        if let value = health.dryRun {
            dryRun = value
        }

        guard health.available != false else {
            devices = []
            scenes = []
            status = .ready
            errorMessage = nil
            appendLog("核心就绪，未找到可用凭证")
            return
        }

        do {
            async let deviceList = core.devices()
            async let sceneList = core.scenes()
            let (loadedDevices, loadedScenes) = try await (deviceList, sceneList)

            // The core returns raw records; keep the last values we already
            // know so the list does not flicker back to "—" on every refresh.
            let previous = devices.reduce(into: [String: [String: JSONValue]]()) {
                $0[$1.did] = $1.state
            }
            devices = loadedDevices.map { device in
                var device = device
                if let state = previous[device.did] {
                    device.state = state
                }
                return device
            }
            scenes = loadedScenes
            status = .ready
            errorMessage = nil
            appendLog("已刷新: \(devices.count) 台设备，\(scenes.count) 个场景")
            prefetchStates()
        } catch {
            let message = error.localizedDescription
            errorMessage = message
            status = .ready
            appendLog("刷新失败: \(message)")
        }
    }

    /// Fill the quick on/off switches with the last cloud value.
    ///
    /// The core does not cache device state, so the list asks for `on` once per
    /// switch-like device in the background. Calls are serialized by the core
    /// and paced by the same `MIJIA_SLEEP` as every other operation.
    private func prefetchStates() {
        guard !statesLoading, let core else { return }
        let targets = devices.filter { device in
            device.isOnline
                && device.state?["on"] == nil
                && !probedStates.contains(device.did)
                && Self.switchKinds.contains(device.kind)
        }
        guard !targets.isEmpty else { return }

        statesLoading = true
        for device in targets {
            probedStates.insert(device.did)
        }

        Task { [weak self] in
            guard let self else { return }
            for device in targets {
                if Task.isCancelled { break }
                guard let batch = try? await core.props(did: device.did, names: ["on"]) else {
                    continue
                }
                if let value = batch.values["on"] {
                    self.updateCachedState(device: device.did, prop: "on", value: value)
                }
            }
            self.statesLoading = false
        }
    }

    func setDryRun(_ value: Bool) {
        guard dryRun != value, let core else { return }
        dryRun = value
        defaults.set(value, forKey: "dryRun")
        isBusy = true
        Task {
            do {
                try await core.recreate(dryRun: value)
                appendLog("试运行已\(value ? "开启" : "关闭")，核心已重建")
                isBusy = false
                await refresh()
            } catch {
                isBusy = false
                let message = error.localizedDescription
                errorMessage = message
                appendLog("切换试运行失败: \(message)")
            }
        }
    }

    // MARK: - Data

    func deviceInfo(_ did: String) async throws -> DeviceInfo {
        guard let core else { throw MijiaError(initError ?? "核心未初始化") }
        return try await core.deviceInfo(did: did)
    }

    func readProps(_ did: String, names: [String]) async throws -> BatchValues {
        guard let core else { throw MijiaError(initError ?? "核心未初始化") }
        return try await core.props(did: did, names: names)
    }

    /// Returns `nil` on success, or a user-facing message on failure.
    @discardableResult
    func setProp(device: String, prop: String, value: JSONValue) async -> String? {
        guard let core else { return initError ?? "核心未初始化" }
        let previous = devices.first(where: { $0.did == device })?.state?[prop]
        updateCachedState(device: device, prop: prop, value: value)
        do {
            let result = try await core.setProp(did: device, prop: prop, value: value)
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
        guard let core else { return initError ?? "核心未初始化" }
        do {
            let result = try await core.runAction(did: device, action: action, params: params)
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
        guard let core else { return initError ?? "核心未初始化" }
        do {
            let result = try await core.runScene(scene: scene.sceneId)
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

    func loginBegin() async throws -> LoginBegin {
        guard let core else { throw MijiaError(initError ?? "核心未初始化") }
        lastLoginError = nil
        return try await core.loginBegin()
    }

    func loginPoll(timeout: TimeInterval = 30) async throws {
        guard let core else { throw MijiaError(initError ?? "核心未初始化") }
        try await core.loginPoll(timeout: timeout)
    }

    /// Called after the core has saved a fresh credential. Flip the UI over
    /// immediately so the sheet can dismiss, then refresh in the background.
    func completeLogin() {
        available = true
        errorMessage = nil
        refreshTask()
    }

    /// Keep the log useful without repeating the same polling timeout forever.
    func noteLogin(_ message: String) {
        guard message != lastLoginError else { return }
        lastLoginError = message
        appendLog("登录轮询: \(message)")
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

    private func appendLog(_ text: String) {
        let stamp = Self.timeFormatter.string(from: Date())
        for line in text.split(whereSeparator: \.isNewline) {
            logLines.append("\(stamp) \(line)")
        }
        if logLines.count > 200 {
            logLines.removeFirst(logLines.count - 200)
        }
        logText = logLines.joined(separator: "\n")
    }

    // MARK: - Discovery

    private static let timeFormatter: DateFormatter = {
        let formatter = DateFormatter()
        formatter.dateFormat = "HH:mm:ss"
        return formatter
    }()

    private static let repoRoot: URL = {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 {
            url.deleteLastPathComponent()
        }
        return url
    }()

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
