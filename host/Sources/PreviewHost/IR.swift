import Foundation

// MARK: - Values

enum Value: Codable, Hashable {
    case int(Int)
    case double(Double)
    case string(String)
    case bool(Bool)
    case null

    enum CodingKeys: String, CodingKey { case t, i, d, s, b }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let t = try c.decode(String.self, forKey: .t)
        switch t {
        case "int": self = .int(try c.decode(Int.self, forKey: .i))
        case "double": self = .double(try c.decode(Double.self, forKey: .d))
        case "string": self = .string(try c.decode(String.self, forKey: .s))
        case "bool": self = .bool(try c.decode(Bool.self, forKey: .b))
        default: self = .null
        }
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .int(let v): try c.encode("int", forKey: .t); try c.encode(v, forKey: .i)
        case .double(let v): try c.encode("double", forKey: .t); try c.encode(v, forKey: .d)
        case .string(let v): try c.encode("string", forKey: .t); try c.encode(v, forKey: .s)
        case .bool(let v): try c.encode("bool", forKey: .t); try c.encode(v, forKey: .b)
        case .null: try c.encode("null", forKey: .t)
        }
    }

    var display: String {
        switch self {
        case .int(let v): return String(v)
        case .double(let v):
            if v == v.rounded() && abs(v) < 1e15 { return String(Int(v)) }
            return String(format: "%g", v)
        case .string(let v): return v
        case .bool(let v): return v ? "true" : "false"
        case .null: return ""
        }
    }

    var asDouble: Double {
        switch self {
        case .int(let v): return Double(v)
        case .double(let v): return v
        case .string(let v): return Double(v) ?? 0
        case .bool(let v): return v ? 1 : 0
        case .null: return 0
        }
    }

    var asBool: Bool {
        switch self {
        case .bool(let v): return v
        case .int(let v): return v != 0
        case .double(let v): return v != 0
        case .string(let v): return !v.isEmpty
        case .null: return false
        }
    }

    var asInt: Int { Int(asDouble) }

    var isNumeric: Bool {
        if case .int = self { return true }
        if case .double = self { return true }
        return false
    }
}

func num(_ v: Double) -> Value {
    if v == v.rounded() && abs(v) < 1e15 { return .int(Int(v)) }
    return .double(v)
}

// MARK: - Expressions

indirect enum Expr: Codable {
    case literal(Value)
    case ref(String)             // state var or parameter by name
    case member(String)          // self.x / object.x resolved to bare name
    case bin(String, Expr, Expr)
    case str(Str)
    case ternary(Cond, Expr, Expr)
    case not(Expr)
    case neg(Expr)
    case call(String, [Expr])

    enum CodingKeys: String, CodingKey {
        case k, v, name, op, l, r, parts, c, a, b, e, args, fn
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let k = try c.decode(String.self, forKey: .k)
        switch k {
        case "lit": self = .literal(try c.decode(Value.self, forKey: .v))
        case "ref": self = .ref(try c.decode(String.self, forKey: .name))
        case "member": self = .member(try c.decode(String.self, forKey: .name))
        case "str": self = .str(try c.decode(Str.self, forKey: .v))
        case "tern":
            self = .ternary(
                try c.decode(Cond.self, forKey: .c),
                try c.decode(Expr.self, forKey: .a),
                try c.decode(Expr.self, forKey: .b))
        case "not": self = .not(try c.decode(Expr.self, forKey: .e))
        case "neg": self = .neg(try c.decode(Expr.self, forKey: .e))
        case "bin":
            self = .bin(
                try c.decode(String.self, forKey: .op),
                try c.decode(Expr.self, forKey: .l),
                try c.decode(Expr.self, forKey: .r))
        case "call":
            self = .call(
                try c.decode(String.self, forKey: .fn),
                try c.decodeIfPresent([Expr].self, forKey: .args) ?? [])
        default:
            throw DecodingError.dataCorruptedError(forKey: .k, in: c, debugDescription: "unknown expr \(k)")
        }
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .literal(let v): try c.encode("lit", forKey: .k); try c.encode(v, forKey: .v)
        case .ref(let n): try c.encode("ref", forKey: .k); try c.encode(n, forKey: .name)
        case .member(let n): try c.encode("member", forKey: .k); try c.encode(n, forKey: .name)
        case .str(let s): try c.encode("str", forKey: .k); try c.encode(s, forKey: .v)
        case .ternary(let cc, let a, let b):
            try c.encode("tern", forKey: .k); try c.encode(cc, forKey: .c)
            try c.encode(a, forKey: .a); try c.encode(b, forKey: .b)
        case .not(let e): try c.encode("not", forKey: .k); try c.encode(e, forKey: .e)
        case .neg(let e): try c.encode("neg", forKey: .k); try c.encode(e, forKey: .e)
        case .bin(let op, let l, let r):
            try c.encode("bin", forKey: .k); try c.encode(op, forKey: .op)
            try c.encode(l, forKey: .l); try c.encode(r, forKey: .r)
        case .call(let fn, let args):
            try c.encode("call", forKey: .k); try c.encode(fn, forKey: .fn); try c.encode(args, forKey: .args)
        }
    }
}

// MARK: - String interpolation

struct Str: Codable {
    enum Part: Codable {
        case lit(String)
        case expr(Expr)

        enum CodingKeys: String, CodingKey { case lit, e }

        init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            if let lit = try c.decodeIfPresent(String.self, forKey: .lit) {
                self = .lit(lit)
            } else {
                self = .expr(try c.decode(Expr.self, forKey: .e))
            }
        }

        func encode(to encoder: Encoder) throws {
            var c = encoder.container(keyedBy: CodingKeys.self)
            switch self {
            case .lit(let s): try c.encode(s, forKey: .lit)
            case .expr(let e): try c.encode(e, forKey: .e)
            }
        }
    }

    var parts: [Part]

    static func plain(_ s: String) -> Str { Str(parts: [.lit(s)]) }
}

// MARK: - Conditions

indirect enum Cond: Codable {
    case `true`
    case `false`
    case ref(String)
    case not(Cond)
    case and([Cond])
    case or([Cond])
    case cmp(String, Expr, Expr)

    enum CodingKeys: String, CodingKey { case k, name, e, items, op, l, r }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .k) {
        case "true": self = .true
        case "false": self = .false
        case "ref": self = .ref(try c.decode(String.self, forKey: .name))
        case "not": self = .not(try c.decode(Cond.self, forKey: .e))
        case "and": self = .and(try c.decode([Cond].self, forKey: .items))
        case "or": self = .or(try c.decode([Cond].self, forKey: .items))
        case "cmp":
            self = .cmp(
                try c.decode(String.self, forKey: .op),
                try c.decode(Expr.self, forKey: .l),
                try c.decode(Expr.self, forKey: .r))
        case let other:
            throw DecodingError.dataCorruptedError(forKey: .k, in: c, debugDescription: "unknown cond \(other)")
        }
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .true: try c.encode("true", forKey: .k)
        case .false: try c.encode("false", forKey: .k)
        case .ref(let n): try c.encode("ref", forKey: .k); try c.encode(n, forKey: .name)
        case .not(let e): try c.encode("not", forKey: .k); try c.encode(e, forKey: .e)
        case .and(let items): try c.encode("and", forKey: .k); try c.encode(items, forKey: .items)
        case .or(let items): try c.encode("or", forKey: .k); try c.encode(items, forKey: .items)
        case .cmp(let op, let l, let r):
            try c.encode("cmp", forKey: .k); try c.encode(op, forKey: .op)
            try c.encode(l, forKey: .l); try c.encode(r, forKey: .r)
        }
    }
}

// MARK: - Colors

struct ColorRef: Codable, Equatable, Hashable {
    var name: String
    var opacity: Double = 1

    enum CodingKeys: String, CodingKey { case name, opacity }

    init(name: String, opacity: Double = 1) {
        self.name = name
        self.opacity = opacity
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? "primary"
        opacity = try c.decodeIfPresent(Double.self, forKey: .opacity) ?? 1
    }
}

// MARK: - Modifiers

struct Mod: Codable {
    var m: String
    var all: CGFloat?
    var h: CGFloat?
    var v: CGFloat?
    var top: CGFloat?
    var bottom: CGFloat?
    var leading: CGFloat?
    var trailing: CGFloat?
    var w: CGFloat?
    var height: CGFloat?
    var maxW: CGFloat?
    var maxH: CGFloat?
    var minW: CGFloat?
    var minH: CGFloat?
    var align: String?
    var color: ColorRef?
    var size: CGFloat?
    var style: String?
    var weight: String?
    var r: CGFloat?
    var shape: String?
    var node: Node?
    var alpha: Double?
    var x: CGFloat?
    var y: CGFloat?
    var deg: Double?
    var n: Int?
    var flag: Bool?
    var edg: String?
    var width: CGFloat?
}

// MARK: - Actions

struct Action: Codable {
    enum CodingKeys: String, CodingKey { case k, target, op, expr, name, args, edge }

    var k: String
    var target: String?
    var op: String?
    var expr: Expr?
    var name: String?
    var args: [String: Expr]?
    var edge: String?

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        k = try c.decode(String.self, forKey: .k)
        target = try c.decodeIfPresent(String.self, forKey: .target)
        op = try c.decodeIfPresent(String.self, forKey: .op)
        expr = try c.decodeIfPresent(Expr.self, forKey: .expr)
        name = try c.decodeIfPresent(String.self, forKey: .name)
        args = try c.decodeIfPresent([String: Expr].self, forKey: .args)
        edge = try c.decodeIfPresent(String.self, forKey: .edge)
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(k, forKey: .k)
        try c.encodeIfPresent(target, forKey: .target)
        try c.encodeIfPresent(op, forKey: .op)
        try c.encodeIfPresent(expr, forKey: .expr)
        try c.encodeIfPresent(name, forKey: .name)
        try c.encodeIfPresent(args, forKey: .args)
        try c.encodeIfPresent(edge, forKey: .edge)
    }
}

// MARK: - Nodes

final class Node: Codable {
    var k: String
    var children: [Node]?
    var mods: [Mod]?
    var spacing: CGFloat?
    var align: String?
    var value: Str?
    var label: Node?
    var actions: [Action]?
    var binding: String?
    var prompt: Str?
    var system: String?
    var imageName: String?
    var minLength: CGFloat?
    var axis: String?
    var columns: Int?
    var shape: String?
    var radius: CGFloat?
    var color: ColorRef?
    var name: String?
    var args: [String: Expr]?
    var cond: Cond?
    var then: [Node]?
    var otherwise: [Node]?
    var from: Expr?
    var to: Expr?
    var variable: String?
    var items: [Expr]?
    var minValue: Double?
    var maxValue: Double?
    var step: Double?
    var expr: Expr?
    var tabs: [TabSpec]?
    var title: Str?
    var showsIndicator: Bool?

    enum CodingKeys: String, CodingKey {
        case k, children, mods, spacing, align, value, label, actions, binding, prompt, system,
             imageName, minLength, axis, columns, shape, radius, color, name, args, cond, then,
             otherwise, from, to, variable, items, minValue, maxValue, step, expr, tabs, title, showsIndicator
    }
}

struct TabSpec: Codable {
    var label: String
    var system: String?
    var content: Node
}

// MARK: - Program

struct StateVar: Codable {
    var name: String
    var kind: String
    var initial: Value
}

struct ViewDef: Codable {
    var name: String
    var params: [ParamSpec]
    var body: Node
    var state: [StateVar]
}

struct ParamSpec: Codable {
    var name: String
    var kind: String
}

struct Program: Codable {
    var version: Int
    var root: Node
    var views: [String: ViewDef]
    var state: [StateVar]
    var theme: String?
    var diagnostics: [Diagnostic]?
}

struct Diagnostic: Codable {
    var line: Int
    var column: Int
    var endLine: Int?
    var endColumn: Int?
    var message: String
    var severity: String
}

// MARK: - Envelope

struct Envelope: Codable {
    var `type`: String
    var gen: Int?
    var program: Program?
    var message: String?
    var ms: Double?
    var device: DeviceSpec?
    var theme: String?
    var scale: Double?
    var chrome: Bool?
    var x: Double?
    var y: Double?
    var w: Double?
    var h: Double?
    var visible: Bool?
    var pid: Int?
}

struct DeviceSpec: Codable {
    var name: String
    var width: Double
    var height: Double
    var cornerRadius: Double
    var topInset: Double
    var bottomInset: Double
    var island: Bool
    var scale: Double
}
