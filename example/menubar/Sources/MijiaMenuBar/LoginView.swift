import SwiftUI

struct LoginView: View {
    @ObservedObject var model: ServerModel
    let onDone: () -> Void

    @State private var qrURL: URL?
    @State private var status = "正在获取二维码…"
    @State private var failed = false
    @State private var expired = false
    @State private var busy = true
    @State private var pollTask: Task<Void, Never>?
    @State private var generation = 0

    /// The CLI prints the same two-minute window; the login URL's `lp` token is
    /// only good for roughly this long.
    private let qrLifetime: TimeInterval = 120

    var body: some View {
        VStack(spacing: 16) {
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 3) {
                    Text("扫码登录")
                        .font(.headline)
                    Text("凭证只保存在本机 auth.json")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                Button("关闭") {
                    stop()
                    onDone()
                }
                .buttonStyle(.borderless)
            }

            ZStack {
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(Color(nsColor: .controlBackgroundColor))
                if expired {
                    VStack(spacing: 8) {
                        Image(systemName: "qrcode.viewfinder")
                            .font(.system(size: 40))
                            .foregroundStyle(.secondary)
                        Text("二维码已过期")
                            .font(.callout)
                            .foregroundStyle(.secondary)
                    }
                } else if let qrURL {
                    AsyncImage(url: qrURL) { phase in
                        switch phase {
                        case .success(let image):
                            image
                                .resizable()
                                .interpolation(.none)
                                .scaledToFit()
                                .padding(12)
                        case .failure:
                            VStack(spacing: 6) {
                                Image(systemName: "qrcode")
                                    .font(.system(size: 32))
                                Text("二维码加载失败")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                        default:
                            ProgressView()
                        }
                    }
                } else if failed {
                    Image(systemName: "qrcode")
                        .font(.system(size: 40))
                        .foregroundStyle(.secondary)
                } else {
                    ProgressView()
                }
            }
            .frame(width: 240, height: 240)

            Text(status)
                .font(.callout)
                .foregroundStyle(failed ? .orange : .secondary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 300)

            HStack(spacing: 12) {
                Button("刷新二维码") {
                    Task { await start() }
                }
                .buttonStyle(.bordered)
                if busy {
                    ProgressView()
                        .controlSize(.small)
                }
            }

            Text("米家 App → 我的 → 扫一扫")
                .font(.caption2)
                .foregroundStyle(.tertiary)
        }
        .padding(20)
        .frame(width: 350)
        .task { await start() }
        .onDisappear { stop() }
    }

    @MainActor
    private func start() async {
        stop()
        expired = false
        qrURL = nil
        failed = false
        busy = true
        status = "正在获取二维码…"

        do {
            let info = try await model.loginBegin()
            guard !Task.isCancelled else { return }
            if info.refreshed == true {
                status = info.message ?? "凭证仍然有效"
                busy = false
                model.completeLogin()
                onDone()
                return
            }
            guard let raw = info.qrUrl, let url = URL(string: raw) else {
                status = "服务端没有返回二维码"
                failed = true
                busy = false
                return
            }
            qrURL = url
            status = "请用米家 App 扫码，并在手机上确认"
            busy = false

            let deadline = Date().addingTimeInterval(qrLifetime)
            let gen = generation
            pollTask = Task { await poll(until: deadline, generation: gen) }
        } catch {
            guard !Task.isCancelled else { return }
            status = error.localizedDescription
            failed = true
            busy = false
        }
    }

    /// Keep polling for the whole QR lifetime.
    ///
    /// A poll returning early is usually just the long-poll timeout before the
    /// user confirms; treating three of those as "expired" left a still-valid
    /// QR on screen after the phone had already finished logging in.
    @MainActor
    private func poll(until deadline: Date, generation: Int) async {
        while !Task.isCancelled && generation == self.generation {
            let remaining = deadline.timeIntervalSinceNow
            if remaining <= 1 {
                expire()
                return
            }

            let timeout = max(5, min(30, remaining))
            do {
                try await model.loginPoll(timeout: timeout)
                guard !Task.isCancelled, generation == self.generation else { return }
                status = "登录成功"
                model.completeLogin()
                onDone()
                return
            } catch {
                guard !Task.isCancelled, generation == self.generation else { return }
                model.noteLogin(error.localizedDescription)
                if deadline.timeIntervalSinceNow <= 1 {
                    expire()
                    return
                }
                status = "等待扫码确认…"
                try? await Task.sleep(nanoseconds: 1_000_000_000)
            }
        }
    }

    @MainActor
    private func expire() {
        guard !Task.isCancelled else { return }
        expired = true
        failed = true
        busy = false
        qrURL = nil
        status = "二维码已过期，请刷新后重试"
    }

    private func stop() {
        generation += 1
        pollTask?.cancel()
        pollTask = nil
    }
}
