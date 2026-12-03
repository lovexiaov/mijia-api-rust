import AppKit
import SwiftUI

struct DeviceDetailView: View {
    let device: Device
    @ObservedObject var model: ServerModel

    @Environment(\.dismiss) private var dismiss

    @State private var info: DeviceInfo?
    @State private var values: [String: JSONValue] = [:]
    @State private var drafts: [String: String] = [:]
    @State private var loading = true
    @State private var loadError: String?
    @State private var writeError: String?
    @State private var actionForm: ActionForm?

    var body: some View {
        VStack(spacing: 0) {
            header
            Divider()
            if let writeError {
                Banner(text: writeError, tint: .red) { self.writeError = nil }
            }
            bodyContent
        }
        .frame(width: 520, height: 680)
        .background(Color(nsColor: .windowBackgroundColor))
        .task { await load() }
        .sheet(item: $actionForm) { form in
            ActionFormView(form: form, device: device, model: model) {
                actionForm = nil
            }
        }
    }

    // MARK: - Header

    private var header: some View {
        HStack(spacing: 12) {
            KindIcon(kind: device.kind, online: device.isOnline)

            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    Text(device.name)
                        .font(.headline)
                    if model.dryRun {
                        Text("试运行")
                            .font(.system(size: 9, weight: .semibold))
                            .padding(.horizontal, 5)
                            .padding(.vertical, 1)
                            .background(Capsule().fill(Color.orange.opacity(0.16)))
                            .foregroundStyle(.orange)
                    }
                }
                Text(subtitle)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            Spacer(minLength: 8)

            if !device.isOnline {
                Text("离线")
                    .font(.caption)
                    .foregroundStyle(.orange)
            }

            Button {
                dismiss()
            } label: {
                Image(systemName: "xmark.circle.fill")
                    .font(.system(size: 16))
                    .foregroundStyle(.tertiary)
            }
            .buttonStyle(.plain)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
    }

    private var subtitle: String {
        var parts: [String] = []
        if let room = device.room, !room.isEmpty { parts.append(room) }
        if let model = device.model, !model.isEmpty { parts.append(model) }
        return parts.isEmpty ? device.did : parts.joined(separator: " · ")
    }

    // MARK: - Content

    @ViewBuilder
    private var bodyContent: some View {
        if loading {
            ProgressView("正在读取设备…")
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if let loadError {
            VStack(spacing: 12) {
                Spacer()
                Image(systemName: "exclamationmark.triangle.fill")
                    .font(.system(size: 28))
                    .foregroundStyle(.orange)
                Text("读取失败")
                    .font(.headline)
                Text(loadError)
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 340)
                    .textSelection(.enabled)
                Button("重试") {
                    Task { await load() }
                }
                .buttonStyle(.borderedProminent)
                Spacer()
            }
            .padding(28)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if let info {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    ForEach(groups(from: info)) { group in
                        propertySection(group)
                    }
                    if !info.actions.isEmpty {
                        actionSection(info.actions)
                    }
                }
                .padding(14)
            }
        }
    }

    private func propertySection(_ group: PropertyGroup) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(group.service)
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)
                .padding(.horizontal, 4)

            VStack(spacing: 0) {
                ForEach(group.properties) { prop in
                    propertyRow(prop)
                    if prop.id != group.properties.last?.id {
                        Divider().padding(.leading, 16)
                    }
                }
            }
            .background(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill(Color(nsColor: .controlBackgroundColor))
            )
        }
    }

    private func actionSection(_ actions: [MiotAction]) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text("动作")
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)
                .padding(.horizontal, 4)

            VStack(spacing: 0) {
                ForEach(actions) { action in
                    Button {
                        select(action)
                    } label: {
                        HStack(spacing: 10) {
                            Image(systemName: "bolt.fill")
                                .font(.system(size: 12))
                                .foregroundStyle(.orange)
                            Text(action.title)
                                .font(.system(size: 13))
                                .foregroundStyle(.primary)
                            Spacer()
                            Image(systemName: "chevron.right")
                                .font(.system(size: 9, weight: .semibold))
                                .foregroundStyle(.tertiary)
                        }
                        .padding(.horizontal, 16)
                        .padding(.vertical, 10)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    if action.id != actions.last?.id {
                        Divider().padding(.leading, 38)
                    }
                }
            }
            .background(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill(Color(nsColor: .controlBackgroundColor))
            )
        }
    }

    private func propertyRow(_ prop: MiotProperty) -> some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text(prop.title)
                    .font(.system(size: 13))
                    .lineLimit(1)
                Text(prop.name)
                    .font(.system(size: 10, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            Spacer(minLength: 8)

            control(for: prop)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
    }

    @ViewBuilder
    private func control(for prop: MiotProperty) -> some View {
        if !prop.isReadable {
            Text("只写")
                .font(.caption2)
                .foregroundStyle(.secondary)
        } else if !prop.isWritable || !device.isOnline {
            Text(values[prop.name]?.displayText ?? "—")
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .frame(maxWidth: 170, alignment: .trailing)
        } else {
            switch prop.type {
            case "bool":
                Toggle("", isOn: boolBinding(prop))
                    .labelsHidden()
                    .toggleStyle(.switch)
                    .controlSize(.small)
            case "int", "uint":
                intControl(prop)
            case "float":
                floatControl(prop)
            case "string":
                stringControl(prop)
            default:
                Text(values[prop.name]?.displayText ?? "—")
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
            }
        }
    }

    @ViewBuilder
    private func intControl(_ prop: MiotProperty) -> some View {
        if let entries = prop.valueList, !entries.isEmpty {
            Picker("", selection: valueBinding(prop)) {
                ForEach(entries) { entry in
                    Text(entry.label).tag(entry.value)
                }
            }
            .labelsHidden()
            .frame(width: 150)
        } else if let range = validRange(prop), range[1] - range[0] <= 12 {
            Stepper(
                value: intBinding(prop, range: range),
                in: Int(range[0])...Int(range[1]),
                step: max(1, Int(step(of: range)))
            ) {
                Text(values[prop.name]?.displayText ?? "—")
                    .font(.system(size: 12))
                    .monospacedDigit()
                    .frame(width: 38, alignment: .trailing)
            }
            .fixedSize()
        } else if let range = validRange(prop) {
            numberSlider(prop, range: range)
        } else {
            numberField(prop)
        }
    }

    @ViewBuilder
    private func floatControl(_ prop: MiotProperty) -> some View {
        if let range = validRange(prop) {
            numberSlider(prop, range: range)
        } else {
            numberField(prop)
        }
    }

    private func numberSlider(_ prop: MiotProperty, range: [Double]) -> some View {
        HStack(spacing: 8) {
            Slider(
                value: doubleBinding(prop, range: range),
                in: range[0]...range[1],
                step: step(of: range)
            ) { editing in
                if !editing {
                    writeNumber(prop, values[prop.name]?.doubleValue ?? range[0])
                }
            }
            .frame(width: 120)

            Text(values[prop.name]?.displayText ?? "—")
                .font(.system(size: 11))
                .monospacedDigit()
                .foregroundStyle(.secondary)
                .frame(width: 38, alignment: .trailing)
        }
    }

    private func numberField(_ prop: MiotProperty) -> some View {
        HStack(spacing: 6) {
            TextField("", text: draftBinding(prop))
                .textFieldStyle(.roundedBorder)
                .font(.system(size: 12))
                .frame(width: 80)
                .onSubmit { submitDraft(prop) }
            Button {
                submitDraft(prop)
            } label: {
                Image(systemName: "arrow.up.circle.fill")
                    .font(.system(size: 14))
            }
            .buttonStyle(.plain)
            .foregroundStyle(Color.accentColor)
        }
    }

    private func stringControl(_ prop: MiotProperty) -> some View {
        HStack(spacing: 6) {
            TextField("", text: draftBinding(prop))
                .textFieldStyle(.roundedBorder)
                .font(.system(size: 12))
                .frame(width: 140)
                .onSubmit { submitDraft(prop) }
            Button {
                submitDraft(prop)
            } label: {
                Image(systemName: "arrow.up.circle.fill")
                    .font(.system(size: 14))
            }
            .buttonStyle(.plain)
            .foregroundStyle(Color.accentColor)
        }
    }

    private func select(_ action: MiotAction) {
        if let inputs = action.input, !inputs.isEmpty {
            actionForm = ActionForm(action: action, inputs: properties(for: action))
        } else {
            Task {
                if let message = await model.runAction(
                    device: device.did,
                    action: action.name,
                    params: nil
                ) {
                    writeError = message
                }
            }
        }
    }

    private func properties(for action: MiotAction) -> [MiotProperty] {
        let all = info?.properties ?? []
        return (action.input ?? []).map { name in
            all.first { $0.name == name }
                ?? MiotProperty(
                    name: name,
                    service: action.service,
                    description: name,
                    type: "string",
                    rw: nil,
                    range: nil,
                    valueList: nil
                )
        }
    }

    // MARK: - Bindings

    private func boolBinding(_ prop: MiotProperty) -> Binding<Bool> {
        Binding(
            get: { values[prop.name]?.boolValue ?? false },
            set: { write(prop, .bool($0)) }
        )
    }

    private func valueBinding(_ prop: MiotProperty) -> Binding<JSONValue> {
        Binding(
            get: {
                values[prop.name] ?? prop.valueList?.first?.value ?? .int(0)
            },
            set: { write(prop, $0) }
        )
    }

    private func intBinding(_ prop: MiotProperty, range: [Double]) -> Binding<Int> {
        Binding(
            get: { values[prop.name]?.intValue ?? Int(range[0]) },
            set: { write(prop, .int($0)) }
        )
    }

    private func doubleBinding(_ prop: MiotProperty, range: [Double]) -> Binding<Double> {
        Binding(
            get: { values[prop.name]?.doubleValue ?? range[0] },
            set: { values[prop.name] = .double($0) }
        )
    }

    private func draftBinding(_ prop: MiotProperty) -> Binding<String> {
        Binding(
            get: { drafts[prop.name] ?? "" },
            set: { drafts[prop.name] = $0 }
        )
    }

    // MARK: - Writes

    private func submitDraft(_ prop: MiotProperty) {
        let text = (drafts[prop.name] ?? "").trimmingCharacters(in: .whitespaces)
        switch prop.type {
        case "int", "uint":
            guard let value = Int(text) else {
                writeError = "\(prop.title) 需要整数"
                return
            }
            write(prop, .int(value))
        case "float":
            guard let value = Double(text) else {
                writeError = "\(prop.title) 需要数字"
                return
            }
            write(prop, .double(value))
        default:
            write(prop, .string(text))
        }
    }

    private func writeNumber(_ prop: MiotProperty, _ value: Double) {
        if prop.type == "int" || prop.type == "uint" {
            write(prop, .int(Int(value.rounded())))
        } else {
            write(prop, .double(value))
        }
    }

    private func write(_ prop: MiotProperty, _ value: JSONValue) {
        values[prop.name] = value
        drafts[prop.name] = value.displayText
        Task {
            let message = await model.setProp(
                device: device.did,
                prop: prop.name,
                value: value
            )
            if let message {
                writeError = message
            }
        }
    }

    // MARK: - Load

    @MainActor
    private func load() async {
        loading = true
        defer { loading = false }
        do {
            let loaded = try await model.deviceInfo(device.did)
            info = loaded

            if let snapshot = loaded.values, !snapshot.isEmpty {
                values = snapshot
            }

            let readable = loaded.properties
                .filter { $0.isReadable && $0.isSimple }
                .map(\.name)
            if !readable.isEmpty {
                if let batch = try? await model.readProps(device.did, names: readable) {
                    for (name, value) in batch.values {
                        values[name] = value
                    }
                }
            }

            var nextDrafts: [String: String] = [:]
            for prop in loaded.properties {
                nextDrafts[prop.name] = values[prop.name]?.displayText ?? ""
            }
            drafts = nextDrafts
            loadError = nil
        } catch {
            loadError = error.localizedDescription
        }
    }

    // MARK: - Groups

    private struct PropertyGroup: Identifiable {
        let service: String
        let properties: [MiotProperty]
        var id: String { service }
    }

    private func groups(from info: DeviceInfo) -> [PropertyGroup] {
        let visible = info.properties.filter { $0.isSimple && !$0.name.isEmpty }
        return Dictionary(grouping: visible, by: { $0.service ?? "其他" })
            .map { PropertyGroup(service: $0.key, properties: $0.value) }
            .sorted { $0.service < $1.service }
    }

    private func validRange(_ prop: MiotProperty) -> [Double]? {
        guard let range = prop.range, range.count >= 2, range[1] > range[0] else {
            return nil
        }
        return range
    }

    private func step(of range: [Double]) -> Double {
        guard range.count >= 3, range[2] > 0 else { return 1 }
        return range[2]
    }
}

// MARK: - Action form

struct ActionForm: Identifiable {
    let id = UUID()
    let action: MiotAction
    let inputs: [MiotProperty]
}

private struct ActionFormView: View {
    let form: ActionForm
    let device: Device
    @ObservedObject var model: ServerModel
    let onDone: () -> Void

    @Environment(\.dismiss) private var dismiss

    @State private var drafts: [String: String] = [:]
    @State private var bools: [String: Bool] = [:]
    @State private var selections: [String: JSONValue] = [:]
    @State private var submitError: String?
    @State private var submitting = false

    init(
        form: ActionForm,
        device: Device,
        model: ServerModel,
        onDone: @escaping () -> Void
    ) {
        self.form = form
        self.device = device
        self.model = model
        self.onDone = onDone

        var drafts: [String: String] = [:]
        var bools: [String: Bool] = [:]
        var selections: [String: JSONValue] = [:]
        for prop in form.inputs {
            drafts[prop.name] = ""
            if let first = prop.valueList?.first {
                selections[prop.name] = first.value
            }
            if prop.type == "bool" {
                bools[prop.name] = false
            }
        }
        _drafts = State(initialValue: drafts)
        _bools = State(initialValue: bools)
        _selections = State(initialValue: selections)
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text(form.action.title)
                    .font(.headline)
                Spacer()
                Button("取消") {
                    dismiss()
                }
                .buttonStyle(.borderless)
            }
            .padding(14)

            Divider()

            ScrollView {
                VStack(spacing: 12) {
                    ForEach(form.inputs) { prop in
                        inputRow(prop)
                    }
                }
                .padding(16)
            }

            if let submitError {
                Banner(text: submitError, tint: .red) { self.submitError = nil }
            }

            Divider()

            HStack {
                Spacer()
                Button("执行") {
                    submit()
                }
                .buttonStyle(.borderedProminent)
                .disabled(submitting)
            }
            .padding(12)
        }
        .frame(width: 420, height: 360)
    }

    private func inputRow(_ prop: MiotProperty) -> some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text(prop.title)
                    .font(.system(size: 13))
                Text(prop.name)
                    .font(.system(size: 10, design: .monospaced))
                    .foregroundStyle(.secondary)
            }
            Spacer(minLength: 8)

            if let entries = prop.valueList, !entries.isEmpty {
                Picker(
                    "",
                    selection: Binding(
                        get: { selections[prop.name] ?? entries[0].value },
                        set: { selections[prop.name] = $0 }
                    )
                ) {
                    ForEach(entries) { entry in
                        Text(entry.label).tag(entry.value)
                    }
                }
                .labelsHidden()
                .frame(width: 150)
            } else if prop.type == "bool" {
                Toggle(
                    "",
                    isOn: Binding(
                        get: { bools[prop.name] ?? false },
                        set: { bools[prop.name] = $0 }
                    )
                )
                .labelsHidden()
                .toggleStyle(.switch)
                .controlSize(.small)
            } else {
                TextField(
                    "",
                    text: Binding(
                        get: { drafts[prop.name] ?? "" },
                        set: { drafts[prop.name] = $0 }
                    )
                )
                .textFieldStyle(.roundedBorder)
                .font(.system(size: 12))
                .frame(width: 150)
            }
        }
        .padding(.horizontal, 4)
    }

    private func submit() {
        guard let params = buildParams() else { return }
        submitting = true
        Task {
            let message = await model.runAction(
                device: device.did,
                action: form.action.name,
                params: params
            )
            submitting = false
            if let message {
                submitError = message
            } else {
                onDone()
            }
        }
    }

    private func buildParams() -> [String: JSONValue]? {
        var params: [String: JSONValue] = [:]
        for prop in form.inputs {
            if let entries = prop.valueList, !entries.isEmpty {
                params[prop.name] = selections[prop.name] ?? entries[0].value
                continue
            }
            if prop.type == "bool" {
                params[prop.name] = .bool(bools[prop.name] ?? false)
                continue
            }

            let text = (drafts[prop.name] ?? "").trimmingCharacters(in: .whitespaces)
            guard !text.isEmpty else {
                submitError = "请填写 \(prop.title)"
                return nil
            }
            switch prop.type {
            case "int", "uint":
                guard let value = Int(text) else {
                    submitError = "\(prop.title) 需要整数"
                    return nil
                }
                params[prop.name] = .int(value)
            case "float":
                guard let value = Double(text) else {
                    submitError = "\(prop.title) 需要数字"
                    return nil
                }
                params[prop.name] = .double(value)
            default:
                params[prop.name] = .string(text)
            }
        }
        return params
    }
}
