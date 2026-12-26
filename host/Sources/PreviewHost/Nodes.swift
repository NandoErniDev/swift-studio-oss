import SwiftUI

// MARK: - Node rendering

@MainActor
enum Renderer {

    static func view(_ node: Node, model: PreviewModel, env: Env, depth: Int = 0) -> AnyView {
        if depth > 40 { return AnyView(EmptyView()) }
        let style = env.style.merging(node.mods)
        var inner = env
        inner.style = style
        let base = baseView(node, model: model, env: inner, depth: depth)
        return applyMods(base, node.mods, model: model, env: inner, depth: depth)
    }

    // MARK: base views

    @MainActor
    private static func children(_ node: Node, model: PreviewModel, env: Env, depth: Int) -> AnyView {
        let list = node.children ?? []
        return AnyView(
            ForEach(Array(list.enumerated()), id: \.offset) { _, child in
                view(child, model: model, env: env, depth: depth + 1)
            }
        )
    }

    @MainActor
    private static func baseView(_ node: Node, model: PreviewModel, env: Env, depth: Int) -> AnyView {
        switch node.k {
        case "vstack":
            let stack = VStack(alignment: Theme.horizontalAlignment(node.align), spacing: node.spacing) {
                children(node, model: model, env: env, depth: depth)
            }
            return AnyView(stack)

        case "hstack":
            let stack = HStack(alignment: Theme.verticalAlignment(node.align), spacing: node.spacing) {
                children(node, model: model, env: env, depth: depth)
            }
            return AnyView(stack)

        case "zstack":
            let stack = ZStack(alignment: Theme.alignment(node.align)) {
                children(node, model: model, env: env, depth: depth)
            }
            return AnyView(stack)

        case "group":
            return AnyView(Group { children(node, model: model, env: env, depth: depth) })

        case "spacer":
            return AnyView(Spacer(minLength: node.minLength))

        case "divider":
            return AnyView(Divider())

        case "text":
            return AnyView(text(node.value ?? Str.plain(""), style: env.style, env: env))

        case "image":
            if let sys = node.system {
                return AnyView(Image(systemName: sys).font(env.style.resolvedFont()))
            }
            return AnyView(
                Image(systemName: "photo")
                    .font(env.style.resolvedFont())
                    .foregroundStyle(.secondary)
            )

        case "label":
            let t = text(node.value ?? Str.plain(""), style: env.style, env: env)
            if let sys = node.system {
                return AnyView(Label { t } icon: { Image(systemName: sys) })
            }
            return AnyView(t)

        case "button":
            let label = node.label.map { view($0, model: model, env: env, depth: depth + 1) }
                ?? AnyView(text(node.value ?? Str.plain("Button"), style: env.style, env: env))
            let actions = node.actions ?? []
            return AnyView(
                Button(action: {
                    MainActor.assumeIsolated { model.run(actions, env: env) }
                }) { label }
            )

        case "textfield", "securefield", "textarea":
            let promptText = node.prompt.map { evalStr($0, env: env) } ?? ""
            let b = model.binding(name: node.binding ?? "")
            if node.k == "securefield" {
                return AnyView(SecureField(promptText, text: b).font(env.style.resolvedFont()))
            }
            return AnyView(TextField(promptText, text: b).font(env.style.resolvedFont()))

        case "toggle":
            let labelText = node.value.map { evalStr($0, env: env) } ?? ""
            let b = model.boolBinding(name: node.binding ?? "")
            return AnyView(Toggle(labelText, isOn: b).font(env.style.resolvedFont()))

        case "slider":
            let b = model.doubleBinding(name: node.binding ?? "")
            let lo = node.minValue ?? 0
            let hi = node.maxValue ?? 1
            return AnyView(Slider(value: b, in: lo...max(lo + 0.0001, hi)))

        case "progress":
            if let e = node.expr {
                let v = eval(e, env: env).asDouble
                return AnyView(ProgressView(value: v).progressViewStyle(.linear))
            }
            return AnyView(ProgressView())

        case "shape":
            let fill = Theme.color(node.color ?? ColorRef(name: "accent"))
            switch node.shape ?? "rect" {
            case "circle": return AnyView(Circle().fill(fill))
            case "capsule": return AnyView(Capsule().fill(fill))
            case "ellipse": return AnyView(Ellipse().fill(fill))
            case "rounded":
                return AnyView(RoundedRectangle(cornerRadius: node.radius ?? 8).fill(fill))
            default: return AnyView(Rectangle().fill(fill))
            }

        case "color":
            return AnyView(Theme.color(node.color ?? ColorRef(name: "clear")))

        case "scroll":
            let axis: Axis.Set = (node.axis == "horizontal") ? .horizontal : .vertical
            let shows = node.showsIndicator ?? false
            if SnapshotMode.isOn {
                // Offscreen ImageRenderer cannot rasterise a ScrollView; snapshot mode
                // renders the same children in a plain stack so layout can be verified.
                return AnyView(
                    Group {
                        if axis == .horizontal {
                            HStack(spacing: node.spacing) { children(node, model: model, env: env, depth: depth) }
                        } else {
                            VStack(spacing: node.spacing) { children(node, model: model, env: env, depth: depth) }
                        }
                    }
                )
            }
            return AnyView(
                ScrollView(axis, showsIndicators: shows) {
                    if axis == .horizontal {
                        HStack(spacing: node.spacing) {
                            children(node, model: model, env: env, depth: depth)
                        }
                    } else {
                        VStack(spacing: node.spacing) {
                            children(node, model: model, env: env, depth: depth)
                        }
                    }
                }
            )

        case "lazyvstack":
            return AnyView(
                LazyVStack(alignment: Theme.horizontalAlignment(node.align), spacing: node.spacing) {
                    children(node, model: model, env: env, depth: depth)
                }
            )

        case "lazyhstack":
            return AnyView(
                LazyHStack(alignment: Theme.verticalAlignment(node.align), spacing: node.spacing) {
                    children(node, model: model, env: env, depth: depth)
                }
            )

        case "lazyvgrid":
            let count = max(1, node.columns ?? 2)
            let cols = Array(repeating: GridItem(.flexible(), spacing: node.spacing), count: count)
            return AnyView(
                LazyVGrid(columns: cols, spacing: node.spacing) {
                    children(node, model: model, env: env, depth: depth)
                }
            )

        case "if":
            let c = node.cond.map { evalCond($0, env: env) } ?? false
            let list = c ? (node.then ?? []) : (node.otherwise ?? [])
            return AnyView(
                Group {
                    ForEach(Array(list.enumerated()), id: \.offset) { _, child in
                        view(child, model: model, env: env, depth: depth + 1)
                    }
                }
            )

        case "foreach":
            let from = node.from.map { eval($0, env: env).asInt } ?? 0
            let to = node.to.map { eval($0, env: env).asInt } ?? 0
            let name = node.variable ?? "i"
            let list = node.children ?? []
            let range = Array(min(from, to)..<max(from, to))
            return AnyView(
                ForEach(range, id: \.self) { i in
                    ForEach(Array(list.enumerated()), id: \.offset) { _, child in
                        view(child, model: model, env: env.child(name, .int(i)), depth: depth + 1)
                    }
                }
            )

        case "custom":
            guard let name = node.name, let def = model.program?.views[name] else {
                return AnyView(EmptyView())
            }
            var bound = Env()
            bound.style = env.style
            for (k, e) in node.args ?? [:] {
                bound.values[k] = eval(e, env: env)
            }
            let bodyStyle = bound.style.merging(def.body.mods)
            bound.style = bodyStyle
            return view(def.body, model: model, env: bound, depth: depth + 1)

        case "navstack":
            if SnapshotMode.isOn {
                return AnyView(children(node, model: model, env: env, depth: depth))
            }
            let binding = Binding<[NavEntry]>(
                get: { [weak model] in model?.path ?? [] },
                set: { [weak model] in model?.path = $0 }
            )
            return AnyView(
                NavigationStack(path: binding) {
                    children(node, model: model, env: env, depth: depth)
                        .navigationDestination(for: NavEntry.self) { entry in
                            destination(entry, model: model, env: env)
                        }
                }
            )

        case "navlink":
            let label = node.label.map { view($0, model: model, env: env, depth: depth + 1) }
                ?? AnyView(text(node.value ?? Str.plain("Link"), style: env.style, env: env))
            var args: [String: Value] = [:]
            for (k, e) in node.args ?? [:] { args[k] = eval(e, env: env) }
            let entry = NavEntry(name: node.name ?? "", args: args)
            return AnyView(NavigationLink(value: entry) { label })

        case "tabview":
            let tabs = node.tabs ?? []
            let binding = Binding<Int>(
                get: { [weak model] in model?.tab ?? 0 },
                set: { [weak model] in model?.tab = $0 }
            )
            return AnyView(
                TabView(selection: binding) {
                    ForEach(Array(tabs.enumerated()), id: \.offset) { idx, tab in
                        view(tab.content, model: model, env: env, depth: depth + 1)
                            .tabItem {
                                if let sys = tab.system {
                                    Label(tab.label, systemImage: sys)
                                } else {
                                    Text(tab.label)
                                }
                            }
                            .tag(idx)
                    }
                }
            )

        default:
            // Unknown construct: render children if any so the preview stays useful.
            if let kids = node.children, !kids.isEmpty {
                return AnyView(
                    VStack(alignment: .leading, spacing: node.spacing) {
                        ForEach(Array(kids.enumerated()), id: \.offset) { _, child in
                            view(child, model: model, env: env, depth: depth + 1)
                        }
                    }
                )
            }
            return AnyView(EmptyView())
        }
    }

    @MainActor
    static func destination(_ entry: NavEntry, model: PreviewModel, env: Env) -> AnyView {
        guard let def = model.program?.views[entry.name] else {
            return AnyView(Text("Missing view: \(entry.name)").font(.caption))
        }
        var e = Env(values: model.state)
        e.style = TextStyle()
        for (k, v) in entry.args { e.values[k] = v }
        e.style = e.style.merging(def.body.mods)
        return AnyView(
            ScrollView {
                view(def.body, model: model, env: e, depth: 1)
                    .frame(maxWidth: .infinity)
            }
            .navigationTitle(def.name)
        )
    }

    // MARK: text

    @MainActor
    static func text(_ str: Str, style: TextStyle, env: Env = Env()) -> Text {
        var out = Text("")
        for p in str.parts {
            switch p {
            case .lit(let s): out = out + Text(s)
            case .expr(let e): out = out + Text(eval(e, env: env).display)
            }
        }
        out = out.font(style.resolvedFont())
        if let c = style.color { out = out.foregroundColor(c) }
        return out
    }

    // MARK: modifiers

    @MainActor
    static func applyMods(_ view: AnyView, _ mods: [Mod]?, model: PreviewModel, env: Env, depth: Int) -> AnyView {
        guard let mods, !mods.isEmpty else { return view }
        var v = view
        for m in mods {
            switch m.m {
            case "padding":
                if let all = m.all { v = AnyView(v.padding(all)) ; break }
                if m.h != nil || m.v != nil {
                    v = AnyView(v.padding(.horizontal, m.h ?? 0).padding(.vertical, m.v ?? 0))
                    break
                }
                var insets = EdgeInsets()
                insets.top = m.top ?? 0
                insets.bottom = m.bottom ?? 0
                insets.leading = m.leading ?? 0
                insets.trailing = m.trailing ?? 0
                v = AnyView(v.padding(insets))
            case "frame":
                v = AnyView(v.frame(
                    minWidth: m.minW, idealWidth: nil,
                    maxWidth: m.maxW == -1 ? .infinity : m.maxW,
                    minHeight: m.minH, idealHeight: nil,
                    maxHeight: m.maxH == -1 ? .infinity : m.maxH,
                    alignment: Theme.alignment(m.align)))
            case "fixedframe":
                v = AnyView(v.frame(width: m.w, height: m.height, alignment: Theme.alignment(m.align)))
            case "bg":
                if let c = m.color { v = AnyView(v.background(Theme.color(c))) }
            case "overlay":
                if let n = m.node {
                    v = AnyView(v.overlay(alignment: Theme.alignment(m.align)) {
                        Renderer.view(n, model: model, env: env, depth: depth + 1)
                    })
                }
            case "corner":
                v = AnyView(v.cornerRadius(m.r ?? 8))
            case "clip":
                switch m.shape ?? "rect" {
                case "circle": v = AnyView(v.clipShape(Circle()))
                case "capsule": v = AnyView(v.clipShape(Capsule()))
                case "rounded": v = AnyView(v.clipShape(RoundedRectangle(cornerRadius: m.r ?? 8)))
                default: v = AnyView(v.clipped())
                }
            case "opacity":
                v = AnyView(v.opacity(m.alpha ?? 1))
            case "shadow":
                v = AnyView(v.shadow(color: .black.opacity(0.25), radius: m.r ?? 3, x: m.x ?? 0, y: m.y ?? 0))
            case "offset":
                v = AnyView(v.offset(x: m.x ?? 0, y: m.y ?? 0))
            case "scale":
                v = AnyView(v.scaleEffect(m.alpha ?? 1))
            case "rotate":
                v = AnyView(v.rotationEffect(.degrees(m.deg ?? 0)))
            case "border":
                let c = Theme.color(m.color ?? ColorRef(name: "gray"))
                v = AnyView(v.overlay(Rectangle().stroke(c, lineWidth: m.width ?? 1)))
            case "disabled":
                v = AnyView(v.disabled(m.flag ?? true))
            case "tint":
                if let c = m.color { v = AnyView(v.tint(Theme.color(c))) }
            case "ignoresSafeArea":
                v = AnyView(v.ignoresSafeArea())
            case "navtitle":
                if let t = m.style { v = AnyView(v.navigationTitle(t)) }
            case "background":
                if let n = m.node {
                    v = AnyView(v.background(Renderer.view(n, model: model, env: env, depth: depth + 1)))
                }
            // style-only modifiers are handled through TextStyle
            case "font", "weight", "bold", "italic", "fg", "lineLimit":
                break
            default:
                break
            }
        }
        return v
    }
}

// Convenience wrapper used by the app and by the headless renderer.
enum SnapshotMode {
    nonisolated(unsafe) static var isOn = false
}

struct NodeRootView: View {
    @ObservedObject var model: PreviewModel
    var program: Program

    var body: some View {
        Renderer.view(program.root, model: model, env: Env(values: model.state))
    }
}
