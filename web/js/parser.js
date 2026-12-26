/* Swift Studio – recursive descent parser for the supported SwiftUI subset. */
(function () {
  const SS = (window.SS = window.SS || {});

  const LEVELS = [
    ['||'],
    ['&&'],
    ['==', '!=', '<', '>', '<=', '>='],
    ['...', '..<'],
    ['+', '-'],
    ['*', '/', '%']
  ];

  function Parser(tokens, source) {
    this.toks = tokens;
    this.i = 0;
    this.src = source || '';
    this.diags = [];
    this.noTrailing = 0;
  }

  Parser.prototype.peek = function (k) {
    const idx = Math.min(this.i + (k || 0), this.toks.length - 1);
    return this.toks[idx];
  };
  Parser.prototype.next = function () {
    const t = this.toks[this.i];
    if (this.i < this.toks.length - 1) this.i++;
    return t;
  };
  Parser.prototype.atOp = function (v) {
    const t = this.peek();
    return t.type === 'op' && t.value === v;
  };
  Parser.prototype.atKw = function (v) {
    const t = this.peek();
    return t.type === 'keyword' && t.value === v;
  };
  Parser.prototype.eatOp = function (v) {
    if (this.atOp(v)) { this.next(); return true; }
    return false;
  };
  Parser.prototype.expectOp = function (v, context) {
    if (!this.eatOp(v)) {
      this.error('"' + v + '" erwartet' + (context ? ' ' + context : '') + '.');
      return false;
    }
    return true;
  };
  Parser.prototype.error = function (msg, tok) {
    const t = tok || this.peek();
    this.diags.push({ line: t.line, col: t.col, message: msg });
  };
  Parser.prototype.skipNL = function () {
    while (this.peek().type === 'nl') this.next();
  };
  Parser.prototype.skipSeps = function () {
    while (this.peek().type === 'nl' || (this.peek().type === 'op' && this.peek().value === ';')) this.next();
  };
  Parser.prototype.skipType = function () {
    let depth = 0;
    while (true) {
      const t = this.peek();
      if (t.type === 'eof') return;
      if (t.type === 'nl' && depth === 0) return;
      if (depth === 0 && (t.type === 'op' && (t.value === '=' || t.value === '{' || t.value === '}'))) return;
      if (t.type === 'op' && (t.value === '<' || t.value === '(' || t.value === '[')) depth++;
      if (t.type === 'op' && (t.value === '>' || t.value === ')' || t.value === ']')) depth--;
      this.next();
    }
  };

  /* ---------- program ---------- */

  Parser.prototype.parseProgram = function () {
    const decls = [];
    while (this.peek().type !== 'eof') {
      this.skipSeps();
      const t = this.peek();
      if (t.type === 'eof') break;
      if (t.type === 'keyword' && t.value === 'struct') {
        const d = this.parseStruct();
        if (d) decls.push(d);
      } else if (t.type === 'op' && t.value === '@') {
        this.next();
        const attr = this.next();
        if (attr.type === 'ident' && attr.value === 'main') continue;
        if (this.atKw('struct')) continue;
      } else if (t.type === 'keyword' && (t.value === 'var' || t.value === 'let')) {
        const d = this.parseLocalVar();
        if (d) { d.kind = 'toplevel'; decls.push(d); }
      } else if (t.type === 'keyword' && t.value === 'import') {
        this.next();
        while (this.peek().type !== 'nl' && this.peek().type !== 'eof') this.next();
      } else if (t.type === 'keyword' && t.value === 'extension') {
        this.next();
        const name = this.next();
        this.skipToBlock();
        this.skipBlock();
        this.error('extension wird nicht unterstützt (nur struct: View).', t);
      } else if (t.type === 'keyword' && t.value === 'func') {
        this.next();
        const name = this.next();
        this.skipToBlock();
        this.skipBlock();
        this.error('Funktionen werden nicht unterstützt. Nutze eine eigene View oder Button-Aktionen.', name);
      } else {
        this.error('Unerwartetes "' + String(t.value) + '". Erlaubt sind struct-, var- und let-Deklarationen.', t);
        this.next();
      }
    }
    return { kind: 'program', decls: decls, diags: this.diags };
  };

  Parser.prototype.skipToBlock = function () {
    while (this.peek().type !== 'eof' && !this.atOp('{')) this.next();
  };
  Parser.prototype.skipBlock = function () {
    if (!this.atOp('{')) return;
    let depth = 0;
    do {
      const t = this.next();
      if (t.type === 'op' && t.value === '{') depth++;
      else if (t.type === 'op' && t.value === '}') depth--;
      if (t.type === 'eof') break;
    } while (depth > 0);
  };

  Parser.prototype.parseStruct = function () {
    const start = this.next(); // struct
    const nameTok = this.next();
    if (nameTok.type !== 'ident') {
      this.error('Name der View erwartet.', nameTok);
      this.skipToBlock();
      this.skipBlock();
      return null;
    }
    if (this.atOp('<')) {
      let depth = 0;
      do {
        const t = this.next();
        if (t.value === '<') depth++;
        if (t.value === '>') depth--;
      } while (depth > 0 && this.peek().type !== 'eof');
    }
    if (this.atOp(':')) {
      this.next();
      this.skipType();
    }
    if (!this.atOp('{')) {
      this.error('"{" nach struct ' + nameTok.value + ' erwartet.');
      this.skipToBlock();
    }
    this.expectOp('{');
    const decl = { kind: 'struct', name: nameTok.value, members: [], body: null, line: start.line };

    while (this.peek().type !== 'eof' && !this.atOp('}')) {
      this.skipSeps();
      if (this.atOp('}')) break;
      const attrs = [];
      while (this.atOp('@')) {
        this.next();
        const a = this.next();
        if (a.type === 'ident' || a.type === 'keyword') attrs.push(a.value);
        if (this.atOp('(')) this.skipParens();
      }
      while (this.atKw('private') || this.atKw('public') || this.atKw('internal') || this.atKw('fileprivate') || this.atKw('static') || this.atKw('final') || this.atKw('lazy')) {
        this.next();
      }
      if (this.atKw('var') || this.atKw('let')) {
        const m = this.parseMemberVar(attrs);
        if (m) {
          if (m.name === 'body') decl.body = m.body;
          else decl.members.push(m);
        }
        continue;
      }
      if (this.atKw('init')) {
        this.next();
        this.skipToBlock();
        this.skipBlock();
        this.error('init() wird nicht unterstützt. Nutze Standardwerte für Eigenschaften.', this.peek());
        continue;
      }
      if (this.atKw('func')) {
        const f = this.next();
        const fname = this.next();
        this.skipToBlock();
        this.skipBlock();
        this.error('func ' + fname.value + '() wird nicht unterstützt. Lege eine eigene View an.', f);
        continue;
      }
      if (this.atOp('#')) { this.next(); continue; }
      const t = this.next();
      this.error('In struct ' + nameTok.value + ' ist "' + String(t.value) + '" nicht erlaubt.', t);
    }
    this.expectOp('}');
    if (!decl.body) {
      this.diags.push({ line: start.line, col: 1, message: 'struct ' + nameTok.value + ' hat kein "var body: some View { … }".' });
    }
    return decl;
  };

  Parser.prototype.skipParens = function () {
    let depth = 0;
    do {
      const t = this.next();
      if (t.type === 'op' && t.value === '(') depth++;
      if (t.type === 'op' && t.value === ')') depth--;
      if (t.type === 'eof') break;
    } while (depth > 0);
  };

  Parser.prototype.parseMemberVar = function (attrs) {
    const kw = this.next(); // var | let
    const nameTok = this.next();
    if (nameTok.type !== 'ident') {
      this.error('Name der Eigenschaft erwartet.', nameTok);
      this.skipSeps();
      return null;
    }
    let type = null;
    if (this.atOp(':')) {
      this.next();
      const startIdx = this.i;
      this.skipType();
      type = this.toks.slice(startIdx, this.i).map(function (t) { return String(t.value); }).join(' ');
    }
    let expr = null;
    if (this.atOp('=')) {
      this.next();
      expr = this.parseExpr();
    }
    let body = null;
    if (this.atOp('{')) {
      body = this.parseBlock();
    }
    return {
      kind: 'member',
      name: nameTok.value,
      type: type,
      expr: expr,
      body: body,
      attrs: attrs || [],
      isState: (attrs || []).indexOf('State') >= 0,
      isBinding: (attrs || []).indexOf('Binding') >= 0,
      isLet: kw.value === 'let',
      line: nameTok.line
    };
  };

  Parser.prototype.parseLocalVar = function () {
    const kw = this.next();
    const nameTok = this.next();
    if (nameTok.type !== 'ident') {
      this.error('Name der Variable erwartet.', nameTok);
      return null;
    }
    if (this.atOp(':')) { this.next(); this.skipType(); }
    let expr = null;
    if (this.atOp('=')) { this.next(); expr = this.parseExpr(); }
    return { kind: 'var', name: nameTok.value, expr: expr, isLet: kw.value === 'let', line: nameTok.line };
  };

  /* ---------- statements ---------- */

  Parser.prototype.parseBlock = function () {
    this.expectOp('{');
    const stmts = [];
    while (this.peek().type !== 'eof' && !this.atOp('}')) {
      this.skipSeps();
      if (this.atOp('}')) break;
      const s = this.parseStatement();
      if (s) stmts.push(s);
      else this.next();
    }
    this.expectOp('}');
    return stmts;
  };

  Parser.prototype.parseStatement = function () {
    this.skipSeps();
    if (this.atKw('if')) return this.parseIf();
    if (this.atKw('for')) return this.parseFor();
    if (this.atKw('let') || this.atKw('var')) return this.parseLocalVar();
    if (this.atOp('@')) {
      // local property wrapper is not valid Swift, but be forgiving
      this.next();
      this.next();
      if (this.atKw('var') || this.atKw('let')) return this.parseLocalVar();
      return null;
    }
    if (this.atKw('return')) {
      this.next();
      if (this.peek().type === 'nl' || this.atOp('}')) return { kind: 'return', line: this.peek().line };
      const e = this.parseExpr();
      return { kind: 'return', expr: e, line: this.peek().line };
    }
    if (this.atKw('switch')) {
      const t = this.next();
      this.skipToBlock();
      this.skipBlock();
      this.error('switch wird nicht unterstützt. Nutze if / else.', t);
      return null;
    }
    if (this.atKw('while')) {
      const t = this.next();
      this.noTrailing++;
      this.parseExpr();
      this.noTrailing--;
      this.skipBlock();
      this.error('while wird nicht unterstützt.', t);
      return null;
    }
    const startTok = this.peek();
    const expr = this.parseExpr(true);
    if (!expr) return null;
    const t = this.peek();
    if (t.type === 'op' && (t.value === '=' || t.value === '+=' || t.value === '-=' || t.value === '*=' || t.value === '/=')) {
      this.next();
      const value = this.parseExpr();
      return { kind: 'assign', target: expr, op: t.value, value: value, line: startTok.line };
    }
    return { kind: 'exprstmt', expr: expr, line: startTok.line };
  };

  Parser.prototype.parseIf = function () {
    const tok = this.next();
    this.noTrailing++;
    const cond = this.parseExpr();
    this.noTrailing--;
    const thenB = this.parseBlock();
    let elseB = null;
    const save = this.i;
    this.skipNL();
    if (this.atKw('else')) {
      this.next();
      if (this.atKw('if')) elseB = this.parseIf();
      else elseB = this.parseBlock();
    } else {
      this.i = save;
    }
    return { kind: 'if', cond: cond, then: thenB, else: elseB, line: tok.line };
  };

  Parser.prototype.parseFor = function () {
    const tok = this.next();
    const nameTok = this.next();
    if (!this.atKw('in')) this.error('"in" erwartet.', this.peek());
    else this.next();
    this.noTrailing++;
    const iterable = this.parseExpr();
    this.noTrailing--;
    const body = this.parseBlock();
    return { kind: 'for', name: nameTok.value, iterable: iterable, body: body, line: tok.line };
  };

  /* ---------- expressions ---------- */

  Parser.prototype.parseExpr = function (allowContinuation) {
    let expr = this.parseTernary();
    if (allowContinuation) expr = this.continueChain(expr);
    return expr;
  };

  Parser.prototype.continueChain = function (expr) {
    // allow chained modifiers / operators on a following line:
    //   Text("Hi")
    //     .font(.title)
    while (true) {
      const t = this.peek();
      if (t.type === 'nl') {
        let k = 1;
        while (this.peek(k).type === 'nl') k++;
        const n = this.peek(k);
        if (n.type === 'op' && n.value === '.') {
          this.skipNL();
          expr = this.parsePostfix(expr);
          continue;
        }
      }
      if (t.type === 'op' && (t.value === '?' || t.value === '==' || t.value === '+' || t.value === '-' || t.value === '*')) {
        // rare: statement-level continuation of binary expressions
        if (t.value === '?') { this.next(); const a = this.parseExpr(); this.expectOp(':'); const b = this.parseExpr(); expr = { kind: 'ternary', cond: expr, a: a, b: b }; continue; }
      }
      break;
    }
    return expr;
  };

  Parser.prototype.parseTernary = function () {
    const cond = this.parseBinary(0);
    let save = this.i;
    this.skipNL();
    if (this.atOp('?')) {
      this.next();
      const a = this.parseExpr();
      this.skipNL();
      this.expectOp(':', 'im Ternär-Operator');
      const b = this.parseExpr();
      return { kind: 'ternary', cond: cond, a: a, b: b, line: cond.line };
    }
    this.i = save;
    return cond;
  };

  Parser.prototype.parseBinary = function (level) {
    if (level >= LEVELS.length) return this.parseUnary();
    let left = this.parseBinary(level + 1);
    while (true) {
      let save = this.i;
      this.skipNL();
      const t = this.peek();
      if (t.type === 'op' && LEVELS[level].indexOf(t.value) >= 0) {
        this.next();
        const right = this.parseBinary(level + 1);
        left = { kind: 'binary', op: t.value, left: left, right: right, line: t.line };
      } else {
        this.i = save;
        break;
      }
    }
    return left;
  };

  Parser.prototype.parseUnary = function () {
    const t = this.peek();
    if (t.type === 'op' && (t.value === '!' || t.value === '-' || t.value === '+')) {
      this.next();
      return { kind: 'unary', op: t.value, expr: this.parseUnary(), line: t.line };
    }
    return this.parsePostfix();
  };

  Parser.prototype.parsePostfix = function (base) {
    let expr = base || this.parsePrimary();
    if (!expr) return expr;
    let guardCount = 0;
    while (guardCount++ < 400) {
      if (this.atOp('(')) {
        const args = this.parseArgs();
        expr = { kind: 'call', callee: expr, args: args, line: expr.line };
        continue;
      }
      if (this.atOp('.')) {
        const dot = this.next();
        const nt = this.next();
        if (!(nt.type === 'ident' || nt.type === 'keyword')) {
          this.error('Name nach "." erwartet.', nt);
          break;
        }
        let member = { kind: 'member', obj: expr, name: nt.value, line: nt.line };
        if (this.atOp('(')) {
          const args = this.parseArgs();
          member = { kind: 'call', callee: member, args: args, line: dot.line };
        }
        expr = member;
        continue;
      }
      if (this.atOp('{') && this.noTrailing === 0) {
        const closure = this.parseClosure();
        if (expr.kind === 'call') expr.args.push({ label: null, value: closure, trailing: true });
        else expr = { kind: 'call', callee: expr, args: [{ label: null, value: closure, trailing: true }], line: expr.line };
        continue;
      }
      if (expr.kind === 'call' && (this.peek().type === 'ident' || this.peek().type === 'keyword') &&
          this.peek(1).type === 'op' && this.peek(1).value === ':' &&
          this.peek(2).type === 'op' && this.peek(2).value === '{') {
        const label = this.next().value;
        this.next();
        const closure = this.parseClosure();
        expr.args.push({ label: label, value: closure, trailing: false });
        continue;
      }
      if (this.atOp('[')) {
        // subscript: index a collection
        this.next();
        const idx = this.parseExpr();
        this.expectOp(']');
        expr = { kind: 'subscript', obj: expr, index: idx, line: expr.line };
        continue;
      }
      break;
    }
    return expr;
  };

  Parser.prototype.parseArgs = function () {
    this.expectOp('(');
    const args = [];
    this.skipSeps();
    while (this.peek().type !== 'eof' && !this.atOp(')')) {
      let label = null;
      const t = this.peek();
      if ((t.type === 'ident' || t.type === 'keyword') && this.peek(1).type === 'op' && this.peek(1).value === ':') {
        label = this.next().value;
        this.next();
      }
      const value = this.parseExpr();
      if (value) args.push({ label: label, value: value, trailing: false });
      else { this.error('Wert im Argument erwartet.', this.peek()); this.next(); }
      this.skipSeps();
      if (this.atOp(',')) { this.next(); this.skipSeps(); }
      else break;
    }
    this.skipSeps();
    this.expectOp(')', 'für die Argumentliste');
    return args;
  };

  Parser.prototype.parseClosure = function () {
    this.expectOp('{');
    let params = [];
    const save = this.i;
    const cand = [];
    let ok = false;
    while (true) {
      this.skipNL();
      const t = this.peek();
      if (t.type === 'ident' || (t.type === 'op' && t.value === '_')) {
        cand.push(t.value);
        this.next();
        this.skipNL();
        if (this.atOp(',')) { this.next(); continue; }
        if (this.atKw('in')) { this.next(); ok = true; }
        break;
      }
      break;
    }
    if (!ok) {
      this.i = save;
      params = [];
    } else {
      params = cand;
    }
    const body = [];
    while (this.peek().type !== 'eof' && !this.atOp('}')) {
      this.skipSeps();
      if (this.atOp('}')) break;
      const s = this.parseStatement();
      if (s) body.push(s);
      else this.next();
    }
    this.expectOp('}');
    return { kind: 'closure', params: params, body: body };
  };

  Parser.prototype.parsePrimary = function () {
    const t = this.peek();
    if (t.type === 'number') { this.next(); return { kind: 'lit', value: t.value, line: t.line }; }
    if (t.type === 'string') return this.parseStringToken();
    if (t.type === 'keyword') {
      if (t.value === 'true') { this.next(); return { kind: 'lit', value: true, line: t.line }; }
      if (t.value === 'false') { this.next(); return { kind: 'lit', value: false, line: t.line }; }
      if (t.value === 'nil') { this.next(); return { kind: 'lit', value: null, line: t.line }; }
      if (t.value === 'self') { this.next(); return { kind: 'self', line: t.line }; }
      if (t.value === 'some') { this.next(); return this.parsePrimary(); }
      this.error('"' + t.value + '" kann hier nicht als Wert stehen.', t);
      this.next();
      return { kind: 'lit', value: null, line: t.line };
    }
    if (t.type === 'ident') {
      this.next();
      return { kind: 'ident', name: t.value, line: t.line };
    }
    if (t.type === 'op') {
      if (t.value === '(') {
        this.next();
        const e = this.parseExpr();
        this.skipNL();
        if (this.atOp(',')) {
          // tuple: not supported, take first
          while (this.atOp(',')) { this.next(); this.parseExpr(); }
        }
        this.expectOp(')');
        return e;
      }
      if (t.value === '[') {
        this.next();
        const items = [];
        this.skipSeps();
        while (this.peek().type !== 'eof' && !this.atOp(']')) {
          items.push(this.parseExpr());
          this.skipSeps();
          if (this.atOp(',')) { this.next(); this.skipSeps(); }
          else break;
        }
        this.expectOp(']');
        return { kind: 'array', items: items, line: t.line };
      }
      if (t.value === '.') {
        this.next();
        const nt = this.next();
        return { kind: 'enumref', name: nt.value, line: nt.line };
      }
      if (t.value === '$') {
        this.next();
        const nt = this.next();
        return { kind: 'binding', name: nt.value, line: nt.line };
      }
      if (t.value === '{') {
        this.i--;
        return this.parseClosure();
      }
      if (t.value === '-') {
        this.next();
        const e = this.parseUnary();
        return { kind: 'unary', op: '-', expr: e, line: t.line };
      }
      if (t.value === '@') {
        this.next();
        const nt = this.next();
        return { kind: 'ident', name: nt.value, line: nt.line };
      }
    }
    if (t.type === 'nl') { this.next(); return this.parsePrimary(); }
    this.error('Wert erwartet, gefunden "' + String(t.value) + '".', t);
    this.next();
    return { kind: 'lit', value: null, line: t.line };
  };

  Parser.prototype.parseStringToken = function () {
    const t = this.next();
    const parts = [];
    if (t.parts) {
      for (let k = 0; k < t.parts.length; k++) {
        const p = t.parts[k];
        if (p.lit !== undefined) parts.push({ lit: p.lit });
        else if (p.expr !== undefined) {
          const sub = new Parser(SS.tokenize(p.expr), p.expr);
          let e = null;
          try {
            e = sub.parseExpr();
          } catch (err) {
            e = null;
          }
          for (let d = 0; d < sub.diags.length; d++) {
            this.diags.push({ line: t.line, col: t.col, message: 'In der String-Interpolation: ' + sub.diags[d].message });
          }
          if (e) parts.push({ expr: e }); else parts.push({ lit: '' });
        }
      }
    }
    if (t.unterminated) this.error('String wird nicht geschlossen (fehlendes ").', t);
    return { kind: 'str', parts: parts, line: t.line };
  };

  SS.Parser = Parser;
  SS.parse = function (source) {
    const p = new Parser(SS.tokenize(source), source);
    const prog = p.parseProgram();
    return { program: prog, diagnostics: prog.diags };
  };
})();
