/* Swift Studio – tokenizer for the supported SwiftUI subset. */
(function () {
  const SS = (window.SS = window.SS || {});

  const KEYWORDS = new Set([
    'struct', 'class', 'enum', 'extension', 'protocol', 'var', 'let', 'func', 'init',
    'if', 'else', 'for', 'in', 'while', 'return', 'true', 'false', 'nil', 'some', 'any',
    'import', 'self', 'private', 'public', 'internal', 'fileprivate', 'static', 'mutating',
    'break', 'continue', 'switch', 'case', 'default', 'typealias', 'where', 'as', 'is',
    'try', 'guard', 'defer', 'do', 'catch', 'throw', 'throws', 'async', 'await', 'operator',
    'subscript', 'deinit', 'get', 'set', 'willSet', 'didSet', 'final', 'override'
  ]);

  const OPS3 = ['..<', '...', '===', '!=='];
  const OPS2 = ['->', '==', '!=', '<=', '>=', '&&', '||', '+=', '-=', '*=', '/=', '??', '?.'];
  const OPS1 = '{}()[],.:;=+-*/%!<>?&|@#$\\';

  function isIdStart(c) {
    return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c === '_' || c > '\x7f';
  }
  function isIdPart(c) {
    return isIdStart(c) || (c >= '0' && c <= '9');
  }
  function isDigit(c) {
    return c >= '0' && c <= '9';
  }

  function tokenize(src) {
    const toks = [];
    let i = 0;
    let line = 1;
    let col = 1;
    const len = src.length;

    function push(type, value, l, c, extra) {
      const t = { type: type, value: value, line: l, col: c };
      if (extra) Object.assign(t, extra);
      toks.push(t);
      return t;
    }

    while (i < len) {
      const c = src[i];

      if (c === '\n') {
        push('nl', '\n', line, col);
        i++;
        line++;
        col = 1;
        continue;
      }
      if (c === ' ' || c === '\t' || c === '\r') {
        i++;
        col++;
        continue;
      }
      if (c === '/' && src[i + 1] === '/') {
        while (i < len && src[i] !== '\n') { i++; col++; }
        continue;
      }
      if (c === '/' && src[i + 1] === '*') {
        i += 2; col += 2;
        while (i < len && !(src[i] === '*' && src[i + 1] === '/')) {
          if (src[i] === '\n') { line++; col = 1; i++; }
          else { i++; col++; }
        }
        i += 2; col += 2;
        continue;
      }

      if (c === '"') {
        const sl = line;
        const sc = col;
        i++; col++;
        const parts = [];
        let buf = '';
        let closed = false;
        while (i < len) {
          const ch = src[i];
          if (ch === '"') { i++; col++; closed = true; break; }
          if (ch === '\\') {
            const n = src[i + 1];
            if (n === '(') {
              if (buf) { parts.push({ lit: buf }); buf = ''; }
              let depth = 1;
              let j = i + 2;
              const innerStart = j;
              let inStr = false;
              while (j < len && depth > 0) {
                const cj = src[j];
                if (inStr) {
                  if (cj === '\\') { j += 2; continue; }
                  if (cj === '"') inStr = false;
                  j++;
                  continue;
                }
                if (cj === '"') { inStr = true; j++; continue; }
                if (cj === '(') depth++;
                else if (cj === ')') { depth--; if (depth === 0) break; }
                j++;
              }
              parts.push({ expr: src.slice(innerStart, j), line: line });
              i = j + 1;
              col += 2;
              continue;
            }
            const map = { n: '\n', t: '\t', r: '\r', '"': '"', '\\': '\\', '0': '\0', '(': '(' };
            buf += map[n] !== undefined ? map[n] : n;
            i += 2;
            col += 2;
            continue;
          }
          if (ch === '\n') { line++; col = 1; i++; buf += '\n'; continue; }
          buf += ch;
          i++;
          col++;
        }
        if (buf) parts.push({ lit: buf });
        if (!closed) {
          push('string', buf, sl, sc, { parts: parts, unterminated: true });
        } else {
          push('string', parts.map(function (p) { return p.lit || ''; }).join(''), sl, sc, { parts: parts });
        }
        continue;
      }

      if (isDigit(c)) {
        const sl = line;
        const sc = col;
        let start = i;
        while (i < len && isDigit(src[i])) { i++; col++; }
        if (src[i] === '.' && isDigit(src[i + 1] || '')) {
          i++; col++;
          while (i < len && isDigit(src[i])) { i++; col++; }
        }
        if ((src[i] === 'e' || src[i] === 'E') && /[0-9+-]/.test(src[i + 1] || '')) {
          i += 2; col += 2;
          while (i < len && isDigit(src[i])) { i++; col++; }
        }
        const raw = src.slice(start, i);
        push('number', parseFloat(raw), sl, sc, { raw: raw });
        continue;
      }

      if (isIdStart(c)) {
        const sl = line;
        const sc = col;
        let start = i;
        while (i < len && isIdPart(src[i])) { i++; col++; }
        const word = src.slice(start, i);
        push(KEYWORDS.has(word) ? 'keyword' : 'ident', word, sl, sc);
        continue;
      }

      const three = src.substr(i, 3);
      if (OPS3.indexOf(three) >= 0) {
        push('op', three, line, col);
        i += 3;
        col += 3;
        continue;
      }
      const two = src.substr(i, 2);
      if (OPS2.indexOf(two) >= 0) {
        push('op', two, line, col);
        i += 2;
        col += 2;
        continue;
      }
      if (OPS1.indexOf(c) >= 0) {
        push('op', c, line, col);
        i++;
        col++;
        continue;
      }

      push('op', c, line, col);
      i++;
      col++;
    }

    push('eof', '', line, col);
    return toks;
  }

  SS.tokenize = tokenize;
  SS.KEYWORDS = KEYWORDS;
})();
