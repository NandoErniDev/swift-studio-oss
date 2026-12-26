/* Swift Studio – code editor: highlighting, indentation, completions. */
(function () {
  const SS = (window.SS = window.SS || {});

  const KEYWORDS = new Set([
    'struct', 'class', 'enum', 'extension', 'protocol', 'var', 'let', 'func', 'if', 'else', 'for', 'in',
    'while', 'return', 'true', 'false', 'nil', 'some', 'any', 'import', 'self', 'private', 'public',
    'static', 'break', 'continue', 'switch', 'case', 'default', 'typealias', 'where', 'try', 'guard'
  ]);

  const PAIRS = { '{': '}', '(': ')', '[': ']', '"': '"' };

  function escapeHtml(s) {
    return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  }

  function span(cls, text) {
    return '<span class="' + cls + '">' + escapeHtml(text) + '</span>';
  }

  function highlight(code) {
    let out = '';
    let i = 0;
    const len = code.length;
    while (i < len) {
      const c = code[i];
      if (c === '/' && code[i + 1] === '/') {
        let j = code.indexOf('\n', i);
        if (j < 0) j = len;
        out += span('tok-com', code.slice(i, j));
        i = j;
        continue;
      }
      if (c === '/' && code[i + 1] === '*') {
        let j = code.indexOf('*/', i + 2);
        j = j < 0 ? len : j + 2;
        out += span('tok-com', code.slice(i, j));
        i = j;
        continue;
      }
      if (c === '"') {
        let j = i + 1;
        while (j < len) {
          if (code[j] === '\\') { j += 2; continue; }
          if (code[j] === '"') { j++; break; }
          if (code[j] === '\n') break;
          j++;
        }
        out += span('tok-str', code.slice(i, j));
        i = j;
        continue;
      }
      if (c >= '0' && c <= '9') {
        const prev = code[i - 1];
        if (!(prev && /[A-Za-z0-9_.]/.test(prev))) {
          let j = i;
          while (j < len && /[0-9._]/.test(code[j])) j++;
          out += span('tok-num', code.slice(i, j));
          i = j;
          continue;
        }
      }
      if (c === '@') {
        let j = i + 1;
        while (j < len && /[A-Za-z0-9_]/.test(code[j])) j++;
        out += span('tok-attr', code.slice(i, j));
        i = j;
        continue;
      }
      if (/[A-Za-z_]/.test(c)) {
        let j = i;
        while (j < len && /[A-Za-z0-9_]/.test(code[j])) j++;
        const word = code.slice(i, j);
        const prevChar = code[i - 1];
        let cls = null;
        if (KEYWORDS.has(word)) cls = 'tok-kw';
        else if (prevChar === '.') cls = 'tok-mod';
        else if (/^[A-Z]/.test(word)) cls = 'tok-type';
        else if (code[j] === '(') cls = 'tok-fn';
        if (cls) out += '<span class="' + cls + '">' + escapeHtml(word) + '</span>';
        else out += escapeHtml(word);
        i = j;
        continue;
      }
      out += escapeHtml(c);
      i++;
    }
    return out + '\n';
  }

  function Editor(opts) {
    this.input = document.getElementById('input');
    this.highlightEl = document.getElementById('highlight');
    this.gutter = document.getElementById('gutter');
    this.wrap = this.input.parentNode;
    this.ac = document.getElementById('autocomplete');
    this.acList = document.getElementById('acList');
    this.acHint = document.getElementById('acHint');
    this.opts = opts || {};
    this.items = [];
    this.active = -1;
    this.acOpen = false;
    this.acStart = 0;
    this.acMode = 'word';
    this.gutter.style.whiteSpace = 'pre';
    this.bind();
    this.refresh();
  }

  Editor.prototype.bind = function () {
    const self = this;
    const ta = this.input;

    ta.addEventListener('input', function () {
      self.refresh();
      self.emit();
      self.maybeComplete(false);
    });

    ta.addEventListener('scroll', function () { self.syncScroll(); });

    ta.addEventListener('keydown', function (ev) { self.onKeyDown(ev); });

    ta.addEventListener('blur', function () {
      setTimeout(function () { self.hideComplete(); }, 120);
    });

    ta.addEventListener('click', function () {
      self.hideComplete();
    });

    window.addEventListener('resize', function () { self.hideComplete(); });

    this.acList.addEventListener('mousedown', function (ev) {
      ev.preventDefault();
    });

    this.acList.addEventListener('click', function (ev) {
      const li = ev.target.closest('li');
      if (!li) return;
      const idx = parseInt(li.getAttribute('data-index'), 10);
      self.accept(idx);
    });

    this.acList.addEventListener('mousemove', function (ev) {
      const li = ev.target.closest('li');
      if (!li) return;
      self.setActive(parseInt(li.getAttribute('data-index'), 10), false);
    });
  };

  Editor.prototype.value = function () {
    return this.input.value;
  };

  Editor.prototype.setValue = function (v) {
    this.input.value = v;
    this.input.setSelectionRange(0, 0);
    this.input.scrollTop = 0;
    this.refresh();
  };

  Editor.prototype.emit = function () {
    if (this.opts.onChange) this.opts.onChange(this.input.value);
  };

  Editor.prototype.refresh = function () {
    const value = this.input.value;
    this.highlightEl.innerHTML = highlight(value);
    const lines = value.split('\n').length;
    if (this.gutter) {
      let numbers = '';
      for (let i = 1; i <= lines; i++) numbers += i + (i === lines ? '' : '\n');
      this.gutter.textContent = numbers;
    }
    this.syncScroll();
  };

  Editor.prototype.syncScroll = function () {
    this.highlightEl.scrollTop = this.input.scrollTop;
    this.highlightEl.scrollLeft = this.input.scrollLeft;
    if (this.gutter) this.gutter.scrollTop = this.input.scrollTop;
  };

  Editor.prototype.focus = function () {
    this.input.focus();
  };

  Editor.prototype.replaceRange = function (start, end, text, caretOffset) {
    const ta = this.input;
    ta.focus();
    let ok = false;
    try {
      if (typeof ta.setRangeText === 'function') {
        ta.setRangeText(text, start, end, 'end');
        ok = true;
      }
    } catch (e) {
      ok = false;
    }
    if (!ok) {
      const v = ta.value;
      ta.value = v.slice(0, start) + text + v.slice(end);
    }
    const pos = caretOffset !== undefined ? start + caretOffset : start + text.length;
    ta.setSelectionRange(pos, pos);
    this.refresh();
    this.emit();
    this.syncScroll();
  };

  Editor.prototype.insert = function (text) {
    const ta = this.input;
    const start = ta.selectionStart;
    const end = ta.selectionEnd;
    const marker = text.indexOf('|');
    const clean = text.replace('|', '');
    const caret = marker >= 0 ? marker : clean.length;
    this.replaceRange(start, end, clean, caret);
  };

  Editor.prototype.lineStart = function (pos) {
    return this.input.value.lastIndexOf('\n', pos - 1) + 1;
  };

  Editor.prototype.onKeyDown = function (ev) {
    const ta = this.input;
    const self = this;
    const meta = ev.metaKey || ev.ctrlKey;

    if (this.acOpen) {
      if (ev.key === 'ArrowDown') { ev.preventDefault(); this.move(1); return; }
      if (ev.key === 'ArrowUp') { ev.preventDefault(); this.move(-1); return; }
      if (ev.key === 'Enter' || ev.key === 'Tab') { ev.preventDefault(); this.accept(this.active); return; }
      if (ev.key === 'Escape') { ev.preventDefault(); this.hideComplete(); return; }
    }

    if (meta && ev.key === ' ') {
      ev.preventDefault();
      this.maybeComplete(true);
      return;
    }

    if (meta && (ev.key === 's' || ev.key === 'S')) {
      ev.preventDefault();
      if (this.opts.onShare) this.opts.onShare();
      return;
    }

    if (meta && ev.key === 'Enter') {
      ev.preventDefault();
      if (this.opts.onRun) this.opts.onRun();
      return;
    }

    if (meta && ev.key === '/') {
      ev.preventDefault();
      this.toggleComment();
      return;
    }

    if (ev.key === 'Tab') {
      ev.preventDefault();
      this.handleTab(ev.shiftKey);
      return;
    }

    if (ev.key === 'Enter') {
      ev.preventDefault();
      this.handleEnter();
      return;
    }

    if (ev.key === 'Backspace') {
      const pos = ta.selectionStart;
      if (pos === ta.selectionEnd && pos > 0) {
        const a = ta.value[pos - 1];
        const b = ta.value[pos];
        if (PAIRS[a] && PAIRS[a] === b) {
          ev.preventDefault();
          this.replaceRange(pos - 1, pos + 1, '', 0);
          return;
        }
      }
      this.hideComplete();
      return;
    }

    if (PAIRS[ev.key] && !meta) {
      const selected = ta.selectionStart !== ta.selectionEnd;
      if (!selected) {
        const pos = ta.selectionStart;
        const next = ta.value[pos] || '';
        const afterOk = next === '' || /[\s)\]},;.]/.test(next);
        if (afterOk) {
          ev.preventDefault();
          this.replaceRange(pos, pos, ev.key + PAIRS[ev.key], pos + 1);
          this.hideComplete();
          return;
        }
      }
    }

    if (/^[A-Za-z]$/.test(ev.key) === false) this.hideComplete();
  };

  Editor.prototype.handleEnter = function () {
    const ta = this.input;
    const pos = ta.selectionStart;
    const value = ta.value;
    const start = this.lineStart(pos);
    const line = value.slice(start, pos);
    const indent = (line.match(/^[ \t]*/) || [''])[0];
    const prevChar = value[pos - 1];
    const nextChar = value[pos] || '';

    if (prevChar === '{') {
      if (nextChar === '}') {
        const text = '\n' + indent + '    \n' + indent;
        this.replaceRange(pos, ta.selectionEnd, text, 1 + indent.length + 4);
      } else {
        this.replaceRange(pos, ta.selectionEnd, '\n' + indent + '    ', 1 + indent.length + 4);
      }
      return;
    }
    this.replaceRange(pos, ta.selectionEnd, '\n' + indent, 1 + indent.length);
    this.hideComplete();
  };

  Editor.prototype.handleTab = function (shift) {
    const ta = this.input;
    const start = ta.selectionStart;
    const end = ta.selectionEnd;
    const value = ta.value;

    if (start !== end && value.slice(start, end).indexOf('\n') >= 0) {
      evIndentLines(this, start, end, shift);
      return;
    }
    if (shift) {
      const ls = this.lineStart(start);
      if (value.slice(ls, ls + 4) === '    ') this.replaceRange(ls, ls + 4, '', Math.max(0, start - ls - 4));
      else if (value[ls] === ' ') this.replaceRange(ls, ls + 1, '', Math.max(0, start - ls - 1));
      return;
    }
    this.replaceRange(start, end, '    ', 4);
  };

  function evIndentLines(editor, start, end, dedent) {
    const ta = editor.input;
    const value = ta.value;
    const from = editor.lineStart(start);
    let to = value.indexOf('\n', end);
    if (to < 0) to = value.length;
    const block = value.slice(from, to);
    const lines = block.split('\n');
    let deltaStart = 0;
    let deltaEnd = 0;
    const out = lines.map(function (line, i) {
      if (dedent) {
        let cut = 0;
        if (line.slice(0, 4) === '    ') cut = 4;
        else if (line[0] === ' ') cut = 1;
        if (i === 0) deltaStart = -cut;
        deltaEnd -= cut;
        return line.slice(cut);
      }
      if (i === 0) deltaStart = 4;
      deltaEnd += 4;
      return '    ' + line;
    }).join('\n');
    editor.replaceRange(from, to, out);
    ta.setSelectionRange(Math.max(from, start + deltaStart), Math.max(from, end + deltaEnd));
  }

  Editor.prototype.toggleComment = function () {
    const ta = this.input;
    const value = ta.value;
    const start = ta.selectionStart;
    const end = ta.selectionEnd;
    const from = this.lineStart(start);
    let to = value.indexOf('\n', end);
    if (to < 0) to = value.length;
    const lines = value.slice(from, to).split('\n');
    const allCommented = lines.every(function (l) { return l.trim() === '' || /^\s*\/\//.test(l); });
    const out = lines.map(function (l) {
      if (l.trim() === '') return l;
      if (allCommented) return l.replace(/^(\s*)\/\/ ?/, '$1');
      return l.replace(/^(\s*)/, '$1// ');
    }).join('\n');
    this.replaceRange(from, to, out);
    ta.setSelectionRange(from, from + out.length);
  };

  /* ---------- completions ---------- */

  Editor.prototype.detect = function () {
    const ta = this.input;
    const pos = ta.selectionStart;
    if (pos !== ta.selectionEnd) return null;
    const before = ta.value.slice(0, pos);
    const m = before.match(/([A-Za-z_][A-Za-z0-9_]*)$/);
    let prefix = m ? m[1] : '';
    let start = pos - prefix.length;
    let mode = 'word';
    if (start > 0 && before[start - 1] === '.') {
      const beforeDot = before.slice(0, start - 1);
      const last = beforeDot.replace(/\s+$/, '').slice(-1);
      mode = (last === '(' || last === ',' || last === ':') ? 'dot' : 'modifier';
    } else if (!m && before.slice(-1) === '.') {
      mode = 'modifier';
      start = pos;
    } else if (!m) {
      return null;
    }
    if (mode === 'word' && prefix.length < 2) return null;
    return { prefix: prefix, start: start, mode: mode };
  };

  Editor.prototype.maybeComplete = function (force) {
    const info = this.detect();
    if (!info) { this.hideComplete(); return; }
    const items = SS.completions(info.prefix, info.mode);
    if (!items.length) { this.hideComplete(); return; }
    if (!force && info.mode === 'word' && info.prefix.length < 2) { this.hideComplete(); return; }
    this.items = items;
    this.acStart = info.start;
    this.acMode = info.mode;
    this.active = 0;
    this.renderComplete();
    this.placeComplete();
    this.ac.hidden = false;
    this.acOpen = true;
  };

  Editor.prototype.renderComplete = function () {
    const self = this;
    let htmlOut = '';
    this.items.forEach(function (it, i) {
      htmlOut += '<li data-index="' + i + '" role="option" class="' + (i === self.active ? 'active' : '') + '" aria-selected="' + (i === self.active) + '">' +
        '<span class="ac-name">' + escapeHtml(it.name) + '</span>' +
        '<span class="ac-sig">' + escapeHtml(it.sig || '') + '</span>' +
        '<span class="ac-desc">' + escapeHtml(it.desc || '') + '</span>' +
        '</li>';
    });
    this.acList.innerHTML = htmlOut;
  };

  Editor.prototype.placeComplete = function () {
    const pt = this.caretPoint();
    const wrapW = this.wrap.clientWidth;
    const wrapH = this.wrap.clientHeight;
    const width = Math.min(340, wrapW - 16);
    const height = Math.min(240, 40 + this.items.length * 46);
    let left = Math.max(6, Math.min(pt.x, wrapW - width - 6));
    let top = pt.y + 6;
    if (top + height > wrapH - 6) top = Math.max(6, pt.y - height - 10);
    this.ac.style.left = left + 'px';
    this.ac.style.top = top + 'px';
    this.ac.style.width = width + 'px';
  };

  Editor.prototype.caretPoint = function () {
    const ta = this.input;
    const cs = window.getComputedStyle(ta);
    const mirror = document.createElement('div');
    ['fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'letterSpacing', 'paddingTop', 'paddingRight',
      'paddingBottom', 'paddingLeft', 'borderTopWidth', 'borderLeftWidth', 'boxSizing'].forEach(function (p) {
      mirror.style[p] = cs[p];
    });
    mirror.style.position = 'absolute';
    mirror.style.visibility = 'hidden';
    mirror.style.left = '-9999px';
    mirror.style.top = '0';
    mirror.style.width = ta.clientWidth + 'px';
    mirror.style.whiteSpace = 'pre-wrap';
    mirror.style.overflowWrap = 'break-word';
    mirror.textContent = ta.value.slice(0, ta.selectionStart);
    const marker = document.createElement('span');
    marker.textContent = '\u200b';
    mirror.appendChild(marker);
    document.body.appendChild(mirror);
    const lineHeight = parseFloat(cs.lineHeight) || 20;
    const offsetTop = marker.offsetTop;
    const offsetLeft = marker.offsetLeft;
    document.body.removeChild(mirror);
    const wrapRect = this.wrap.getBoundingClientRect();
    const taRect = ta.getBoundingClientRect();
    return {
      x: taRect.left - wrapRect.left + offsetLeft - ta.scrollLeft,
      y: taRect.top - wrapRect.top + offsetTop - ta.scrollTop + lineHeight,
      lineHeight: lineHeight
    };
  };

  Editor.prototype.move = function (dir) {
    if (!this.items.length) return;
    this.active = (this.active + dir + this.items.length) % this.items.length;
    this.setActive(this.active, true);
  };

  Editor.prototype.setActive = function (idx, scroll) {
    this.active = idx;
    const lis = this.acList.children;
    for (let i = 0; i < lis.length; i++) {
      lis[i].classList.toggle('active', i === idx);
      lis[i].setAttribute('aria-selected', i === idx ? 'true' : 'false');
    }
    if (scroll && lis[idx]) lis[idx].scrollIntoView({ block: 'nearest' });
  };

  Editor.prototype.accept = function (idx) {
    const item = this.items[idx];
    if (!item) { this.hideComplete(); return; }
    const ta = this.input;
    const pos = ta.selectionStart;
    const insert = item.insert || item.name;
    const marker = insert.indexOf('|');
    const clean = marker >= 0 ? insert.replace('|', '') : insert;
    const caret = marker >= 0 ? marker : clean.length;
    this.replaceRange(this.acStart, pos, clean, caret);
    this.hideComplete();
  };

  Editor.prototype.hideComplete = function () {
    if (!this.acOpen) return;
    this.acOpen = false;
    this.ac.hidden = true;
    this.items = [];
  };

  /* ---------- formatting ---------- */

  SS.formatSwift = function (code) {
    const lines = code.split('\n');
    let depth = 0;
    const out = [];
    for (let i = 0; i < lines.length; i++) {
      let line = lines[i].trim();
      if (!line) { out.push(''); continue; }
      const startsClose = /^[})\]]/.test(line);
      out.push('    '.repeat(startsClose ? Math.max(0, depth - 1) : depth) + line);
      const opens = (line.match(/[{(\[]/g) || []).length;
      const closes = (line.match(/[})\]]/g) || []).length;
      depth = Math.max(0, depth + opens - closes);
    }
    return out.join('\n');
  };

  SS.Editor = Editor;
  SS.highlightSwift = highlight;
})();
