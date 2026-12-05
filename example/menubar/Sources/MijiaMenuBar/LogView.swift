import SwiftUI

struct LogView: View {
    @ObservedObject var model: ServerModel

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("运行日志")
                    .font(.headline)
                Spacer()
                Text("直接调用 Rust 核心 · 最近 200 行")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }

            ScrollView {
                Text(model.logText.isEmpty ? "暂无日志" : model.logText)
                    .font(.system(size: 11, design: .monospaced))
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(8)
            }
            .background(Color(nsColor: .textBackgroundColor))
            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
        }
        .padding(16)
        .frame(width: 640, height: 430)
    }
}
