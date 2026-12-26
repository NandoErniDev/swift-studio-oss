/* Swift Studio – evaluator and DOM renderer for the SwiftUI subset. */
(function () {
  const SS = (window.SS = window.SS || {});
  const V = SS.vdom;
  const h = V.h;
  const t = V.t;
  const html = V.html;

  function SSError(message, line) {
    const e = new Error(message);
    e.isSSError = true;
    e.line = line || 1;
    return e;
  }

  /* ---------------- design values ---------------- */

  const SYS_COLOR_VAR = {
    blue: '--c-blue', red: '--c-red', green: '--c-green', orange: '--c-orange',
    yellow: '--c-yellow', pink: '--c-pink', purple: '--c-purple', gray: '--c-gray',
    mint: '--c-mint', teal: '--c-teal', indigo: '--c-indigo', brown: '--c-brown',
    cyan: '--c-cyan', black: '#000', white: '#fff', clear: 'transparent',
    primary: '--label', secondary: '--label-2', tertiary: '--label-3',
    accent: '--tint', quaternary: '--label-4'
  };

  const SYS_COLORS = {};
  Object.keys(SYS_COLOR_VAR).forEach(function (k) {
    const raw = SYS_COLOR_VAR[k];
    const css = raw.charAt(0) === '#' || raw === 'transparent' ? raw : 'var(' + raw + ')';
    SYS_COLORS[k] = { kind: 'color', css: css, name: k };
  });

  const FONT_STYLES = {
    largeTitle: [34, 41, 700, -0.4],
    title: [28, 34, 700, -0.3],
    title2: [22, 28, 700, -0.2],
    title3: [20, 25, 600, -0.1],
    headline: [17, 22, 600, 0],
    body: [17, 22, 400, 0],
    callout: [16, 21, 400, 0],
    subheadline: [15, 20, 400, 0],
    footnote: [13, 18, 400, 0],
    caption: [12, 16, 400, 0],
    caption2: [11, 13, 400, 0]
  };

  const WEIGHTS = {
    ultraLight: 100, thin: 200, light: 300, regular: 400, medium: 500,
    semibold: 600, bold: 700, heavy: 800, black: 900
  };

  const MATERIALS = {
    ultraThinMaterial: 'rgba(255,255,255,0.24)',
    thinMaterial: 'rgba(255,255,255,0.4)',
    regularMaterial: 'rgba(255,255,255,0.62)',
    thickMaterial: 'rgba(255,255,255,0.8)',
    ultraThickMaterial: 'rgba(255,255,255,0.92)',
    bar: 'rgba(255,255,255,0.72)'
  };

  const DEFAULT_TEXT = 17;

  function fmt(v) {
    if (v === null || v === undefined) return '';
    if (typeof v === 'number') {
      if (Number.isInteger(v)) return String(v);
      return String(Math.round(v * 10000) / 10000);
    }
    if (typeof v === 'boolean') return v ? 'true' : 'false';
    if (Array.isArray(v)) return '[' + v.map(fmt).join(', ') + ']';
    if (v.kind === 'color') return v.name || 'Color';
    if (v.kind === 'enum') return v.name;
    if (v.kind === 'closure') return '<Closure>';
    if (v.kind === 'binding') return '$' + (v.name || 'value');
    if (v.kind === 'view') return v.name + '()';
    return String(v);
  }

  function colorCss(v) {
    if (!v) return null;
    if (typeof v === 'string') return v;
    if (v.kind === 'color') {
      if (v.alpha !== undefined && v.alpha < 1) {
        return 'color-mix(in srgb, ' + v.css + ' ' + Math.round(v.alpha * 100) + '%, transparent)';
      }
      return v.css;
    }
    if (v.kind === 'enum') {
      if (v.name === 'primary') return 'var(--label)';
      if (v.name === 'secondary') return 'var(--label-2)';
      if (v.name === 'tertiary') return 'var(--label-3)';
      if (v.name === 'white') return '#fff';
      if (v.name === 'black') return '#000';
      if (v.name === 'clear') return 'transparent';
      if (SYS_COLOR_VAR[v.name]) return 'var(' + SYS_COLOR_VAR[v.name] + ')';
    }
    if (v.kind === 'gradient') return v.css;
    return null;
  }

  function asColor(v) {
    if (!v) return null;
    if (v.kind === 'color') return v;
    if (v.kind === 'enum' && SYS_COLORS[v.name]) return SYS_COLORS[v.name];
    if (v.kind === 'enum') {
      const c = SYS_COLORS[v.name];
      if (c) return c;
      if (v.name === 'primary') return SYS_COLORS.primary;
      if (v.name === 'secondary') return SYS_COLORS.secondary;
    }
    return null;
  }

  function asFont(v) {
    if (!v) return null;
    if (v.kind === 'font') return v;
    if (v.kind === 'enum' && FONT_STYLES[v.name]) {
      const s = FONT_STYLES[v.name];
      return { kind: 'font', size: s[0], lineHeight: s[1], weight: s[2], tracking: s[3], design: 'default' };
    }
    if (v.kind === 'ns' && v.name === 'Font') return { kind: 'font', size: 17, weight: 400, lineHeight: 22, design: 'default' };
    return null;
  }

  function asWeight(v) {
    if (typeof v === 'number') return v;
    if (v && v.kind === 'enum') return WEIGHTS[v.name] || null;
    return null;
  }

  function cssColorWithAlpha(v, alpha) {
    const base = colorCss(v);
    if (!base) return null;
    return 'color-mix(in srgb, ' + base + ' ' + Math.round(alpha * 100) + '%, transparent)';
  }

  /* ---------------- runtime ---------------- */

  function Runtime() {
    this.state = new Map();
    this.nav = new Map();
    this.tabs = new Map();
    this.invalidate = function () {};
    this.pathCount = new Map();
    this.warnings = [];
  }

  Runtime.prototype.resetPath = function (parent) {
    const key = parent || '';
    this.pathCount.set(key, 0);
    return key;
  };
  Runtime.prototype.nextPath = function (parent, name) {
    const n = (this.pathCount.get(parent) || 0) + 1;
    this.pathCount.set(parent, n);
    return parent + '/' + name + ':' + n;
  };

  function Scope(parent, path) {
    this.parent = parent;
    this.path = path;
    this.vars = new Map();
    this.states = new Map();
  }

  function childScope(parent, path) {
    const s = new Scope(parent, path || (parent ? parent.path : ''));
    return s;
  }

  function findVar(scope, name) {
    let s = scope;
    while (s) {
      if (s.vars.has(name)) return { scope: s, kind: 'var', value: s.vars.get(name) };
      if (s.states.has(name)) return { scope: s, kind: 'state', member: s.states.get(name) };
      s = s.parent;
    }
    return null;
  }

  function stateKey(scope, name) {
    return scope.path + '#' + name;
  }

  function readState(scope, member, ctx) {
    const key = stateKey(scope, member.name);
    if (ctx.rt.state.has(key)) return ctx.rt.state.get(key);
    let value = null;
    if (member.expr) {
      const c = Object.assign({}, ctx, { scope: scope });
      value = evalExpr(member.expr, c);
    }
    ctx.rt.state.set(key, value);
    return value;
  }

  function setStateValue(scope, name, value, ctx) {
    const key = stateKey(scope, name);
    ctx.rt.state.set(key, value);
    ctx.rt.invalidate();
  }

  function makeBinding(scope, name, ctx) {
    return {
      kind: 'binding',
      name: name,
      get: function () {
        const f = findVar(scope, name);
        if (!f) return null;
        if (f.kind === 'state') return readState(f.scope, f.member, ctx);
        if (f.value && f.value.kind === 'binding') return f.value.get();
        return f.value;
      },
      set: function (value) {
        const f = findVar(scope, name);
        if (!f) return;
        if (f.kind === 'state') { setStateValue(f.scope, name, value, ctx); return; }
        if (f.value && f.value.kind === 'binding') { f.value.set(value); return; }
        f.scope.vars.set(name, value);
      }
    };
  }

  function bindingValue(v) {
    if (v && v.kind === 'binding') return v.get();
    return v;
  }

  /* ---------------- namespaces ---------------- */

  function ns(name) {
    return { kind: 'ns', name: name };
  }

  function enumVal(type, name) {
    return { kind: 'enum', type: type, name: name };
  }

  function evalMemberOnNs(obj, name, args, ctx) {
    if (obj.name === 'Color') {
      if (name === 'clear') return SYS_COLORS.clear;
      if (SYS_COLORS[name]) return SYS_COLORS[name];
      return SYS_COLORS.primary;
    }
    if (obj.name === 'Font') {
      if (name === 'system') return callBuiltin('Font.system', args, ctx);
      if (name === 'custom') return callBuiltin('Font.custom', args, ctx);
      if (FONT_STYLES[name]) return asFont(enumVal('Font', name));
      return asFont(enumVal('Font', 'body'));
    }
    if (obj.name === 'Image') return callBuiltin('Image', args, ctx);
    if (obj.name === 'ShapeStyle' || obj.name === 'Material') return { kind: 'material', css: MATERIALS[name] || MATERIALS.regularMaterial };
    return enumVal(obj.name, name);
  }

  function evalColorMember(color, name, args, ctx) {
    if (name === 'opacity') {
      const a = numVal(evalExpr(args[0] && args[0].value, ctx), 1);
      return { kind: 'color', css: color.css, name: color.name, alpha: (color.alpha === undefined ? 1 : color.alpha) * a };
    }
    if (name === 'mix') {
      const other = asColor(evalExpr(args[0] && args[0].value, ctx));
      if (other) return { kind: 'color', css: 'color-mix(in srgb, ' + color.css + ' 50%, ' + other.css + ')', name: 'mix' };
      return color;
    }
    return color;
  }

  /* ---------------- expressions ---------------- */

  function numVal(v, d) {
    if (typeof v === 'number' && !isNaN(v)) return v;
    return d;
  }

  function evalExpr(node, ctx) {
    if (!node) return null;
    switch (node.kind) {
      case 'lit': return node.value;
      case 'str': {
        let out = '';
        for (let i = 0; i < node.parts.length; i++) {
          const p = node.parts[i];
          if (p.lit !== undefined) out += p.lit;
          else out += fmt(evalExpr(p.expr, ctx));
        }
        return out;
      }
      case 'ident': return evalIdent(node, ctx);
      case 'self': return ctx.scope;
      case 'enumref': return enumVal(null, node.name);
      case 'array': return node.items.map(function (it) { return evalExpr(it, ctx); });
      case 'binding': return makeBinding(ctx.scope, node.name, ctx);
      case 'member': {
        const obj = evalExpr(node.obj, ctx);
        if (obj && obj.kind === 'ns') return evalMemberOnNs(obj, node.name, [], ctx);
        if (obj && obj.kind === 'enum') {
          if (SYS_COLORS[node.name]) return SYS_COLORS[node.name];
          return enumVal(obj.name, node.name);
        }
        if (obj && obj.kind === 'color') return evalColorMember(obj, node.name, [], ctx);
        if (Array.isArray(obj) && node.name === 'count') return obj.length;
        if (typeof obj === 'string' && node.name === 'count') return obj.length;
        ctx.rt.warnings.push('Eigenschaft ".' + node.name + '" wird nicht unterstützt.');
        return null;
      }
      case 'call': return evalCall(node, ctx);
      case 'subscript': {
        const obj = evalExpr(node.obj, ctx);
        const idx = numVal(evalExpr(node.index, ctx), 0);
        if (Array.isArray(obj)) return obj[idx];
        if (typeof obj === 'string') return obj.charAt(idx);
        return null;
      }
      case 'unary': {
        const v = evalExpr(node.expr, ctx);
        if (node.op === '!') return !truthy(v);
        if (node.op === '-') return -numVal(v, 0);
        return v;
      }
      case 'binary': return evalBinary(node, ctx);
      case 'ternary': return truthy(evalExpr(node.cond, ctx)) ? evalExpr(node.a, ctx) : evalExpr(node.b, ctx);
      case 'closure': return { kind: 'closure', params: node.params, body: node.body, scope: ctx.scope, ctx: ctx };
      default: return null;
    }
  }

  function evalIdent(node, ctx) {
    const found = findVar(ctx.scope, node.name);
    if (found) {
      if (found.kind === 'state') return readState(found.scope, found.member, ctx);
      return found.value;
    }
    if (node.name === 'Color') return ns('Color');
    if (node.name === 'Font') return ns('Font');
    if (node.name === 'Image') return ns('Image');
    if (node.name === 'Material') return ns('Material');
    if (node.name === 'ShapeStyle') return ns('ShapeStyle');
    const top = ctx.prog.topLevel.get(node.name);
    if (top) {
      if (!ctx.rt.state.has('top#' + node.name)) {
        ctx.rt.state.set('top#' + node.name, evalExpr(top.expr, { scope: new Scope(null, '/top'), rt: ctx.rt, prog: ctx.prog }));
      }
      return ctx.rt.state.get('top#' + node.name);
    }
    ctx.rt.warnings.push('"' + node.name + '" ist nicht definiert.');
    return null;
  }

  function truthy(v) {
    if (Array.isArray(v)) return v.length > 0;
    return !!v;
  }

  function evalBinary(node, ctx) {
    const op = node.op;
    const a = evalExpr(node.left, ctx);
    const b = evalExpr(node.right, ctx);
    switch (op) {
      case '-': return numVal(a, 0) - numVal(b, 0);
      case '*': return numVal(a, 0) * numVal(b, 0);
      case '/': return numVal(a, 0) / (numVal(b, 1) || 1);
      case '%': return numVal(a, 0) % (numVal(b, 1) || 1);
      case '==': return looseEq(a, b);
      case '!=': return !looseEq(a, b);
      case '>': return numVal(a, 0) > numVal(b, 0);
      case '<': return numVal(a, 0) < numVal(b, 0);
      case '>=': return numVal(a, 0) >= numVal(b, 0);
      case '<=': return numVal(a, 0) <= numVal(b, 0);
      case '&&': return truthy(a) && truthy(b);
      case '+':
        if (Array.isArray(a) && Array.isArray(b)) return a.concat(b);
        if (typeof a === 'string' || typeof b === 'string') return fmt(a) + fmt(b);
        return numVal(a, 0) + numVal(b, 0);
      case '||': return truthy(a) || truthy(b);
      case '??': return a === null || a === undefined ? b : a;
      case '...': return { kind: 'range', from: numVal(a, 0), to: numVal(b, 0) };
      case '..<': return { kind: 'range', from: numVal(a, 0), to: numVal(b, 0) - 1 };
      default: return null;
    }
  }

  function looseEq(a, b) {
    if (a && a.kind === 'color' && b && b.kind === 'color') return a.css === b.css;
    return a === b;
  }

  function evalArgs(args, ctx) {
    const map = { list: [], closures: [] };
    const closures = [];
    for (let i = 0; i < args.length; i++) {
      const a = args[i];
      let value;
      if (a.value.kind === 'closure') {
        value = evalExpr(a.value, ctx);
        closures.push({ label: a.label, value: value, trailing: a.trailing });
      } else {
        value = evalExpr(a.value, ctx);
      }
      map.list.push(value);
      if (a.label) map[a.label] = value;
    }
    map._closure = closures.length ? closures[closures.length - 1].value : null;
    map._closures = closures;
    return map;
  }

  function evalCall(node, ctx) {
    const callee = node.callee;
    if (callee.kind === 'member') {
      let obj = evalExpr(callee.obj, ctx);
      const args = evalArgs(node.args, ctx);
      if (obj && obj.kind === 'view') {
        return { kind: 'view', name: obj.name, args: obj.args, mods: obj.mods.concat([{ name: callee.name, args: args, line: callee.line }]), line: obj.line };
      }
      if (obj && obj.kind === 'ns') return evalMemberOnNs(obj, callee.name, node.args, ctx);
      if (obj && obj.kind === 'color') return evalColorMember(obj, callee.name, node.args, ctx);
      if (obj && obj.kind === 'enum' && callee.name === 'opacity' && SYS_COLORS[obj.name]) {
        return evalColorMember(SYS_COLORS[obj.name], 'opacity', node.args, ctx);
      }
      if (obj && obj.kind === 'shape') {
        if (callee.name === 'fill') {
          const c = asColor(args.list[0]);
          let g = null;
          const arg = args.list[0];
          if (arg && arg.kind === 'gradient') g = arg;
          if (arg && arg.kind === 'view' && arg.name === 'GradientFill') g = arg.args.gradient;
          obj = Object.assign({}, obj, { fill: c || g });
          return obj;
        }
        if (callee.name === 'stroke') {
          return Object.assign({}, obj, { stroke: asColor(args.list[0]), strokeWidth: numVal(args.list[1], 1.5) });
        }
        return {
          kind: 'view',
          name: 'ShapeView',
          args: { list: [obj], shape: obj },
          mods: [{ name: callee.name, args: args, line: callee.line }],
          line: obj.line || callee.line
        };
      }
      if (obj && obj.kind === 'gradient' && callee.name === 'opacity') {
        return obj;
      }
      if (Array.isArray(obj)) return callMethod(obj, callee.name, args, ctx);
      if (typeof obj === 'string') return callMethod(obj, callee.name, args, ctx);
      if (obj && obj.kind === 'binding' && callee.name === 'wrappedValue') return obj.get();
      ctx.rt.warnings.push('.' + callee.name + '() kann hier nicht angewendet werden.');
      return null;
    }
    if (callee.kind === 'ident') {
      return makeCall(callee.name, node.args, ctx, callee.line);
    }
    if (callee.kind === 'enumref') {
      const args = evalArgs(node.args, ctx);
      if (callee.name === 'system') return makeFontValue(args);
      if (callee.name === 'degrees') return { kind: 'angle', degrees: numVal(args.list[0], 0) };
      if (callee.name === 'constant') {
        return { kind: 'binding', get: function () { return args.list[0]; }, set: function () {} };
      }
      if (callee.name === 'adaptive' || callee.name === 'flexible' || callee.name === 'fixed') {
        return { kind: 'griditem', type: callee.name, min: numVal(args.minimum, 80), max: numVal(args.maximum, 200), size: numVal(args.size, null) };
      }
      if (callee.name === 'easeInOut' || callee.name === 'easeIn' || callee.name === 'easeOut' || callee.name === 'linear' || callee.name === 'spring') {
        return { kind: 'animation', name: callee.name };
      }
      ctx.rt.warnings.push('.' + callee.name + '() wird nicht unterstützt.');
      return null;
    }
    if (callee.kind === 'call' || callee.kind === 'member') {
      const v = evalExpr(callee, ctx);
      return v;
    }
    return null;
  }

  function callMethod(obj, name, args, ctx) {
    if (name === 'count') return obj.length;
    if (name === 'isEmpty') return obj.length === 0;
    if (name === 'uppercased') return String(obj).toUpperCase();
    if (name === 'lowercased') return String(obj).toLowerCase();
    if (name === 'capitalized') return String(obj).replace(/\b\w/g, function (c) { return c.toUpperCase(); });
    if (name === 'prefix') return String(obj).slice(0, numVal(args.list[0], 0));
    if (name === 'contains') return Array.isArray(obj) ? obj.indexOf(args.list[0]) >= 0 : String(obj).indexOf(args.list[0]) >= 0;
    if (name === 'replacingOccurrences') {
      return String(obj).split(String(args.list[0])).join(String(args.list[1] || ''));
    }
    if (name === 'sorted') {
      return obj.slice().sort(function (a, b) { return a > b ? 1 : a < b ? -1 : 0; });
    }
    ctx.rt.warnings.push('Methode ".' + name + '()" wird nicht unterstützt.');
    return null;
  }

  function makeCall(name, argNodes, ctx, line) {
    const args = evalArgs(argNodes, ctx);
    const STRING_VIEWS = {
      Text: 1, Button: 1, Label: 1, TextField: 1, SecureField: 1, Toggle: 1, NavigationLink: 1, Section: 1, ProgressView: 1
    };
    const LAYOUT_VIEWS = {
      VStack: 1, HStack: 1, ZStack: 1, Group: 1, ScrollView: 1, List: 1, Form: 1,
      LazyVStack: 1, LazyHStack: 1, LazyVGrid: 1, NavigationStack: 1, TabView: 1, Section: 1
    };
    if (LAYOUT_VIEWS[name]) {
      return { kind: 'view', name: name, args: args, mods: [], line: line };
    }
    if (name === 'ForEach') {
      return { kind: 'view', name: 'ForEach', args: args, mods: [], line: line };
    }
    if (stringNameViews(name)) {
      return { kind: 'view', name: name, args: args, mods: [], line: line };
    }
    if (name === 'Spacer' || name === 'Divider') {
      return { kind: 'view', name: name, args: args, mods: [], line: line };
    }
    if (name === 'Rectangle' || name === 'Circle' ||
        name === 'Capsule' || name === 'Ellipse' || name === 'RoundedRectangle' || name === 'UnevenRoundedRectangle') {
      if (name === 'RoundedRectangle' || name === 'UnevenRoundedRectangle') {
        return { kind: 'shape', shape: 'rounded', radius: numVal(args.radius !== undefined ? args.radius : args.cornerRadius, 12), fill: null };
      }
      if (name === 'Rectangle') return { kind: 'shape', shape: 'rect', fill: null };
      if (name === 'Circle') return { kind: 'shape', shape: 'circle', fill: null };
      if (name === 'Capsule') return { kind: 'shape', shape: 'capsule', fill: null };
      return { kind: 'shape', shape: 'ellipse', fill: null };
    }
    const local = findVar(ctx.scope, name);
    if (local && (local.kind === 'var' ? local.value && local.value.kind === 'closure' : false)) {
      runClosure(local.value);
      return null;
    }
    if (name === 'Int') return Math.round(numVal(args.list[0], 0));
    if (name === 'Double' || name === 'CGFloat') return numVal(args.list[0], 0);
    if (name === 'String') return fmt(args.list[0]);
    if (name === 'Text') return { kind: 'view', name: 'Text', args: args, mods: [], line: line };
    if (name === 'Image' || name === 'Label' || name === 'Button' || name === 'TextField' || name === 'SecureField' ||
        name === 'Toggle' || name === 'Slider' || name === 'ProgressView' || name === 'NavigationLink' ||
        name === 'Link' || name === 'Menu') {
      return { kind: 'view', name: name, args: args, mods: [], line: line };
    }
    if (name === 'Color') return colorFromArgs(args);
    if (name === 'Font') return callBuiltin('Font', argNodes, ctx);
    if (name === 'LinearGradient') {
      const g = gradientFromArgs(args);
      return { kind: 'view', name: 'GradientFill', args: { list: [g], gradient: g }, mods: [], line: line };
    }
    if (name === 'EdgeInsets') return insetsFromArgs(args);
    if (name === 'GridItem') return gridItemFromArgs(args);
    if (name === 'Binding') return args.list[0] || null;

    const decl = ctx.prog.structs.get(name);
    if (decl) return { kind: 'view', name: name, args: args, mods: [], line: line, custom: decl };

    throw SSError('Unbekannte View "' + name + '". Unterstützt sind die Views aus der Dokumentation.', line);
  }

  function stringNameViews(name) {
    return name === 'Text' || name === 'TextField' || name === 'SecureField' || name === 'Toggle' ||
      name === 'Slider' || name === 'ProgressView' || name === 'Image' || name === 'Label' ||
      name === 'Button' || name === 'NavigationLink' || name === 'Link';
  }

  function makeFontValue(args) {
    const size = numVal(args.size, numVal(args.list[0], 17));
    return {
      kind: 'font',
      size: size,
      weight: asWeight(args.weight) || 400,
      lineHeight: Math.round(size * 1.3),
      design: (args.design && args.design.name) || 'default',
      rounded: args.design && args.design.name === 'rounded'
    };
  }

  function callBuiltin(name, argNodes, ctx) {
    const args = evalArgs(argNodes, ctx);
    if (name === 'Font') {
      const size = numVal(args.size, numVal(args.list[0], 17));
      return { kind: 'font', size: size, weight: asWeight(args.weight) || 400, lineHeight: Math.round(size * 1.3), design: (args.design && args.design.name) || 'default' };
    }
    if (name === 'Font.system') {
      const size = numVal(args.size, 17);
      return { kind: 'font', size: size, weight: asWeight(args.weight) || 400, lineHeight: Math.round(size * 1.3), design: (args.design && args.design.name) || 'default' };
    }
    if (name === 'Font.custom') {
      const size = numVal(args.size, 17);
      return { kind: 'font', size: size, weight: asWeight(args.weight) || 400, lineHeight: Math.round(size * 1.3), design: (args.design && args.design.name) || 'default' };
    }
    if (name === 'Image') return { kind: 'view', name: 'Image', args: args, mods: [] };
    if (name === 'Color') return colorFromArgs(args);
    return null;
  }

  function colorFromArgs(args) {
    const r = numVal(args.red, null);
    if (r !== null) {
      const g = numVal(args.green, 0);
      const b = numVal(args.blue, 0);
      const o = numVal(args.opacity, 1);
      return { kind: 'color', css: 'rgba(' + Math.round(r * 255) + ',' + Math.round(g * 255) + ',' + Math.round(b * 255) + ',' + o + ')', name: 'custom' };
    }
    if (args.white !== undefined) {
      const w = Math.round(numVal(args.white, 0) * 255);
      return { kind: 'color', css: 'rgb(' + w + ',' + w + ',' + w + ')', name: 'custom' };
    }
    if (args.hue !== undefined) {
      return { kind: 'color', css: 'hsl(' + Math.round(numVal(args.hue, 0) * 360) + ',' + Math.round(numVal(args.saturation, 0) * 100) + '%,' + Math.round(numVal(args.brightness, 0) * 50) + '%)', name: 'custom' };
    }
    const c = asColor(args.list[0]);
    if (c) return c;
    return SYS_COLORS.primary;
  }

  function gradientFromArgs(args) {
    const colors = args.colors || args.list[0] || args.list || [];
    const list = Array.isArray(colors) ? colors : [];
    const stops = list.map(function (c) { return colorCss(asColor(c)) || '#888'; });
    if (!stops.length) stops.push('var(--c-blue)', 'var(--c-purple)');
    const p1 = enumPoint(args.startPoint, 'top');
    const p2 = enumPoint(args.endPoint, 'bottom');
    return { kind: 'gradient', css: 'linear-gradient(' + angleFor(p1, p2) + 'deg, ' + stops.join(', ') + ')' };
  }

  function enumPoint(v, d) {
    if (!v) return d;
    if (v.kind === 'enum') return v.name;
    return d;
  }

  function angleFor(a, b) {
    const map = { top: 180, bottom: 0, leading: 90, trailing: 270 };
    if (map[a] !== undefined && map[b] !== undefined) {
      if (a === 'top' && b === 'bottom') return 180;
      if (a === 'leading' && b === 'trailing') return 90;
      if (a === 'bottom' && b === 'top') return 0;
      if (a === 'trailing' && b === 'leading') return 270;
    }
    return 180;
  }

  function insetsFromArgs(args) {
    if (args.list.length >= 4) {
      return { kind: 'insets', top: numVal(args.list[0], 0), leading: numVal(args.list[1], 0), bottom: numVal(args.list[2], 0), trailing: numVal(args.list[3], 0) };
    }
    const h = numVal(args.horizontal, 0);
    const v = numVal(args.vertical, 0);
    return { kind: 'insets', top: v, leading: h, bottom: v, trailing: h };
  }

  function gridItemFromArgs(args) {
    const kind = args.list[0];
    const type = kind && kind.kind === 'enum' ? kind.name : 'flexible';
    return { kind: 'griditem', type: type, min: numVal(args.minimum, 80), max: numVal(args.maximum, 200), size: numVal(args.size, null) };
  }

  /* ---------------- statements ---------------- */

  function renderStatements(stmts, ctx) {
    const out = [];
    for (let i = 0; i < stmts.length; i++) {
      const s = stmts[i];
      if (!s) continue;
      if (s.kind === 'exprstmt') {
        const v = evalExpr(s.expr, ctx);
        pushView(out, v, ctx);
      } else if (s.kind === 'var') {
        ctx.scope.vars.set(s.name, s.expr ? evalExpr(s.expr, ctx) : null);
      } else if (s.kind === 'if') {
        const c = truthy(evalExpr(s.cond, ctx));
        const chosen = c ? s.then : s.else;
        if (chosen) {
          if (Array.isArray(chosen)) out.push.apply(out, renderStatements(chosen, ctx));
          else out.push.apply(out, renderStatements([chosen], ctx));
        }
      } else if (s.kind === 'for') {
        const list = iterate(evalExpr(s.iterable, ctx));
        for (let k = 0; k < list.length; k++) {
          const inner = childScope(ctx.scope, ctx.scope.path);
          inner.vars.set(s.name, list[k]);
          out.push.apply(out, renderStatements(s.body, Object.assign({}, ctx, { scope: inner })));
        }
      } else if (s.kind === 'assign') {
        runStatement(s, ctx);
      }
    }
    return out;
  }

  function pushView(out, v, ctx) {
    if (!v) return;
    if (Array.isArray(v)) {
      for (let i = 0; i < v.length; i++) pushView(out, v[i], ctx);
      return;
    }
    if (v.kind === 'closure') return;
    if (v.kind === 'view' && v.name === 'ForEach') {
      out.push.apply(out, renderForEach(v, ctx));
      return;
    }
    if (v.kind === 'view') { out.push(renderView(v, ctx)); return; }
    if (v.kind === 'shape') { out.push(renderShape(v, ctx)); return; }
    if (typeof v === 'string' || typeof v === 'number') {
      out.push(renderTextValue(v, ctx));
    }
  }

  function renderForEach(v, ctx) {
    const a = v.args || {};
    const items = iterate(a.list[0]);
    const closure = a._closure;
    const out = [];
    if (!closure) {
      ctx.rt.warnings.push('ForEach braucht einen Block mit dem Inhalt.');
      return out;
    }
    for (let i = 0; i < items.length; i++) {
      const nodes = invokeClosure(closure, [items[i], i]);
      for (let k = 0; k < nodes.length; k++) out.push(nodes[k]);
    }
    return out;
  }

  function iterate(v) {
    if (!v) return [];
    if (v.kind === 'range') {
      const out = [];
      for (let i = v.from; i <= v.to; i++) out.push(i);
      return out;
    }
    if (Array.isArray(v)) return v;
    if (typeof v === 'number') {
      const out = [];
      for (let i = 0; i < v; i++) out.push(i);
      return out;
    }
    return [];
  }

  function runStatement(s, ctx) {
    if (s.kind === 'assign') {
      const target = s.target;
      const value = evalExpr(s.value, ctx);
      if (target.kind === 'ident') {
        const found = findVar(ctx.scope, target.name);
        if (!found) { ctx.rt.warnings.push('"' + target.name + '" ist nicht definiert.'); return; }
        let next = value;
        if (s.op !== '=') {
          const current = found.kind === 'state' ? readState(found.scope, found.member, ctx) : found.value;
          if (s.op === '+=') next = (typeof current === 'string' ? current + fmt(value) : numVal(current, 0) + numVal(value, 0));
          else if (s.op === '-=') next = numVal(current, 0) - numVal(value, 0);
          else if (s.op === '*=') next = numVal(current, 0) * numVal(value, 0);
          else if (s.op === '/=') next = numVal(current, 0) / (numVal(value, 1) || 1);
        }
        if (found.kind === 'state') setStateValue(found.scope, target.name, next, ctx);
        else if (found.value && found.value.kind === 'binding') found.value.set(next);
        else found.scope.vars.set(target.name, next);
        return;
      }
      if (target.kind === 'member') {
        const obj = evalExpr(target.obj, ctx);
        if (obj && obj.kind === 'binding') { obj.set(value); return; }
      }
      return;
    }
    if (s.kind === 'exprstmt') { evalExpr(s.expr, ctx); return; }
    if (s.kind === 'if') {
      const c = truthy(evalExpr(s.cond, ctx));
      const chosen = c ? s.then : s.else;
      if (chosen) runStatements(Array.isArray(chosen) ? chosen : [chosen], ctx);
      return;
    }
    if (s.kind === 'for') {
      const list = iterate(evalExpr(s.iterable, ctx));
      for (let k = 0; k < list.length; k++) {
        const inner = childScope(ctx.scope, ctx.scope.path);
        inner.vars.set(s.name, list[k]);
        runStatements(s.body, Object.assign({}, ctx, { scope: inner }));
      }
      return;
    }
    if (s.kind === 'var') {
      ctx.scope.vars.set(s.name, s.expr ? evalExpr(s.expr, ctx) : null);
    }
  }

  function runStatements(stmts, ctx) {
    for (let i = 0; i < stmts.length; i++) runStatement(stmts[i], ctx);
  }

  function invokeClosure(cl, args, extraCtx) {
    if (!cl || cl.kind !== 'closure') return [];
    const scope = childScope(cl.scope, cl.scope.path);
    for (let i = 0; i < cl.params.length; i++) if (cl.params[i] !== '_') scope.vars.set(cl.params[i], args ? args[i] : null);
    return renderStatements(cl.body, Object.assign({}, cl.ctx, extraCtx || {}, { scope: scope }));
  }

  function runClosure(cl) {
    if (!cl || cl.kind !== 'closure') return;
    runStatements(cl.body, cl.ctx);
  }

  /* ---------------- views ---------------- */

  function renderView(v, ctx) {
    let node;
    const decl = v.custom || ctx.prog.structs.get(v.name);
    if (decl) {
      node = renderCustom(decl, v, ctx);
    } else {
      node = buildNamedView(v, ctx);
    }
    if (!node) return h('div');
    for (let i = 0; i < (v.mods || []).length; i++) {
      node = applyModifier(node, v.mods[i], ctx, v);
    }
    return node;
  }

  function renderCustom(decl, v, ctx) {
    const path = ctx.rt.nextPath(ctx.scope.path, decl.name);
    const scope = new Scope(ctx.scope, path);
    const args = v.args || {};
    decl.members.forEach(function (m) {
      if (m.isState) { scope.states.set(m.name, m); return; }
      if (m.name === 'body') return;
      if (args[m.name] !== undefined) {
        scope.vars.set(m.name, m.isBinding ? args[m.name] : bindingValue(args[m.name]));
        return;
      }
      if (args.list && args.list.length) {
        const idx = decl.members.filter(function (x) { return !x.isState && x.name !== 'body'; }).indexOf(m);
        if (idx >= 0 && args.list[idx] !== undefined) { scope.vars.set(m.name, args.list[idx]); return; }
      }
      if (m.isBinding) { scope.vars.set(m.name, null); return; }
      if (m.expr) scope.vars.set(m.name, evalExpr(m.expr, { scope: scope, rt: ctx.rt, prog: ctx.prog }));
      else scope.vars.set(m.name, null);
    });
    const inner = Object.assign({}, ctx, { scope: scope });
    const nodes = renderStatements(decl.body || [], inner);
    if (!nodes.length) return h('div');
    if (nodes.length === 1) return nodes[0];
    const wrap = h('div', 'sw-frag');
    wrap.style.display = 'flex';
    wrap.style.flexDirection = 'column';
    wrap.style.gap = '8px';
    wrap.style.alignSelf = 'stretch';
    wrap.children = nodes;
    return wrap;
  }

  function alignOf(v, d) {
    if (v && v.kind === 'enum') return v.name;
    return d;
  }

  function buildNamedView(v, ctx) {
    const a = v.args || { list: [] };
    switch (v.name) {
      case 'Text': return renderText(a, ctx);
      case 'Label': return renderLabel(a, ctx);
      case 'Image': return renderImage(a, ctx);
      case 'VStack': return renderStack('vstack', a, ctx);
      case 'HStack': return renderStack('hstack', a, ctx);
      case 'ZStack': return renderZStack(a, ctx);
      case 'Spacer': {
        const n = h('div', 'sw-spacer');
        n.style.flex = '1 1 0';
        n.style.alignSelf = 'stretch';
        if (a.minLength !== undefined) {
          n.style.minWidth = numVal(a.minLength, 0) + 'px';
          n.style.minHeight = numVal(a.minLength, 0) + 'px';
        }
        return n;
      }
      case 'Divider': {
        const n = h('div', 'sw-divider');
        return n;
      }
      case 'ScrollView': return renderScroll(a, ctx);
      case 'LazyVStack': return renderStack('vstack', a, ctx);
      case 'LazyHStack': return renderStack('hstack', a, ctx);
      case 'LazyVGrid': return renderGrid(a, ctx, 'v');
      case 'LazyHGrid': return renderGrid(a, ctx, 'h');
      case 'List': return renderList(a, ctx, false);
      case 'Form': return renderList(a, ctx, true);
      case 'Section': return renderSection(a, ctx);
      case 'Group': {
        const n = h('div', 'sw-group');
        n.style.display = 'flex';
        n.style.flexDirection = 'column';
        n.style.alignSelf = 'stretch';
        n.children = flatten(invokeClosure(a._closure, []));
        return n;
      }
      case 'Button': return renderButton(a, ctx);
      case 'TextField': return renderTextField(a, ctx, false);
      case 'SecureField': return renderTextField(a, ctx, true);
      case 'Toggle': return renderToggle(a, ctx);
      case 'Slider': return renderSlider(a, ctx);
      case 'ProgressView': return renderProgress(a, ctx);
      case 'NavigationStack':
      case 'NavigationView': return renderNavigation(a, ctx, v);
      case 'NavigationLink': return renderNavLink(a, ctx);
      case 'TabView': return renderTabView(a, ctx);
      case 'ForEach': return h('div');
      case 'ShapeView': return renderShape(a.shape, ctx);
      case 'Color': return renderShape(colorFromArgs(a), ctx);
      case 'GradientFill': {
        const n = h('div', 'sw-shape sw-gradient');
        const css = a.gradient && a.gradient.css ? a.gradient.css : 'var(--fill)';
        n.style.background = css;
        n.style.alignSelf = 'stretch';
        n.style.width = '100%';
        n.style.height = '100%';
        n.style.minHeight = '80px';
        n.style.flex = '1 1 auto';
        n.__gradient = css;
        return n;
      }
      default:
        throw SSError('View "' + v.name + '" wird nicht unterstützt.', v.line);
    }
  }

  function flatten(list) {
    const out = [];
    for (let i = 0; i < list.length; i++) {
      if (list[i] && list[i].type === 'frag') out.push.apply(out, list[i].children);
      else if (list[i]) out.push(list[i]);
    }
    return out;
  }

  function textBase(font) {
    const f = font || { size: DEFAULT_TEXT, lineHeight: 22, weight: 400, design: 'default' };
    return {
      fontSize: f.size + 'px',
      lineHeight: (f.lineHeight || Math.round(f.size * 1.29)) + 'px',
      fontWeight: String(f.weight || 400),
      letterSpacing: (f.tracking || 0) + 'px',
      fontFamily: fontFamilyFor(f.design)
    };
  }

  function fontFamilyFor(design) {
    if (design === 'monospaced') return 'ui-monospace, SFMono-Regular, "SF Mono", Menlo, monospace';
    if (design === 'rounded') return 'ui-rounded, "SF Pro Rounded", "Hiragino Maru Gothic ProN", system-ui, sans-serif';
    if (design === 'serif') return 'ui-serif, "New York", Georgia, serif';
    return 'inherit';
  }

  function renderText(a, ctx) {
    const n = h('span', 'sw-text');
    const s = textBase(null);
    Object.assign(n.style, s);
    const value = a.list.length ? a.list[0] : '';
    n.children = [t(fmt(value))];
    n.style.display = 'block';
    return n;
  }

  function renderTextValue(value, ctx) {
    const n = h('span', 'sw-text');
    Object.assign(n.style, textBase(null));
    n.children = [t(fmt(value))];
    n.style.display = 'block';
    return n;
  }

  function renderLabel(a, ctx) {
    const n = h('div', 'sw-label');
    n.style.display = 'flex';
    n.style.alignItems = 'center';
    n.style.gap = '7px';
    const iconName = a.systemImage || (a.list[1] && a.list[1].kind === 'enum' ? a.list[1].name : null);
    const textValue = a.list.length ? fmt(a.list[0]) : '';
    if (iconName) {
      const ic = h('span', 'sw-icon');
      ic.style.display = 'flex';
      ic.style.color = 'currentColor';
      ic.children = [html(V.icon(String(iconName), { size: 17 }))];
      n.children.push(ic);
    }
    const txt = h('span', 'sw-text');
    Object.assign(txt.style, textBase(null));
    txt.style.color = 'inherit';
    txt.children = [t(textValue)];
    n.children.push(txt);
    n.meta.labelText = textValue;
    n.meta.icon = iconName;
    return n;
  }

  function renderImage(a, ctx) {
    const n = h('span', 'sw-image');
    n.style.display = 'inline-flex';
    n.style.alignItems = 'center';
    n.style.justifyContent = 'center';
    n.style.fontSize = '17px';
    n.style.color = 'var(--label)';
    let sys = a.systemName;
    if (sys && sys.kind === 'enum') sys = sys.name;
    let named = a.list.length ? a.list[0] : null;
    if (sys) {
      n.children = [html(V.icon(String(sys), { size: '1.12em' }))];
      n.meta.icon = sys;
      n.meta.symbol = true;
    } else if (named) {
      const ph = h('div', 'sw-imgph');
      ph.style.width = '100%';
      ph.style.height = '100%';
      ph.style.minHeight = '80px';
      ph.style.borderRadius = '10px';
      ph.style.background = 'var(--fill)';
      ph.style.display = 'flex';
      ph.style.alignItems = 'center';
      ph.style.justifyContent = 'center';
      ph.style.color = 'var(--label-3)';
      ph.style.fontSize = '11px';
      ph.style.overflow = 'hidden';
      ph.children = [t(String(named))];
      n.children = [ph];
    } else {
      n.children = [html(V.icon('photo', { size: 17 }))];
    }
    return n;
  }

  function renderStack(dir, a, ctx) {
    const n = h('div', 'sw-stack sw-' + dir);
    n.style.display = 'flex';
    n.style.flexDirection = dir === 'vstack' ? 'column' : 'row';
    const spacing = a.spacing !== undefined ? numVal(a.spacing, 8) : 8;
    n.style.gap = spacing + 'px';
    const align = alignOf(a.alignment, dir === 'vstack' ? 'center' : 'center');
    if (dir === 'vstack') {
      n.style.alignItems = align === 'leading' ? 'flex-start' : align === 'trailing' ? 'flex-end' : 'center';
    } else {
      n.style.alignItems = align === 'top' ? 'flex-start' : align === 'bottom' ? 'flex-end' : align === 'firstTextBaseline' ? 'baseline' : 'center';
    }
    n.style.alignSelf = 'stretch';
    n.children = flatten(invokeClosure(a._closure, []));
    return n;
  }

  function renderZStack(a, ctx) {
    const n = h('div', 'sw-zstack');
    n.style.display = 'grid';
    n.style.alignSelf = 'stretch';
    n.style.flex = '1 1 auto';
    n.style.minHeight = '0';
    const al = alignOf(a.alignment, 'center');
    const map = {
      center: ['center', 'center'], top: ['start', 'center'], bottom: ['end', 'center'],
      leading: ['center', 'start'], trailing: ['center', 'end'],
      topLeading: ['start', 'start'], topTrailing: ['start', 'end'],
      bottomLeading: ['end', 'start'], bottomTrailing: ['end', 'end']
    };
    const pair = map[al] || map.center;
    const children = flatten(invokeClosure(a._closure, []));
    if (children.length && children[0].__gradient) {
      n.style.background = children[0].__gradient;
      n.style.minHeight = '80px';
      children.shift();
    }
    children.forEach(function (child) {
      const wrap = h('div', 'sw-zlayer');
      wrap.style.gridArea = '1 / 1';
      wrap.style.alignSelf = pair[0];
      wrap.style.justifySelf = pair[1];
      wrap.style.display = 'flex';
      wrap.style.flexDirection = 'column';
      if (pair[1] === 'start') wrap.style.alignItems = 'flex-start';
      else if (pair[1] === 'end') wrap.style.alignItems = 'flex-end';
      else wrap.style.alignItems = 'center';
      wrap.children = [child];
      n.children.push(wrap);
    });
    return n;
  }

  function renderScroll(a, ctx) {
    const axis = a.list[0] && a.list[0].kind === 'enum' ? a.list[0].name : 'vertical';
    const horizontal = axis === 'horizontal' || (a.axes && a.axes.name === 'horizontal');
    const outer = h('div', 'sw-scroll');
    outer.style.overflowX = horizontal ? 'auto' : 'hidden';
    outer.style.overflowY = horizontal ? 'hidden' : 'auto';
    outer.style.alignSelf = 'stretch';
    outer.style.flex = '1 1 auto';
    outer.style.minHeight = '0';
    outer.style.webkitOverflowScrolling = 'touch';
    const inner = h('div', 'sw-scroll-inner');
    inner.style.display = 'flex';
    inner.style.flexDirection = horizontal ? 'row' : 'column';
    inner.style.gap = '8px';
    inner.style.alignItems = 'stretch';
    if (horizontal) inner.style.width = 'max-content';
    inner.children = flatten(invokeClosure(a._closure, []));
    outer.children = [inner];
    return outer;
  }

  function renderGrid(a, ctx, dir) {
    const n = h('div', 'sw-grid');
    n.style.display = 'grid';
    n.style.alignSelf = 'stretch';
    const cols = a.columns ? a.columns : a.rows;
    const items = Array.isArray(cols) ? cols : [];
    const gap = a.spacing !== undefined ? numVal(a.spacing, 8) : 8;
    n.style.gap = gap + 'px';
    const template = items.map(function (it) {
      if (!it) return '1fr';
      if (it.kind === 'griditem') {
        if (it.type === 'adaptive') return 'repeat(auto-fill, minmax(' + it.min + 'px, 1fr))';
        if (it.type === 'fixed') return (it.size || it.min) + 'px';
        return '1fr';
      }
      if (typeof it === 'number') return it + 'px';
      return '1fr';
    });
    if (dir === 'v') n.style.gridTemplateColumns = template.join(' ') || '1fr 1fr';
    else n.style.gridTemplateRows = template.join(' ') || 'auto';
    n.children = flatten(invokeClosure(a._closure, []));
    return n;
  }

  function renderList(a, ctx, isForm) {
    const n = h('div', 'sw-list' + (isForm ? ' sw-form' : ''));
    n.style.display = 'flex';
    n.style.flexDirection = 'column';
    n.style.flex = '1 1 auto';
    n.style.minHeight = '0';
    n.style.alignSelf = 'stretch';
    n.style.overflowY = 'auto';
    n.style.overflowX = 'hidden';
    n.style.webkitOverflowScrolling = 'touch';
    n.style.padding = '0 16px';
    n.style.paddingBottom = '16px';
    let children = [];
    if (a._closure) {
      children = flatten(invokeClosure(a._closure, []));
    }
    n.children = children.map(function (child) {
      if (child.cls && child.cls.indexOf('sw-section') >= 0) return child;
      return wrapRow(child);
    });
    return n;
  }

  function renderSection(a, ctx) {
    const n = h('div', 'sw-section');
    n.style.display = 'flex';
    n.style.flexDirection = 'column';
    n.style.alignSelf = 'stretch';
    const headerClosure = a.header;
    let header = null;
    if (a.list.length && typeof a.list[0] === 'string') header = a.list[0];
    else if (headerClosure && headerClosure.kind === 'view') header = headerClosure;
    if (header) {
      const hd = h('div', 'sw-section-header');
      hd.style.fontSize = '13px';
      hd.style.lineHeight = '18px';
      hd.style.fontWeight = '600';
      hd.style.color = 'var(--label-2)';
      hd.style.textTransform = 'uppercase';
      hd.style.letterSpacing = '0.04em';
      hd.style.padding = '6px 2px 4px';
      if (typeof header === 'string') hd.children = [t(header)];
      else hd.children = [renderView(header, ctx)];
      n.children.push(hd);
    }
    const rows = flatten(invokeClosure(a._closure, [])).map(function (child) {
      if (child.cls && child.cls.indexOf('sw-section') >= 0) return child;
      return wrapRow(child);
    });
    n.children.push.apply(n.children, rows);
    return n;
  }

  function wrapRow(child) {
    const row = h('div', 'sw-row');
    row.children = [child];
    return row;
  }

  function renderButton(a, ctx) {
    const n = h('button', 'sw-btn');
    n.tag = 'button';
    n.attrs.type = 'button';
    n.style.display = 'inline-flex';
    n.style.alignItems = 'center';
    n.style.justifyContent = 'center';
    n.style.gap = '6px';
    n.style.border = '0';
    n.style.background = 'transparent';
    n.style.font = 'inherit';
    n.style.fontSize = '17px';
    n.style.fontWeight = '400';
    n.style.color = 'var(--tint)';
    n.style.padding = '0';
    n.style.minHeight = '34px';
    n.style.cursor = 'pointer';
    n.style.alignSelf = 'center';
    let label = null;
    if (a.list.length && (typeof a.list[0] === 'string' || typeof a.list[0] === 'number')) {
      const sp = h('span', 'sw-text');
      Object.assign(sp.style, textBase(null));
      sp.style.color = 'inherit';
      sp.style.fontWeight = 'inherit';
      sp.children = [t(fmt(a.list[0]))];
      label = sp;
    } else if (a.label) {
      if (a.label.kind === 'view' || a.label.kind === 'shape') label = renderView(a.label, ctx);
      else if (a.label.kind === 'closure') { const arr = invokeClosure(a.label, []); label = arr.length ? arr[0] : null; }
    } else if (a._closure && a._closures.length > 1) {
      const cl = a._closures[0].value;
      const arr = invokeClosure(cl, []);
      label = arr.length ? arr[0] : null;
    }
    const action = (a._closures.length ? a._closures[a._closures.length - 1].value : null);
    if (label && !(a.list.length && typeof a.list[0] === 'string')) n.children = [label];
    else if (label) n.children = [label];
    if (action) {
      n.handlers.click = function () {
        runClosure(action);
        ctx.rt.invalidate();
      };
    }
    n.meta.isButton = true;
    return n;
  }

  function renderTextField(a, ctx, secure) {
    const n = h('div', 'sw-field');
    n.style.display = 'flex';
    n.style.flexDirection = 'column';
    n.style.alignSelf = 'stretch';
    n.style.gap = '4px';
    const input = h('input', 'sw-input');
    input.tag = 'input';
    input.attrs.type = secure ? 'password' : 'text';
    const placeholder = a.list.length && typeof a.list[0] === 'string' ? a.list[0] : '';
    input.attrs.placeholder = placeholder;
    input.attrs.spellcheck = 'false';
    const binding = a.text || a.list[1] || a.list[0];
    if (binding && binding.kind === 'binding') {
      input.attrs.value = fmt(binding.get()) || '';
      input.handlers.input = function (ev) {
        binding.set(ev.target.value);
      };
    } else {
      input.attrs.value = '';
    }
    input.style.width = '100%';
    input.style.boxSizing = 'border-box';
    input.style.padding = '9px 12px';
    input.style.borderRadius = '10px';
    input.style.border = '1px solid var(--sep)';
    input.style.background = 'var(--card)';
    input.style.color = 'var(--label)';
    input.style.font = 'inherit';
    input.style.fontSize = '17px';
    input.style.outline = 'none';
    n.children = [input];
    n.meta.field = true;
    return n;
  }

  function renderToggle(a, ctx) {
    const n = h('div', 'sw-toggle');
    n.style.display = 'flex';
    n.style.alignItems = 'center';
    n.style.justifyContent = 'space-between';
    n.style.gap = '12px';
    n.style.alignSelf = 'stretch';
    n.style.minHeight = '32px';
    const label = a.list[0];
    if (label && label.kind === 'closure') {
      const arr = invokeClosure(label, []);
      if (arr[0]) n.children.push(arr[0]);
    } else if (label !== undefined && label !== '' && typeof label !== 'boolean') {
      const sp = h('span', 'sw-text');
      Object.assign(sp.style, textBase(null));
      sp.children = [t(fmt(label))];
      n.children.push(sp);
    }
    const binding = a.isOn || a.list[1];
    let on = binding && binding.kind === 'binding' ? !!binding.get() : !!(binding || a.list[0]);
    const sw = h('button', 'sw-switch');
    sw.tag = 'button';
    sw.attrs.type = 'button';
    sw.attrs.role = 'switch';
    sw.attrs['aria-checked'] = on ? 'true' : 'false';
    sw.style.position = 'relative';
    sw.style.width = '51px';
    sw.style.height = '31px';
    sw.style.borderRadius = '999px';
    sw.style.border = '0';
    sw.style.flex = 'none';
    sw.style.cursor = 'pointer';
    sw.style.background = on ? 'var(--tint)' : 'var(--fill-strong)';
    sw.style.transition = 'background-color .2s ease';
    sw.style.padding = '0';
    const knob = h('span', 'sw-knob');
    knob.style.position = 'absolute';
    knob.style.top = '2px';
    knob.style.left = on ? '22px' : '2px';
    knob.style.width = '27px';
    knob.style.height = '27px';
    knob.style.borderRadius = '50%';
    knob.style.background = '#fff';
    knob.style.boxShadow = '0 1px 3px rgba(0,0,0,.25)';
    knob.style.transition = 'left .2s cubic-bezier(.4,0,.2,1)';
    sw.children = [knob];
    sw.handlers.click = function () {
      if (binding && binding.kind === 'binding') {
        binding.set(!binding.get());
      } else {
        on = !on;
        ctx.rt.invalidate();
      }
    };
    n.children.push(sw);
    n.meta.toggle = true;
    return n;
  }

  function renderSlider(a, ctx) {
    const n = h('div', 'sw-slider');
    n.style.display = 'flex';
    n.style.alignItems = 'center';
    n.style.gap = '10px';
    n.style.alignSelf = 'stretch';
    const binding = a.value || a.list[0];
    let value = binding && binding.kind === 'binding' ? binding.get() : binding || 0;
    const range = a['in'] || a.range || a.list[1];
    let min = 0, max = 1;
    if (range && range.kind === 'range') { min = range.from; max = range.to; }
    const step = a.step !== undefined ? numVal(a.step, 1) : 'any';
    const input = h('input', 'sw-rangeinput');
    input.tag = 'input';
    input.attrs.type = 'range';
    input.attrs.min = String(min);
    input.attrs.max = String(max);
    if (step !== 'any') input.attrs.step = String(step);
    input.attrs.value = String(numVal(value, 0));
    input.style.width = '100%';
    input.style.flex = '1';
    input.style.accentColor = 'var(--tint)';
    input.handlers.input = function (ev) {
      const v = parseFloat(ev.target.value);
      if (binding && binding.kind === 'binding') binding.set(v);
      ctx.rt.invalidate();
    };
    n.children = [input];
    n.meta.slider = true;
    return n;
  }

  function renderProgress(a, ctx) {
    const value = a.value;
    if (value === undefined && !a.list.length) {
      const n = h('div', 'sw-spinner');
      n.style.width = '20px';
      n.style.height = '20px';
      n.style.border = '2.5px solid var(--fill-strong)';
      n.style.borderTopColor = 'var(--tint)';
      n.style.borderRadius = '50%';
      n.style.animation = 'sw-spin .9s linear infinite';
      n.style.alignSelf = 'center';
      return n;
    }
    const total = numVal(a.total, 1) || 1;
    const raw = value && value.kind === 'binding' ? value.get() : value;
    const pct = Math.max(0, Math.min(1, numVal(raw, 0) / total));
    const outer = h('div', 'sw-progress');
    outer.style.height = '6px';
    outer.style.borderRadius = '999px';
    outer.style.background = 'var(--fill)';
    outer.style.overflow = 'hidden';
    outer.style.alignSelf = 'stretch';
    outer.style.width = '100%';
    const fill = h('div', 'sw-progress-fill');
    fill.style.width = Math.round(pct * 100) + '%';
    fill.style.height = '100%';
    fill.style.borderRadius = '999px';
    fill.style.background = 'var(--tint)';
    fill.style.transition = 'width .25s ease';
    outer.children = [fill];
    return outer;
  }

  function renderShape(shape, ctx) {
    const n = h('div', 'sw-shape');
    n.style.background = 'var(--fill)';
    n.style.alignSelf = 'center';
    n.style.flex = 'none';
    if (shape.shape === 'circle') n.style.borderRadius = '50%';
    else if (shape.shape === 'capsule') n.style.borderRadius = '999px';
    else if (shape.shape === 'rounded') n.style.borderRadius = (shape.radius || 12) + 'px';
    else if (shape.shape === 'ellipse') n.style.borderRadius = '50%';
    if (shape.fill) {
      const css = colorCss(shape.fill);
      if (css) n.style.background = css;
    }
    if (shape.stroke) {
      n.style.background = 'transparent';
      n.style.border = (shape.strokeWidth || 1.5) + 'px solid ' + (colorCss(shape.stroke) || 'var(--label)');
    }
    if (shape.shape === 'circle' && !n.style.width) { n.style.width = '80px'; n.style.height = '80px'; }
    if (shape.shape === 'rounded' && !n.style.width) { n.style.minHeight = '40px'; n.style.width = '100%'; }
    if (shape.shape === 'rect' && !n.style.width) { n.style.minHeight = '40px'; n.style.width = '100%'; }
    const grad = shape.fill && shape.fill.kind === 'gradient' ? shape.fill.css : null;
    if (grad) n.style.background = grad;
    return n;
  }

  /* ---------------- navigation ---------------- */

  function navKey(ctx) {
    return 'nav:' + ctx.scope.path;
  }

  function renderNavigation(a, ctx, v) {
    const key = navKey(ctx) + ':' + (v.line || 0);
    const innerCtx = Object.assign({}, ctx, { navKey: key });
    const stack = ctx.rt.nav.get(key) || [];
    stack.forEach(function (entry) { renderDestination(entry, innerCtx); });
    const rootNodes = flatten(invokeClosure(a._closure, [], { navKey: key }));
    const wrap = h('div', 'sw-nav');
    wrap.style.display = 'flex';
    wrap.style.flexDirection = 'column';
    wrap.style.flex = '1 1 auto';
    wrap.style.minHeight = '0';
    wrap.style.alignSelf = 'stretch';
    wrap.style.background = 'var(--bg)';

    let contentNodes;
    let title = null;
    let pushed = false;
    if (stack.length) {
      pushed = true;
      const top = stack[stack.length - 1];
      contentNodes = top.nodes || [];
    } else {
      contentNodes = rootNodes;
    }

    const content = h('div', 'sw-nav-content');
    content.style.display = 'flex';
    content.style.flexDirection = 'column';
    content.style.flex = '1 1 auto';
    content.style.minHeight = '0';
    content.style.overflowY = 'auto';
    content.style.overflowX = 'hidden';
    content.style.padding = '12px 16px 20px';
    content.style.gap = '10px';
    content.style.alignItems = 'stretch';
    content.children = contentNodes;

    for (let i = 0; i < contentNodes.length; i++) {
      const meta = contentNodes[i] && contentNodes[i].meta;
      if (meta && meta.navTitle) title = meta.navTitle;
    }
    if (title === null) {
      const t2 = a.title || a.list[0];
      if (typeof t2 === 'string') title = t2;
    }

    const bar = h('div', 'sw-navbar');
    bar.style.display = 'flex';
    bar.style.alignItems = 'center';
    bar.style.gap = '8px';
    bar.style.padding = '0 8px';
    bar.style.height = '46px';
    bar.style.flex = 'none';
    bar.style.background = 'var(--bar)';
    bar.style.backdropFilter = 'blur(18px)';
    bar.style.borderBottom = '0.5px solid var(--sep)';
    bar.style.position = 'relative';

    if (pushed) {
      const back = h('button', 'sw-navback');
      back.tag = 'button';
      back.attrs.type = 'button';
      back.style.display = 'inline-flex';
      back.style.alignItems = 'center';
      back.style.gap = '2px';
      back.style.border = '0';
      back.style.background = 'transparent';
      back.style.color = 'var(--tint)';
      back.style.font = 'inherit';
      back.style.fontSize = '17px';
      back.style.cursor = 'pointer';
      back.style.padding = '6px 4px';
      back.children = [html(V.icon('chevron.left', { size: 19 })), t('Zurück')];
      back.handlers.click = function () {
        stack.pop();
        ctx.rt.invalidate();
      };
      bar.children.push(back);
    }
    if (pushed && title) {
      const titleEl = h('div', 'sw-navtitle');
      titleEl.style.position = 'absolute';
      titleEl.style.left = '0';
      titleEl.style.right = '0';
      titleEl.style.textAlign = 'center';
      titleEl.style.pointerEvents = 'none';
      titleEl.style.fontSize = '17px';
      titleEl.style.fontWeight = '600';
      titleEl.style.color = 'var(--label)';
      titleEl.style.whiteSpace = 'nowrap';
      titleEl.style.overflow = 'hidden';
      titleEl.style.textOverflow = 'ellipsis';
      titleEl.style.padding = '0 70px';
      titleEl.children = [t(title)];
      bar.children.push(titleEl);
    }

    if (!pushed && title) {
      content.children = [].concat([makeLargeTitle(title)], contentNodes);
    }

    wrap.children = pushed ? [bar, content] : [content];
    return wrap;
  }

  function makeLargeTitle(title) {
    const n = h('div', 'sw-largetitle');
    n.style.fontSize = '34px';
    n.style.lineHeight = '41px';
    n.style.fontWeight = '700';
    n.style.letterSpacing = '-0.4px';
    n.style.color = 'var(--label)';
    n.style.padding = '4px 0 2px';
    n.children = [t(title || '')];
    return n;
  }

  function renderNavLink(a, ctx) {
    const n = h('button', 'sw-navlink');
    n.tag = 'button';
    n.attrs.type = 'button';
    n.style.display = 'flex';
    n.style.alignItems = 'center';
    n.style.justifyContent = 'space-between';
    n.style.gap = '10px';
    n.style.width = '100%';
    n.style.border = '0';
    n.style.background = 'transparent';
    n.style.color = 'var(--label)';
    n.style.font = 'inherit';
    n.style.fontSize = '17px';
    n.style.cursor = 'pointer';
    n.style.padding = '8px 2px';
    n.style.textAlign = 'left';
    let labelNode = null;
    if (a.list.length && typeof a.list[0] === 'string') {
      const sp = h('span', 'sw-text');
      Object.assign(sp.style, textBase(null));
      sp.style.color = 'var(--label)';
      sp.children = [t(a.list[0])];
      labelNode = sp;
    } else if (a.label && a.label.kind === 'closure') {
      const arr = invokeClosure(a.label, []);
      labelNode = arr[0] || null;
    } else if (a.label && a.label.kind === 'view') {
      labelNode = renderView(a.label, ctx);
    }
    if (labelNode) n.children.push(labelNode);
    const chevron = h('span', 'sw-chev');
    chevron.style.color = 'var(--label-3)';
    chevron.style.display = 'flex';
    chevron.children = [html(V.icon('chevron.right', { size: 15 }))];
    n.children.push(chevron);

    let destClosure = null;
    let destView = null;
    if (a.destination) {
      if (a.destination.kind === 'closure') destClosure = a.destination;
      else destView = a.destination;
    } else {
      const closures = a._closures;
      if (closures.length) {
        const last = closures[closures.length - 1].value;
        if (last && last.kind === 'closure') destClosure = last;
        else if (last && (last.kind === 'view' || last.kind === 'shape')) destView = last;
      }
    }
    n.handlers.click = function () {
      const key = ctx.navKey || ('nav:' + ctx.scope.path + ':0');
      const stack = ctx.rt.nav.get(key) || [];
      stack.push({ nodes: [], view: destView, closure: destClosure, ctx: ctx });
      ctx.rt.nav.set(key, stack);
      ctx.rt.invalidate();
    };
    return n;
  }

  function renderTabView(a, ctx) {
    const key = 'tab:' + ctx.scope.path;
    const selected = ctx.rt.tabs.get(key) || 0;
    const children = flatten(invokeClosure(a._closure, []));
    const wrap = h('div', 'sw-tabview');
    wrap.style.display = 'flex';
    wrap.style.flexDirection = 'column';
    wrap.style.flex = '1 1 auto';
    wrap.style.minHeight = '0';
    wrap.style.alignSelf = 'stretch';
    wrap.style.background = 'var(--bg)';

    const body = h('div', 'sw-tabbody');
    body.style.flex = '1 1 auto';
    body.style.minHeight = '0';
    body.style.overflowY = 'auto';
    body.style.overflowX = 'hidden';
    body.style.display = 'flex';
    body.style.flexDirection = 'column';
    body.style.alignItems = 'stretch';
    body.style.gap = '10px';
    body.style.padding = '14px 16px 20px';

    const tabs = [];
    children.forEach(function (child, index) {
      const meta = child.meta && child.meta.tab;
      if (meta) tabs.push({ meta: meta, node: child, index: index });
      if (index === selected) body.children.push(child);
    });
    if (!body.children.length && children.length) body.children = [children[Math.min(selected, children.length - 1)]];

    const bar = h('div', 'sw-tabbar');
    bar.style.display = 'flex';
    bar.style.flex = 'none';
    bar.style.background = 'var(--bar)';
    bar.style.backdropFilter = 'blur(18px)';
    bar.style.borderTop = '0.5px solid var(--sep)';
    bar.style.padding = '6px 0 0';
    const items = tabs.length ? tabs : children.map(function (c, i) { return { meta: { title: 'Tab ' + (i + 1), icon: 'circle' }, node: c, index: i }; });
    items.forEach(function (item, i) {
      const b = h('button', 'sw-tabitem');
      b.tag = 'button';
      b.attrs.type = 'button';
      b.style.flex = '1';
      b.style.display = 'flex';
      b.style.flexDirection = 'column';
      b.style.alignItems = 'center';
      b.style.gap = '2px';
      b.style.border = '0';
      b.style.background = 'transparent';
      b.style.cursor = 'pointer';
      b.style.padding = '4px 0 6px';
      b.style.minHeight = '48px';
      b.style.color = i === selected ? 'var(--tint)' : 'var(--label-3)';
      const ic = h('span', 'sw-icon');
      ic.style.display = 'flex';
      ic.children = [html(V.icon(item.meta.icon || 'circle', { size: 23 }))];
      const lb = h('span', 'sw-tablabel');
      lb.style.fontSize = '10px';
      lb.style.fontWeight = '500';
      lb.style.lineHeight = '12px';
      lb.children = [t(item.meta.title || '')];
      b.children = [ic, lb];
      b.handlers.click = function () {
        ctx.rt.tabs.set(key, i);
        ctx.rt.invalidate();
      };
      bar.children.push(b);
    });

    wrap.children = [body, bar];
    return wrap;
  }

  /* ---------------- modifiers ---------------- */

  function applyModifier(node, mod, ctx, viewValue) {
    const name = mod.name;
    const a = mod.args || { list: [] };
    const first = a.list[0];
    switch (name) {
      case 'padding': {
        let top = 16, right = 16, bottom = 16, left = 16;
        if (a.list.length === 0) { /* default */ }
        else if (typeof first === 'number') { top = right = bottom = left = first; }
        else if (first && first.kind === 'insets') {
          top = first.top; right = first.trailing; bottom = first.bottom; left = first.leading;
        } else if (first && first.kind === 'enum') {
          const amount = a.list.length > 1 ? numVal(a.list[1], 16) : 16;
          applyEdge(node, first.name, amount);
          return node;
        } else if (first === undefined || first === null) {
          top = right = bottom = left = 16;
        }
        if (a.list.length === 2 && first && first.kind === 'enum') { /* handled */ }
        addPadding(node, top, right, bottom, left);
        return node;
      }
      case 'frame': {
        const w = a.width !== undefined ? numVal(a.width, null) : null;
        const hgt = a.height !== undefined ? numVal(a.height, null) : null;
        if (w !== null) node.style.width = w + 'px';
        if (hgt !== null) node.style.height = hgt + 'px';
        if (a.minWidth !== undefined) node.style.minWidth = numVal(a.minWidth, 0) + 'px';
        if (a.minHeight !== undefined) node.style.minHeight = numVal(a.minHeight, 0) + 'px';
        if (a.maxWidth !== undefined) {
          if (a.maxWidth === 'infinity' || a.maxWidth === Infinity || (a.maxWidth && a.maxWidth.kind === 'enum' && a.maxWidth.name === 'infinity')) {
            node.style.width = '100%';
            node.style.alignSelf = 'stretch';
          } else node.style.maxWidth = numVal(a.maxWidth, 0) + 'px';
        }
        if (a.maxHeight !== undefined) {
          if (a.maxHeight === 'infinity' || a.maxHeight === Infinity) {
            node.style.height = '100%';
            node.style.flex = node.style.flex || '1 1 auto';
          } else node.style.maxHeight = numVal(a.maxHeight, 0) + 'px';
        }
        if (a.alignment) {
          const al = alignOf(a.alignment, 'center');
          node.style.alignSelf = al === 'leading' || al === 'topLeading' ? 'flex-start' : al === 'trailing' || al === 'bottomTrailing' ? 'flex-end' : 'center';
        }
        return node;
      }
      case 'background': {
        let value = a.list[0];
        if (a.ignoresSafeArea !== undefined && value === undefined) value = a.list[1];
        const css = colorCss(value);
        if (css) { node.style.background = css; return node; }
        if (value && value.kind === 'material') {
          node.style.background = value.css;
          node.style.backdropFilter = 'blur(18px) saturate(1.4)';
          return node;
        }
        const closure = a._closure;
        const viewArg = first && first.kind === 'view' ? first : null;
        if (closure || viewArg) {
          const bgNodes = viewArg ? [renderView(viewArg, ctx)] : invokeClosure(closure, []);
          const wrap = h('div', 'sw-bgwrap');
          wrap.style.position = 'relative';
          wrap.style.display = 'flex';
          wrap.style.flexDirection = 'column';
          wrap.style.alignSelf = 'stretch';
          const layer = h('div', 'sw-bglayer');
          layer.style.position = 'absolute';
          layer.style.inset = '0';
          layer.style.display = 'flex';
          layer.style.flexDirection = 'column';
          layer.style.alignItems = 'stretch';
          layer.style.pointerEvents = 'none';
          layer.children = bgNodes;
          node.style.position = 'relative';
          wrap.children = [layer, node];
          return wrap;
        }
        return node;
      }
      case 'foregroundStyle':
      case 'foregroundColor': {
        const css = colorCss(first);
        if (css) {
          node.style.color = css;
          if (node.cls && (node.cls.indexOf('sw-shape') >= 0)) node.style.background = css;
          if (node.meta && node.meta.symbol) node.style.color = css;
        }
        return node;
      }
      case 'font': {
        const f = asFont(first);
        if (f) {
          node.style.fontSize = f.size + 'px';
          node.style.lineHeight = (f.lineHeight || Math.round(f.size * 1.29)) + 'px';
          node.style.fontWeight = String(f.weight || 400);
          node.style.fontFamily = fontFamilyFor(f.design);
          if (node.cls && node.cls.indexOf('sw-image') >= 0) node.style.fontSize = f.size + 'px';
        }
        return node;
      }
      case 'fontWeight': {
        const w = asWeight(first);
        if (w) node.style.fontWeight = String(w);
        return node;
      }
      case 'bold': node.style.fontWeight = '700'; return node;
      case 'italic': node.style.fontStyle = 'italic'; return node;
      case 'monospaced': node.style.fontFamily = fontFamilyFor('monospaced'); return node;
      case 'underline': node.style.textDecoration = 'underline'; return node;
      case 'strikethrough': node.style.textDecoration = 'line-through'; return node;
      case 'tracking': node.style.letterSpacing = numVal(first, 0) + 'px'; return node;
      case 'lineLimit': {
        const n = numVal(first, 1);
        node.style.display = '-webkit-box';
        node.style.webkitLineClamp = String(n);
        node.style.webkitBoxOrient = 'vertical';
        node.style.overflow = 'hidden';
        return node;
      }
      case 'multilineTextAlignment': {
        const al = alignOf(first, 'leading');
        node.style.textAlign = al === 'center' ? 'center' : al === 'trailing' ? 'right' : 'left';
        return node;
      }
      case 'cornerRadius': {
        node.style.borderRadius = numVal(first, 8) + 'px';
        node.style.overflow = 'hidden';
        return node;
      }
      case 'fill': {
        const css = colorCss(first);
        if (css) node.style.background = css;
        else if (first && first.kind === 'view' && first.args && first.args.gradient) node.style.background = first.args.gradient.css;
        return node;
      }
      case 'stroke': {
        node.style.background = 'transparent';
        node.style.border = numVal(a.lineWidth, 1.5) + 'px solid ' + (colorCss(first) || 'var(--label)');
        return node;
      }
      case 'clipShape': {
        if (first && first.kind === 'shape') {
          node.style.borderRadius = first.shape === 'circle' ? '50%' : first.shape === 'capsule' ? '999px' : (first.radius || 10) + 'px';
          node.style.overflow = 'hidden';
        } else if (first && first.kind === 'enum') {
          const r = first.name === 'circle' ? '50%' : first.name === 'capsule' ? '999px' : '10px';
          node.style.borderRadius = r;
          node.style.overflow = 'hidden';
        }
        return node;
      }
      case 'clipped': node.style.overflow = 'hidden'; return node;
      case 'overlay': {
        const overlayClosure = a._closure;
        const overlayView = first && first.kind === 'view' ? first : null;
        if (!overlayClosure && overlayView) {
          const wrap = h('div', 'sw-overlaywrap');
          wrap.style.position = 'relative';
          wrap.style.display = 'inline-flex';
          wrap.style.flexDirection = 'column';
          wrap.style.alignSelf = 'stretch';
          const layer = h('div', 'sw-overlaylayer');
          layer.style.position = 'absolute';
          layer.style.inset = '0';
          layer.style.display = 'flex';
          layer.style.alignItems = 'center';
          layer.style.justifyContent = 'center';
          layer.style.pointerEvents = 'none';
          layer.children = [renderView(overlayView, ctx)];
          node.style.position = 'relative';
          wrap.children = [node, layer];
          return wrap;
        }
        if (!overlayClosure) {
          const css = colorCss(first);
          if (css) {
            const wrap = h('div', 'sw-overlaywrap');
            wrap.style.position = 'relative';
            wrap.style.display = 'inline-flex';
            wrap.style.alignSelf = 'stretch';
            const layer = h('div', 'sw-overlaylayer');
            layer.style.position = 'absolute';
            layer.style.inset = '0';
            layer.style.background = css;
            layer.style.borderRadius = 'inherit';
            layer.style.pointerEvents = 'none';
            node.style.position = 'relative';
            wrap.children = [node, layer];
            return wrap;
          }
          return node;
        }
        const nodesO = invokeClosure(overlayClosure, []);
        const wrap = h('div', 'sw-overlaywrap');
        wrap.style.position = 'relative';
        wrap.style.display = 'inline-flex';
        wrap.style.flexDirection = 'column';
        wrap.style.alignSelf = 'stretch';
        const layer = h('div', 'sw-overlaylayer');
        layer.style.position = 'absolute';
        layer.style.inset = '0';
        layer.style.display = 'flex';
        layer.style.flexDirection = 'column';
        layer.style.alignItems = 'center';
        layer.style.justifyContent = 'center';
        layer.style.pointerEvents = 'none';
        layer.children = nodesO;
        node.style.position = 'relative';
        wrap.children = [node, layer];
        return wrap;
      }
      case 'opacity': node.style.opacity = String(numVal(first, 1)); return node;
      case 'shadow': {
        const radius = numVal(a.radius, 4);
        const x = numVal(a.x, 0);
        const y = numVal(a.y, 2);
        const color = colorCss(a.color) || 'rgba(0,0,0,0.18)';
        node.style.boxShadow = x + 'px ' + y + 'px ' + radius + 'px ' + color;
        return node;
      }
      case 'offset': {
        const x = numVal(a.x, 0);
        const y = numVal(a.y, 0);
        node.style.transform = 'translate(' + x + 'px,' + y + 'px)';
        node.style.zIndex = '1';
        return node;
      }
      case 'scaleEffect': {
        const s = typeof first === 'number' ? first : numVal(a.x, 1);
        node.style.transform = (node.style.transform || '') + ' scale(' + s + ')';
        return node;
      }
      case 'rotationEffect': {
        let deg = 0;
        if (first && first.kind === 'angle') deg = first.degrees;
        else if (typeof first === 'number') deg = first;
        else if (a.angle && a.angle.kind === 'angle') deg = a.angle.degrees;
        node.style.transform = (node.style.transform || '') + ' rotate(' + deg + 'deg)';
        return node;
      }
      case 'spacing': return node;
      case 'tint':
      case 'accentColor': {
        const css = colorCss(first);
        if (css) {
          node.style.setProperty('--tint', css);
          if (node.meta && node.meta.isButton) node.style.color = css;
        }
        return node;
      }
      case 'buttonStyle': {
        const style = first && first.kind === 'enum' ? first.name : 'plain';
        node.meta.buttonStyle = style;
        if (style === 'borderedProminent') {
          node.style.background = 'var(--tint)';
          node.style.color = '#fff';
          node.style.padding = '8px 18px';
          node.style.borderRadius = '10px';
          node.style.fontWeight = '600';
          node.style.minHeight = '38px';
        } else if (style === 'bordered') {
          node.style.background = 'var(--fill)';
          node.style.padding = '8px 18px';
          node.style.borderRadius = '10px';
          node.style.minHeight = '38px';
        } else if (style === 'plain') {
          node.style.background = 'transparent';
        } else if (style === 'borderless') {
          node.style.background = 'transparent';
        }
        return node;
      }
      case 'controlSize': {
        if (first && first.name === 'small') node.style.fontSize = '14px';
        if (first && first.name === 'large') node.style.fontSize = '19px';
        return node;
      }
      case 'textFieldStyle': {
        if (first && (first.name === 'roundedBorder' || first.name === 'plain')) {
          const input = node.children && node.children[0];
          if (input && input.style) {
            if (first.name === 'plain') {
              input.style.background = 'transparent';
              input.style.border = '0';
              input.style.padding = '4px 0';
            }
          }
        }
        return node;
      }
      case 'keyboardType': {
        if (first && first.name === 'numberPad' && node.children && node.children[0]) node.children[0].attrs.inputmode = 'numeric';
        return node;
      }
      case 'listStyle': return node;
      case 'navigationTitle': {
        node.meta.navTitle = fmt(first);
        return node;
      }
      case 'navigationBarTitleDisplayMode': return node;
      case 'tabItem': {
        const closure = a._closure;
        let title = '';
        let icon = 'circle';
        if (closure) {
          const arr = invokeClosure(closure, []);
          const firstNode = arr[0];
          if (firstNode) {
            if (firstNode.meta && firstNode.meta.labelText) title = firstNode.meta.labelText;
            if (firstNode.meta && firstNode.meta.icon) icon = firstNode.meta.icon;
            if (!title) title = firstNode.__text || '';
          }
        }
        node.meta.tab = { title: title, icon: icon };
        return node;
      }
      case 'safeAreaInset':
      case 'safeAreaPadding':
      case 'toolbar':
      case 'toolbarBackground':
      case 'navigationDestination':
      case 'onAppear':
      case 'onTapGesture': {
        if (name === 'onTapGesture' && a._closure) {
          node.handlers.click = function () { runClosure(a._closure); ctx.rt.invalidate(); };
          node.style.cursor = 'pointer';
        }
        return node;
      }
      case 'disabled': {
        if (first === true) {
          node.style.opacity = '0.45';
          if (node.handlers) node.handlers.click = null;
        }
        return node;
      }
      case 'blur': node.style.filter = 'blur(' + numVal(a.radius, first || 0) + 'px)'; return node;
      case 'border': {
        node.style.border = (numVal(a.width, 1)) + 'px solid ' + (colorCss(first) || 'var(--label)');
        return node;
      }
      case 'aspectRatio': {
        const r = numVal(a.aspectRatio, numVal(first, 1));
        node.style.aspectRatio = String(r);
        return node;
      }
      case 'imageScale': return node;
      case 'symbolRenderingMode': return node;
      case 'symbolVariant': return node;
      case 'resizable':
      case 'scaledToFit':
      case 'scaledToFill': return node;
      case 'contentShape': return node;
      case 'id': return node;
      case 'tag': node.meta.tag = first; return node;
      case 'environment': return node;
      case 'preferredColorScheme': node.meta.colorScheme = first && first.name; return node;
      case 'textCase': return node;
      case 'truncationMode': return node;
      case 'minimumScaleFactor': return node;
      case 'fixedSize': return node;
      case 'layoutPriority': return node;
      case 'zIndex': node.style.zIndex = String(numVal(first, 0)); return node;
      case 'rotation3DEffect': return node;
      case 'animation': node.style.transition = 'all .28s cubic-bezier(.32,.72,0,1)'; return node;
      case 'transition': return node;
      case 'ignoresSafeArea': return node;
      case 'coordinateSpace':
      case 'gesture':
      case 'simultaneousGesture':
      case 'highPriorityGesture': return node;
      case 'onChange':
      case 'onSubmit':
      case 'onDisappear': return node;
      case 'task': return node;
      case 'help': return node;
      case 'accessibilityLabel': node.attrs['aria-label'] = fmt(first); return node;
      case 'hidden': return node;
      case 'mask': return node;
      case 'drawingGroup': return node;
      case 'colorMultiply': return node;
      default:
        ctx.rt.warnings.push('Modifier ".' + name + '" wird nicht unterstützt und wurde ignoriert.');
        return node;
    }
  }

  function applyEdge(node, edge, amount) {
    if (edge === 'horizontal') {
      addPadding(node, 0, amount, 0, amount);
    } else if (edge === 'vertical') {
      addPadding(node, amount, 0, amount, 0);
    } else if (edge === 'top') {
      addPadding(node, amount, 0, 0, 0);
    } else if (edge === 'bottom') {
      addPadding(node, 0, 0, amount, 0);
    } else if (edge === 'leading') {
      addPadding(node, 0, 0, 0, amount);
    } else if (edge === 'trailing') {
      addPadding(node, 0, amount, 0, 0);
    } else if (edge === 'all') {
      addPadding(node, amount, amount, amount, amount);
    }
  }

  function addPadding(node, top, right, bottom, left) {
    const cur = node.__pad || { top: 0, right: 0, bottom: 0, left: 0 };
    cur.top += top; cur.right += right; cur.bottom += bottom; cur.left += left;
    node.__pad = cur;
    node.style.paddingTop = cur.top + 'px';
    node.style.paddingRight = cur.right + 'px';
    node.style.paddingBottom = cur.bottom + 'px';
    node.style.paddingLeft = cur.left + 'px';
    node.style.boxSizing = 'border-box';
  }

  /* ---------------- program ---------------- */

  function pickMain(program) {
    let main = null;
    for (let i = 0; i < program.decls.length; i++) {
      const d = program.decls[i];
      if (d.kind === 'struct' && d.body) {
        if (!main) main = d;
        if (d.name === 'ContentView') return d;
        main = d;
      }
    }
    return main;
  }

  function prepareProgram(ast) {
    const program = {
      structs: new Map(),
      decls: ast.decls,
      topLevel: new Map(),
      diags: ast.diags || []
    };
    ast.decls.forEach(function (d) {
      if (d.kind === 'struct') program.structs.set(d.name, d);
      else if (d.kind === 'toplevel' && d.name) program.topLevel.set(d.name, d);
    });
    return program;
  }

  /* resolve navigation destinations lazily during render */

  function renderDestination(entry, ctx) {
    if (!entry) return [];
    if (entry.nodes && entry.nodes.length) return entry.nodes;
    if (entry.closure) {
      const nodes = invokeClosure(entry.closure, []);
      entry.nodes = nodes;
      return nodes;
    }
    if (entry.view) {
      const node = renderView(entry.view, entry.ctx || ctx);
      entry.nodes = [node];
      return entry.nodes;
    }
    return [h('div')];
  }

  function renderProgram(ast, rt, host) {
    const parsed = ast && ast.program ? ast.program : ast;
    const program = prepareProgram(parsed);
    rt.warnings = [];
    rt.pathCount = new Map();
    const main = pickMain(program);
    if (!main) {
      throw SSError('Keine View gefunden. Lege "struct ContentView: View { var body: some View { … } }" an.', 1);
    }
    const rootScope = new Scope(null, '/');
    const ctx = { rt: rt, prog: program, scope: rootScope };
    const viewValue = { kind: 'view', name: main.name, args: { list: [] }, mods: [], custom: main, line: main.line };
    const node = renderCustom(main, viewValue, ctx);
    if (node && node.style) {
      if (!node.style.flex) node.style.flex = '1 1 auto';
      node.style.minHeight = node.style.minHeight || '0';
    }
    return { node: node, program: program, warnings: rt.warnings };
  }

  function findScheme(ast, program) {
    return null;
  }

  SS.Runtime = Runtime;
  SS.renderProgram = renderProgram;
  SS.prepareProgram = prepareProgram;
  SS.SSError = SSError;
  SS.fmt = fmt;
})();
