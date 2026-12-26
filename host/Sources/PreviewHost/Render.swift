import SwiftUI
import Foundation

// MARK: - Navigation entry

struct NavEntry: Hashable {
    var name: String
    var args: [String: Value]
}

// MARK: - Text style carried down the tree

struct TextStyle {
    var font: Font?
    var weight: String?
    var bold = false
    var italic = false
    var color: Color?
    var lineLimit: Int?

    func merging(_ mods: [Mod]?) -> TextStyle {
        var s = self
        guard let mods else { return s }
        for m in mods {
            switch m.m {
            case "font":
                s.font = Theme.font(m.style, size: m.size, weight: m.weight ?? s.weight)
                if let w = m.weight { s.weight = w }
            case "weight": if let w = m.weight { s.weight = w }
            case "bold": s.bold = true
            case "italic": s.italic = true
            case "fg": if let c = m.color { s.color = Theme.color(c) }
            case "lineLimit": s.lineLimit = m.n
            default: break
            }
        }
        return s
    }

    func resolvedFont() -> Font {
        var f = font ?? .system(.body)
        if bold { f = f.bold() }
        if italic { f = f.italic() }
        if let weight { f = f.weight(Theme.weightValue(weight)) }
        return f
    }
}

// MARK: - Model

@MainActor
final class PreviewModel: ObservableObject {
    @Published var program: Program?
    @Published var state: [String: Value] = [:]
    @Published var path: [NavEntry] = []
    @Published var tab: Int = 0
    @Published var renderError: String?
    @Published var generation: Int = 0

    func load(_ program: Program) {
        // Keep existing state values when the variable still exists with the same kind.
        var next: [String: Value] = [:]
        for sv in program.state {
            if let old = state[sv.name], sameKind(old, sv.initial) {
                next[sv.name] = old
            } else {
                next[sv.name] = sv.initial
            }
        }
        for (_, def) in program.views {
            for sv in def.state {
                if let old = state[sv.name], sameKind(old, sv.initial) {
                    next[sv.name] = old
                } else {
                    next[sv.name] = sv.initial
                }
            }
        }
        self.program = program
        self.state = next
        self.generation += 1
    }

    private func sameKind(_ a: Value, _ b: Value) -> Bool {
        switch (a, b) {
        case (.int, .int), (.double, .double), (.string, .string), (.bool, .bool): return true
        default: return false
        }
    }

    func value(_ name: String) -> Value {
        state[name] ?? .null
    }

    func set(_ name: String, _ v: Value) {
        state[name] = v
    }

    func binding(name: String) -> Binding<String> {
        Binding(
            get: { [weak self] in self?.state[name]?.display ?? "" },
            set: { [weak self] in self?.state[name] = .string($0) }
        )
    }

    func boolBinding(name: String) -> Binding<Bool> {
        Binding(
            get: { [weak self] in self?.state[name]?.asBool ?? false },
            set: { [weak self] in self?.state[name] = .bool($0) }
        )
    }

    func doubleBinding(name: String) -> Binding<Double> {
        Binding(
            get: { [weak self] in self?.state[name]?.asDouble ?? 0 },
            set: { [weak self] in self?.state[name] = num($0) }
        )
    }

    func run(_ actions: [Action], env: Env) {
        for a in actions {
            switch a.k {
            case "set":
                guard let target = a.target else { continue }
                let rhs = a.expr.map { eval($0, env: env) } ?? .null
                let op = a.op ?? "="
                switch op {
                case "+=": set(target, add(value(target), rhs))
                case "-=": set(target, sub(value(target), rhs))
                case "*=": set(target, mul(value(target), rhs))
                case "/=":
                    let d = rhs.asDouble
                    set(target, d == 0 ? num(0) : num(value(target).asDouble / d))
                default:
                    set(target, coerce(rhs, like: value(target)))
                }
            case "toggle":
                if let target = a.target { set(target, .bool(!value(target).asBool)) }
            case "push":
                if let name = a.name {
                    var args: [String: Value] = [:]
                    for (k, e) in a.args ?? [:] { args[k] = eval(e, env: env) }
                    path.append(NavEntry(name: name, args: args))
                }
            case "pop":
                if !path.isEmpty { path.removeLast() }
            case "tab":
                if let e = a.expr { tab = eval(e, env: env).asInt }
            case "reset":
                if let p = program {
                    var next: [String: Value] = [:]
                    for sv in p.state { next[sv.name] = sv.initial }
                    for (_, def) in p.views { for sv in def.state { next[sv.name] = sv.initial } }
                    state = next
                    path = []
                    tab = 0
                }
            default: break
            }
        }
    }

    private func coerce(_ v: Value, like old: Value) -> Value {
        switch (old, v) {
        case (.int, .double(let d)): return .int(Int(d))
        case (.double, .int(let i)): return .double(Double(i))
        case (.string, .int(let i)): return .string(String(i))
        case (.string, .double(let d)): return .string(Value.double(d).display)
        default: return v
        }
    }
}

// MARK: - Environment

struct Env {
    var values: [String: Value] = [:]
    var style = TextStyle()

    func child(_ name: String, _ v: Value) -> Env {
        var e = self
        e.values[name] = v
        return e
    }
}

// MARK: - Evaluation

@MainActor
func eval(_ e: Expr, env: Env) -> Value {
    switch e {
    case .literal(let v): return v
    case .ref(let n), .member(let n): return env.values[n] ?? .null
    case .str(let s): return .string(evalStr(s, env: env))
    case .neg(let inner):
        let v = eval(inner, env: env)
        return v.isNumeric ? num(-v.asDouble) : v
    case .not(let inner):
        return .bool(!eval(inner, env: env).asBool)
    case .ternary(let c, let a, let b):
        return evalCond(c, env: env) ? eval(a, env: env) : eval(b, env: env)
    case .bin(let op, let l, let r):
        let lv = eval(l, env: env)
        let rv = eval(r, env: env)
        switch op {
        case "+":
            if case .string = lv { return .string(lv.display + rv.display) }
            if case .string = rv { return .string(lv.display + rv.display) }
            return add(lv, rv)
        case "-": return sub(lv, rv)
        case "*": return mul(lv, rv)
        case "/": return rv.asDouble == 0 ? num(0) : num(lv.asDouble / rv.asDouble)
        case "%": return rv.asDouble == 0 ? num(0) : num(lv.asDouble.truncatingRemainder(dividingBy: rv.asDouble))
        default: return lv
        }
    case .call(let fn, let args):
        let vals = args.map { eval($0, env: env) }
        switch fn {
        case "String": return .string(vals.first?.display ?? "")
        case "Int": return .int(vals.first?.asInt ?? 0)
        case "Double": return num(vals.first?.asDouble ?? 0)
        case "max": return num(max(vals.first?.asDouble ?? 0, vals.last?.asDouble ?? 0))
        case "min": return num(min(vals.first?.asDouble ?? 0, vals.last?.asDouble ?? 0))
        case "abs": return num(abs(vals.first?.asDouble ?? 0))
        default: return vals.first ?? .null
        }
    }
}

@MainActor
func evalStr(_ s: Str, env: Env) -> String {
    var out = ""
    for p in s.parts {
        switch p {
        case .lit(let t): out += t
        case .expr(let e): out += eval(e, env: env).display
        }
    }
    return out
}

@MainActor
func evalCond(_ c: Cond, env: Env) -> Bool {
    switch c {
    case .true: return true
    case .false: return false
    case .ref(let n):
        let v = env.values[n] ?? .null
        return v.asBool
    case .not(let inner): return !evalCond(inner, env: env)
    case .and(let items): return items.allSatisfy { evalCond($0, env: env) }
    case .or(let items): return items.contains { evalCond($0, env: env) }
    case .cmp(let op, let l, let r):
        let lv = eval(l, env: env)
        let rv = eval(r, env: env)
        switch op {
        case "==": return equal(lv, rv)
        case "!=": return !equal(lv, rv)
        case "<": return lv.asDouble < rv.asDouble
        case "<=": return lv.asDouble <= rv.asDouble
        case ">": return lv.asDouble > rv.asDouble
        case ">=": return lv.asDouble >= rv.asDouble
        default: return false
        }
    }
}

func equal(_ a: Value, _ b: Value) -> Bool {
    if a.isNumeric && b.isNumeric { return a.asDouble == b.asDouble }
    switch (a, b) {
    case (.string(let x), .string(let y)): return x == y
    case (.bool(let x), .bool(let y)): return x == y
    case (.null, .null): return true
    default: return a.display == b.display
    }
}

func add(_ a: Value, _ b: Value) -> Value {
    if case .string = a { return .string(a.display + b.display) }
    if case .int = a, case .int = b { return .int(a.asInt + b.asInt) }
    return num(a.asDouble + b.asDouble)
}
func sub(_ a: Value, _ b: Value) -> Value {
    if case .int = a, case .int = b { return .int(a.asInt - b.asInt) }
    return num(a.asDouble - b.asDouble)
}
func mul(_ a: Value, _ b: Value) -> Value {
    if case .int = a, case .int = b { return .int(a.asInt * b.asInt) }
    return num(a.asDouble * b.asDouble)
}
