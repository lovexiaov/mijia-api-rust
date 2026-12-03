import AppKit
import SwiftUI

struct RootView: View {
    @ObservedObject var model: ServerModel

    @State private var search = ""
    @State private var tab: Tab = .devices
    @State private var selectedDevice: Device?
    @State private var showLogs = false
    @State private var showLogin = false

    enum Tab: String, CaseIterable {
        case devices = "设备"
        case scenes = "场景"
    }

    private struct DeviceSection: Identifiable {
        let title: String
        let devices: [Device]
        var id: String { title }
    }

    var body: some View {
        VStack(spacing: 0) {
            header
            Divider()
            if let error = model.errorMessage {
                Banner(text: error, tint: .red) { model.errorMessage = nil }
            }
            if let notice = model.notice {
                Banner(text: notice, tint: .orange) { model.notice = nil }
            }
            content
            Divider()
            footer
        }
        .frame(width: 460, height: 760)
        .background(Color(nsColor: .windowBackgroundColor))
        .sheet(item: $selectedDevice) { device in
            DeviceDetailView(device: device, model: model)
        }
        .sheet(isPresented: $showLogs) {
            LogView(model: model)
        }
        .sheet(isPresented: $showLogin) {
            LoginView(model: model) { showLogin = false }
        }
    }

    // MARK: - Header

    private var header: some View {
        HStack(spacing: 11) {
            ZStack {
                RoundedRectangle(cornerRadius: 11, style: .continuous)
                    .fill(
                        LinearGradient(
                            colors: [
                                Color(red: 0.98, green: 0.55, blue: 0.18),
                                Color(red: 0.91, green: 0.32, blue: 0.16),
                            ],
                            startPoint: .topLeading,
                            endPoint: .bottomTrailing
                        )
                    )
                Image(systemName: "house.fill")
                    .font(.system(size: 17, weight: .semibold))
                    .foregroundStyle(.white)
            }
            .frame(width: 36, height: 36)

            VStack(alignment: .leading, spacing: 3) {
                Text("米家")
                    .font(.system(size: 14, weight: .semibold))
                HStack(spacing: 6) {
                    Circle()
                        .fill(statusColor)
                        .frame(width: 7, height: 7)
                    Text(model.status.label)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    if model.dryRun {
                        Text("试运行")
                            .font(.system(size: 10, weight: .semibold))
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .background(Capsule().fill(Color.orange.opacity(0.16)))
                            .foregroundStyle(.orange)
                    }
                }
            }

            Spacer(minLength: 8)

            HStack(spacing: 5) {
                Text("试运行")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Toggle(
                    "",
                    isOn: Binding(
                        get: { model.dryRun },
                        set: { model.setDryRun($0) }
                    )
                )
                .labelsHidden()
                .toggleStyle(.switch)
                .controlSize(.mini)
                .disabled(!model.canToggleDryRun)
                .help("试运行：写入 / 动作 / 场景只模拟，不碰真机")
            }

            Button {
                model.refreshTask()
            } label: {
                Image(systemName: "arrow.clockwise")
                    .font(.system(size: 13, weight: .semibold))
            }
            .buttonStyle(.borderless)
            .help("刷新")
            .disabled(model.isBusy)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 12)
    }

    // MARK: - Body

    @ViewBuilder
    private var content: some View {
        if !model.status.isRunning {
            placeholder
        } else if model.available == false {
            loginPrompt
        } else {
            VStack(spacing: 0) {
                searchBar
                tabBar
                Divider()
                listContent
            }
        }
    }

    private var searchBar: some View {
        HStack(spacing: 7) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
            TextField("搜索设备或房间", text: $search)
                .textFieldStyle(.plain)
                .font(.system(size: 13))
            if !search.isEmpty {
                Button {
                    search = ""
                } label: {
                    Image(systemName: "xmark.circle.fill")
                        .foregroundStyle(.tertiary)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 7)
        .background(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(Color(nsColor: .controlBackgroundColor))
        )
        .padding(.horizontal, 14)
        .padding(.top, 10)
    }

    private var tabBar: some View {
        Picker("", selection: $tab) {
            Text("设备 \(model.devices.count)").tag(Tab.devices)
            Text("场景 \(model.scenes.count)").tag(Tab.scenes)
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .padding(.horizontal, 14)
        .padding(.vertical, 9)
    }

    @ViewBuilder
    private var listContent: some View {
        if model.isLoading && model.devices.isEmpty && model.scenes.isEmpty {
            ProgressView("正在加载…")
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if tab == .devices {
            deviceList
        } else {
            sceneList
        }
    }

    private var deviceList: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0, pinnedViews: [.sectionHeaders]) {
                if sections.isEmpty {
                    emptyState(
                        icon: "house.slash",
                        title: search.isEmpty ? "还没有设备" : "没有匹配的设备",
                        subtitle: search.isEmpty ? "确认账号下有设备，或点击右上角刷新。" : "换个关键词试试。"
                    )
                } else {
                    ForEach(sections) { section in
                        Section {
                            ForEach(section.devices) { device in
                                DeviceRow(device: device, model: model) {
                                    selectedDevice = device
                                }
                                Divider()
                                    .padding(.leading, 56)
                            }
                        } header: {
                            Text(section.title)
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.secondary)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .padding(.horizontal, 14)
                                .padding(.vertical, 5)
                                .background(.bar)
                        }
                    }
                }
            }
        }
    }

    private var sceneList: some View {
        ScrollView {
            LazyVStack(spacing: 0) {
                if filteredScenes.isEmpty {
                    emptyState(
                        icon: "sparkles",
                        title: search.isEmpty ? "还没有场景" : "没有匹配的场景",
                        subtitle: "场景可以在米家 App 里创建。"
                    )
                } else {
                    ForEach(filteredScenes) { scene in
                        SceneRow(scene: scene, model: model)
                        Divider()
                            .padding(.leading, 56)
                    }
                }
            }
        }
    }

    private var placeholder: some View {
        VStack(spacing: 14) {
            Spacer()

            if case .failed(let message) = model.status {
                Image(systemName: "exclamationmark.triangle.fill")
                    .font(.system(size: 34))
                    .foregroundStyle(.orange)
                Text("服务启动失败")
                    .font(.headline)
                Text(message)
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 330)
                    .textSelection(.enabled)
            } else if model.status.isStarting {
                ProgressView()
                    .controlSize(.large)
                Text("正在启动本地服务…")
                    .font(.callout)
                    .foregroundStyle(.secondary)
            } else {
                Image(systemName: "house.slash")
                    .font(.system(size: 34))
                    .foregroundStyle(.secondary)
                Text("服务未运行")
                    .font(.headline)
                Text("启动本地服务后即可在这里控制设备。")
                    .font(.callout)
                    .foregroundStyle(.secondary)
            }

            if !model.status.isRunning && !model.status.isStarting {
                Button("启动服务") {
                    model.startTask()
                }
                .buttonStyle(.borderedProminent)
                .disabled(model.isBusy)
            }

            Spacer()
        }
        .padding(28)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var loginPrompt: some View {
        VStack(spacing: 14) {
            Spacer()
            Image(systemName: "person.crop.circle.badge.questionmark")
                .font(.system(size: 34))
                .foregroundStyle(.orange)
            Text("需要登录")
                .font(.headline)
            Text("本地服务已启动，但还没有可用的米家凭证。")
                .font(.callout)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
            Button("扫码登录") {
                showLogin = true
            }
            .buttonStyle(.borderedProminent)
            Button("刷新") {
                model.refreshTask()
            }
            .buttonStyle(.borderless)
            .font(.caption)
            Spacer()
        }
        .padding(28)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func emptyState(icon: String, title: String, subtitle: String) -> some View {
        VStack(spacing: 10) {
            Image(systemName: icon)
                .font(.system(size: 28))
                .foregroundStyle(.secondary)
            Text(title)
                .font(.headline)
            Text(subtitle)
                .font(.callout)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 300)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 90)
        .padding(.horizontal, 20)
    }

    // MARK: - Footer

    private var footer: some View {
        HStack(spacing: 12) {
            Text(model.footerText)
                .font(.caption)
                .foregroundStyle(.secondary)
                .lineLimit(1)
            Spacer(minLength: 6)

            if model.status.isRunning {
                Button("浏览器") {
                    NSWorkspace.shared.open(model.url)
                }
                if model.ownsProcess {
                    Button("停止") {
                        model.stop()
                    }
                }
            } else if !model.status.isStarting {
                Button("启动") {
                    model.startTask()
                }
                .disabled(model.isBusy)
            }

            Button("日志") {
                showLogs = true
            }
            Button("退出") {
                NSApp.terminate(nil)
            }
        }
        .buttonStyle(.borderless)
        .font(.caption)
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
    }

    private var statusColor: Color {
        switch model.status {
        case .running: return .green
        case .starting: return .orange
        case .failed: return .red
        case .stopped: return .secondary
        }
    }

    // MARK: - Filtering

    private var filteredDevices: [Device] {
        let keyword = search.trimmingCharacters(in: .whitespaces)
        guard !keyword.isEmpty else { return model.devices }
        return model.devices.filter {
            $0.name.localizedCaseInsensitiveContains(keyword)
                || ($0.room ?? "").localizedCaseInsensitiveContains(keyword)
        }
    }

    private var sections: [DeviceSection] {
        let grouped = Dictionary(grouping: filteredDevices) { device -> String in
            let room = (device.room ?? "").trimmingCharacters(in: .whitespaces)
            return room.isEmpty ? "其他" : room
        }
        return grouped
            .map { DeviceSection(title: $0.key, devices: $0.value.sorted { $0.name < $1.name }) }
            .sorted { $0.title < $1.title }
    }

    private var filteredScenes: [Scene] {
        let keyword = search.trimmingCharacters(in: .whitespaces)
        guard !keyword.isEmpty else { return model.scenes }
        return model.scenes.filter { $0.name.localizedCaseInsensitiveContains(keyword) }
    }
}

// MARK: - Rows

private struct DeviceRow: View {
    let device: Device
    @ObservedObject var model: ServerModel
    let onSelect: () -> Void

    var body: some View {
        HStack(spacing: 12) {
            Button(action: onSelect) {
                HStack(spacing: 12) {
                    KindIcon(kind: device.kind, online: device.isOnline)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(device.name)
                            .font(.system(size: 13, weight: .medium))
                            .foregroundStyle(device.isOnline ? .primary : .secondary)
                            .lineLimit(1)
                        HStack(spacing: 6) {
                            Text(device.room ?? "未分组")
                                .font(.caption2)
                                .foregroundStyle(.secondary)
                            if !device.isOnline {
                                Text("离线")
                                    .font(.caption2)
                                    .foregroundStyle(.orange)
                            }
                        }
                    }
                    Spacer(minLength: 8)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)

            if let power = device.state?["on"]?.boolValue, device.isOnline {
                Toggle(
                    "",
                    isOn: Binding(
                        get: { power },
                        set: { model.toggle(device: device, on: $0) }
                    )
                )
                .labelsHidden()
                .toggleStyle(.switch)
                .controlSize(.mini)
            } else {
                Image(systemName: "chevron.right")
                    .font(.system(size: 10, weight: .semibold))
                    .foregroundStyle(.tertiary)
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 9)
    }
}

private struct SceneRow: View {
    let scene: Scene
    @ObservedObject var model: ServerModel

    var body: some View {
        HStack(spacing: 12) {
            ZStack {
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .fill(Color.purple.opacity(0.14))
                Image(systemName: "sparkles")
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(.purple)
            }
            .frame(width: 30, height: 30)

            VStack(alignment: .leading, spacing: 2) {
                Text(scene.name)
                    .font(.system(size: 13, weight: .medium))
                    .lineLimit(1)
                Text("场景")
                    .font(.caption2)
                    .foregroundStyle(.secondary)
            }

            Spacer(minLength: 8)

            Button {
                model.runSceneTask(scene)
            } label: {
                Image(systemName: "play.fill")
                    .font(.system(size: 12, weight: .semibold))
                    .frame(width: 26, height: 22)
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
            .help("执行场景")
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 9)
    }
}

// MARK: - Small views

struct Banner: View {
    let text: String
    let tint: Color
    let onClose: () -> Void

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "exclamationmark.circle.fill")
                .foregroundStyle(tint)
            Text(text)
                .font(.caption)
                .foregroundStyle(.primary)
                .lineLimit(3)
            Spacer(minLength: 4)
            Button(action: onClose) {
                Image(systemName: "xmark")
                    .font(.system(size: 10, weight: .semibold))
                    .foregroundStyle(.secondary)
            }
            .buttonStyle(.plain)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(tint.opacity(0.10))
    }
}

struct KindIcon: View {
    let kind: String?
    let online: Bool

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(color.opacity(online ? 0.16 : 0.08))
            Image(systemName: symbol)
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(online ? color : Color.secondary)
        }
        .frame(width: 30, height: 30)
    }

    private var symbol: String {
        switch kind {
        case "light": return "lightbulb.fill"
        case "switch": return "switch.2"
        case "plug": return "powerplug.fill"
        case "climate-sensor": return "thermometer.medium"
        case "air-conditioner": return "snowflake"
        case "hood": return "wind"
        case "air-fryer": return "flame.fill"
        case "scale": return "scalemass.fill"
        case "speaker": return "hifispeaker.fill"
        case "tv": return "tv.fill"
        case "doorbell": return "bell.fill"
        default: return "square.grid.2x2.fill"
        }
    }

    private var color: Color {
        switch kind {
        case "light": return .orange
        case "switch", "plug": return .blue
        case "climate-sensor": return .teal
        case "air-conditioner": return .cyan
        case "hood": return .green
        case "air-fryer": return .red
        case "scale": return .indigo
        case "speaker": return .pink
        case "tv": return .purple
        case "doorbell": return .yellow
        default: return .gray
        }
    }
}
