/* Swift Studio – app wiring: render loop, devices, sharing, offline. */
(function () {
  const SS = window.SS;
  const $ = function (sel) { return document.querySelector(sel); };
  const $$ = function (sel) { return Array.prototype.slice.call(document.querySelectorAll(sel)); };

  const DEVICES = {
    iphone16: { name: 'iPhone 16', w: 393, h: 852, pad: 11 },
    promax: { name: 'iPhone 16 Pro Max', w: 430, h: 932, pad: 11 },
    se: { name: 'iPhone SE', w: 375, h: 667, pad: 13 }
  };

  const LS = {
    code: 'swiftstudio.code.v1',
    device: 'swiftstudio.device.v1',
    scheme: 'swiftstudio.scheme.v1',
    theme: 'swiftstudio.theme.v1',
    width: 'swiftstudio.width.v1',
    view: 'swiftstudio.view.v1'
  };

  const app = $('#app');
  const workspace = $('#workspace');
  const host = $('#contentRoot');
  const stage = $('#stage');
  const scaler = $('#scaler');
  const deviceEl = $('#device');
  const screen = $('#screen');
  const statusEl = $('#statusText');
  const renderTimeEl = $('#renderTime');
  const problemsEl = $('#problems');
  const problemList = $('#problemList');
  const problemCount = $('#problemCount');
  const noteEl = $('#previewNote');
  const noteTitle = $('#previewNoteTitle');
  const noteText = $('#previewNoteText');
  const toastEl = $('#toast');

  const state = {
    device: localStorage.getItem(LS.device) || 'iphone16',
    scheme: localStorage.getItem(LS.scheme) || 'light',
    theme: localStorage.getItem(LS.theme) || (window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'),
    zoomMode: 'fit',
    zoomFactor: 1,
    mobileView: localStorage.getItem(LS.view) || 'code',
    lastGoodCode: '',
    exampleId: null,
    rootNode: null,
    renderToken: 0
  };

  let runtime = new SS.Runtime();
  let pending = 0;
  let lastDiagnostics = [];

  /* ---------------- helpers ---------------- */

  function debounceRender(delay) {
    clearTimeout(pending);
    pending = setTimeout(function () { run(true); }, delay === undefined ? 170 : delay);
  }

  function toast(msg, ms) {
    toastEl.textContent = msg;
    toastEl.hidden = false;
    requestAnimationFrame(function () { toastEl.classList.add('show'); });
    clearTimeout(toast._t);
    toast._t = setTimeout(function () {
      toastEl.classList.remove('show');
      setTimeout(function () { toastEl.hidden = true; }, 220);
    }, ms || 2300);
  }

  function enc(str) {
    const bytes = new TextEncoder().encode(str);
    let bin = '';
    for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
    return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  }

  function dec(str) {
    try {
      const b = str.replace(/-/g, '+').replace(/_/g, '/');
      const bin = atob(b);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
      return new TextDecoder().decode(bytes);
    } catch (e) {
      return null;
    }
  }

  /* ---------------- editor ---------------- */

  const editor = new SS.Editor({
    onChange: function () {
      localStorage.setItem(LS.code, editor.value());
      debounceRender();
    },
    onRun: function () { run(true); },
    onShare: function () { share(); }
  });

  /* ---------------- rendering ---------------- */

  function run(animate) {
    const source = editor.value();
    localStorage.setItem(LS.code, source);
    setStatus('Prüfe …', '');
    const t0 = performance.now();

    let ast;
    try {
      ast = SS.parse(source);
    } catch (err) {
      fail('Zeile ' + (err.line || 1), 'Der Parser konnte den Code nicht lesen.', [{ line: err.line || 1, message: err.message }]);
      return;
    }

    if (ast.diagnostics && ast.diagnostics.length) {
      const first = ast.diagnostics[0];
      fail('Zeile ' + first.line, first.message, ast.diagnostics);
      return;
    }

    let result;
    try {
      result = SS.renderProgram(ast, runtime, host);
    } catch (err) {
      const line = err.line || 1;
      fail('Zeile ' + line, err.message, [{ line: line, message: err.message }]);
      return;
    }

    state.rootNode = result.node;
    state.lastGoodCode = source;
    paint(result.node);
    hideNote();

    const ms = Math.max(1, Math.round(performance.now() - t0));
    renderTimeEl.textContent = ms + ' ms';

    const warnings = (result.warnings || []).filter(Boolean);
    const diags = [];
    const seen = new Set();
    warnings.forEach(function (w) {
      if (seen.has(w)) return;
      seen.add(w);
      diags.push({ line: 0, message: w, hint: true });
    });
    showProblems(diags, true);
    setStatus(diags.length ? 'Bereit · ' + diags.length + ' Hinweis' + (diags.length === 1 ? '' : 'e') : 'Bereit', diags.length ? '' : 'is-ok');
  }

  function paint(node) {
    const existing = host.firstElementChild;
    if (!existing) {
      host.innerHTML = '';
      host.appendChild(SS.vdom.mount(node));
      return;
    }
    if (existing.__v && existing.__v.tag !== node.tag) {
      const fresh = SS.vdom.mount(node);
      host.replaceChild(fresh, existing);
      return;
    }
    const scrolls = snapshotScroll(host);
    try {
      SS.vdom.patch(existing, node);
    } catch (err) {
      const fresh = SS.vdom.mount(node);
      host.replaceChild(fresh, existing);
    }
    restoreScroll(host, scrolls);
  }

  function snapshotScroll(root) {
    const nodes = root.querySelectorAll('*');
    const out = [];
    for (let i = 0; i < nodes.length; i++) {
      if (nodes[i].scrollTop > 0 || nodes[i].scrollLeft > 0) {
        out.push({ i: i, top: nodes[i].scrollTop, left: nodes[i].scrollLeft });
      }
    }
    return out;
  }

  function restoreScroll(root, list) {
    if (!list.length) return;
    const nodes = root.querySelectorAll('*');
    for (let k = 0; k < list.length; k++) {
      const n = nodes[list[k].i];
      if (n) { n.scrollTop = list[k].top; n.scrollLeft = list[k].left; }
    }
  }

  function fail(title, message, diags) {
    noteTitle.textContent = title;
    noteText.textContent = message;
    noteEl.hidden = false;
    noteEl.classList.remove('is-hint');
    showProblems(diags, false);
    setStatus(title, 'is-error');
    renderTimeEl.textContent = '—';
  }

  function hideNote() {
    noteEl.hidden = true;
  }

  function setStatus(text, cls) {
    statusEl.textContent = text;
    statusEl.className = 'status' + (cls ? ' ' + cls : '');
  }

  function showProblems(list, ok) {
    lastDiagnostics = list || [];
    problemList.innerHTML = '';
    let visible = 0;
    lastDiagnostics.forEach(function (d) {
      if (d.hint) return;
      visible++;
    });
    if (!lastDiagnostics.length) {
      const li = document.createElement('li');
      li.className = 'empty';
      li.style.cursor = 'default';
      li.textContent = 'Keine Fehler. Die Vorschau läuft.';
      problemList.appendChild(li);
      problemCount.textContent = '0';
      problemsEl.className = 'problems is-ok';
      return;
    }
    if (ok) {
      const li = document.createElement('li');
      li.className = 'empty';
      li.style.cursor = 'default';
      li.textContent = 'Hinweise: diese Modifier werden ignoriert.';
      problemList.appendChild(li);
    }
    lastDiagnostics.forEach(function (d) {
      const li = document.createElement('li');
      if (d.hint) li.className = 'is-hint';
      const num = document.createElement('span');
      num.className = 'pline';
      num.textContent = d.line ? String(d.line) : '·';
      const msg = document.createElement('span');
      msg.className = 'pmsg';
      msg.textContent = d.message + (d.hint && d.line ? ' (Zeile ' + d.line + ')' : '');
      li.appendChild(num);
      li.appendChild(msg);
      if (!d.hint) {
        li.addEventListener('click', function () { jumpToLine(d.line); });
      }
      problemList.appendChild(li);
    });
    problemCount.textContent = String(visible || lastDiagnostics.length);
    problemsEl.className = 'problems' + (ok ? '' : ' is-error');
  }

  function jumpToLine(line) {
    if (!line) return;
    const lines = editor.value().split('\n');
    let pos = 0;
    for (let i = 0; i < Math.min(line - 1, lines.length); i++) pos += lines[i].length + 1;
    editor.focus();
    editor.input.setSelectionRange(pos, pos + (lines[line - 1] ? lines[line - 1].length : 0));
    const lineHeight = 20.5;
    editor.input.scrollTop = Math.max(0, (line - 4) * lineHeight);
    editor.refresh();
  }

  /* ---------------- device + zoom ---------------- */

  function setDevice(id) {
    if (!DEVICES[id]) return;
    state.device = id;
    localStorage.setItem(LS.device, id);
    deviceEl.setAttribute('data-device', id);
    $('#deviceName').textContent = DEVICES[id].name;
    const dims = document.querySelector('.preview-pane .file-tab .muted');
    if (dims) dims.textContent = DEVICES[id].w + ' × ' + DEVICES[id].h;
    $$('#deviceGroup button').forEach(function (b) {
      b.classList.toggle('active', b.getAttribute('data-device') === id);
    });
    applyZoom();
  }

  function applyZoom() {
    const d = DEVICES[state.device];
    const totalW = deviceEl.offsetWidth || (d.w + d.pad * 2);
    const totalH = deviceEl.offsetHeight || (d.h + d.pad * 2);
    const rect = stage.getBoundingClientRect();
    const fit = Math.min((rect.width - 28) / totalW, (rect.height - 28) / totalH, 1);
    const scale = state.zoomMode === 'fit' ? Math.max(0.18, fit) : state.zoomFactor;
    scaler.style.width = totalW + 'px';
    scaler.style.height = totalH + 'px';
    scaler.style.transform = 'scale(' + scale.toFixed(3) + ')';
    $('#zoomLabel').textContent = Math.round(scale * 100) + ' %';
    // keep scaled box centered inside the stage
    scaler.style.margin = '0';
  }

  function zoomStep(dir) {
    const d = DEVICES[state.device];
    const totalW = deviceEl.offsetWidth || (d.w + d.pad * 2);
    const totalH = deviceEl.offsetHeight || (d.h + d.pad * 2);
    const rect = stage.getBoundingClientRect();
    const fit = Math.min((rect.width - 28) / totalW, (rect.height - 28) / totalH, 1);
    const base = state.zoomMode === 'fit' ? fit : state.zoomFactor;
    const next = Math.round(Math.min(1.4, Math.max(0.25, base + dir * 0.1)) * 100) / 100;
    state.zoomMode = 'manual';
    state.zoomFactor = next;
    applyZoom();
  }

  function setScheme(scheme) {
    state.scheme = scheme;
    localStorage.setItem(LS.scheme, scheme);
    screen.setAttribute('data-scheme', scheme);
    $('#schemeBtn').setAttribute('aria-pressed', scheme === 'dark' ? 'true' : 'false');
  }

  function setTheme(theme) {
    state.theme = theme;
    localStorage.setItem(LS.theme, theme);
    document.documentElement.setAttribute('data-theme', theme);
    const meta = document.querySelector('meta[name="theme-color"]');
    if (meta) meta.setAttribute('content', theme === 'dark' ? '#0b0d10' : '#f6f6f7');
  }

  function setMobileView(view) {
    state.mobileView = view;
    localStorage.setItem(LS.view, view);
    app.setAttribute('data-mobile-view', view);
    $$('#mobileTabs button').forEach(function (b) {
      b.classList.toggle('active', b.getAttribute('data-view') === view);
    });
    if (view === 'preview') {
      requestAnimationFrame(function () { applyZoom(); });
    }
  }

  /* ---------------- splitter ---------------- */

  (function splitter() {
    const el = $('#splitter');
    let dragging = false;

    const saved = parseFloat(localStorage.getItem(LS.width));
    if (!isNaN(saved) && saved > 20 && saved < 75) {
      document.documentElement.style.setProperty('--code-width', saved + '%');
    }

    function setWidth(clientX) {
      const rect = workspace.getBoundingClientRect();
      const pct = Math.min(68, Math.max(26, ((clientX - rect.left) / rect.width) * 100));
      document.documentElement.style.setProperty('--code-width', pct.toFixed(2) + '%');
      localStorage.setItem(LS.width, pct.toFixed(2));
      applyZoom();
    }

    el.addEventListener('pointerdown', function (ev) {
      dragging = true;
      el.classList.add('dragging');
      el.setPointerCapture(ev.pointerId);
      ev.preventDefault();
    });

    el.addEventListener('pointermove', function (ev) {
      if (!dragging) return;
      setWidth(ev.clientX);
    });

    el.addEventListener('pointerup', function (ev) {
      dragging = false;
      el.classList.remove('dragging');
      try { el.releasePointerCapture(ev.pointerId); } catch (e) {}
      applyZoom();
    });

    el.addEventListener('dblclick', function () {
      document.documentElement.style.setProperty('--code-width', '47%');
      localStorage.setItem(LS.width, '47');
      applyZoom();
    });

    el.addEventListener('keydown', function (ev) {
      if (ev.key !== 'ArrowLeft' && ev.key !== 'ArrowRight') return;
      ev.preventDefault();
      const cur = parseFloat(getComputedStyle(workspace).getPropertyValue('--code-width')) || 47;
      const next = Math.min(68, Math.max(26, cur + (ev.key === 'ArrowLeft' ? -2 : 2)));
      document.documentElement.style.setProperty('--code-width', next + '%');
      localStorage.setItem(LS.width, String(next));
      applyZoom();
    });
  })();

  /* ---------------- examples ---------------- */

  function openExamples() {
    const grid = $('#examplesGrid');
    if (!grid.children.length) {
      SS.examples.forEach(function (ex) {
        const card = document.createElement('button');
        card.className = 'example-card';
        card.type = 'button';
        card.innerHTML = '<strong>' + ex.name + '</strong><span>' + ex.subtitle + '</span>';
        card.addEventListener('click', function () {
          loadExample(ex.id);
          closeModal('examplesModal');
        });
        grid.appendChild(card);
      });
    }
    openModal('examplesModal');
  }

  function loadExample(id) {
    const ex = SS.examples.filter(function (e) { return e.id === id; })[0];
    if (!ex) return;
    state.exampleId = id;
    runtime = new SS.Runtime();
    runtime.invalidate = function () { debounceRender(0); };
    editor.setValue(ex.code);
    localStorage.setItem(LS.code, ex.code);
    run(true);
    if (window.innerWidth < 900) setMobileView('preview');
    toast(ex.name + ' geladen');
  }

  function openModal(id) {
    const m = document.getElementById(id);
    if (!m) return;
    m.hidden = false;
    const close = m.querySelector('[data-close]');
    if (close && close.focus) close.focus();
  }

  function closeModal(id) {
    const m = document.getElementById(id);
    if (m) m.hidden = true;
  }

  /* ---------------- share ---------------- */

  function buildShareUrl() {
    const url = new URL(window.location.href);
    url.hash = 'c=' + enc(editor.value());
    return url.toString();
  }

  function share() {
    const url = buildShareUrl();
    const done = function (ok) {
      try { history.replaceState(null, '', '#c=' + enc(editor.value())); } catch (e) {}
      toast(ok ? 'Link kopiert (' + url.length + ' Zeichen)' : 'URL steht in der Adresszeile', 2600);
    };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(url).then(function () { done(true); }, function () { fallbackCopy(url, done); });
    } else {
      fallbackCopy(url, done);
    }
  }

  function fallbackCopy(text, done) {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.setAttribute('readonly', '');
    ta.style.position = 'fixed';
    ta.style.left = '-9999px';
    document.body.appendChild(ta);
    ta.select();
    let ok = false;
    try { ok = document.execCommand('copy'); } catch (e) { ok = false; }
    document.body.removeChild(ta);
    done(ok);
  }

  /* ---------------- docs ---------------- */

  const DOCS = [
    ['Layout', [
      '<code>VStack</code>, <code>HStack</code>, <code>ZStack</code> mit <code>spacing</code> und <code>alignment</code>',
      '<code>Spacer</code>, <code>Divider</code>, <code>ScrollView</code> (vertikal und horizontal)',
      '<code>LazyVStack</code>, <code>LazyHStack</code>, <code>LazyVGrid</code> mit <code>GridItem</code>',
      '<code>List</code>, <code>Form</code>, <code>Section</code>, <code>Group</code>'
    ]],
    ['Inhalt', [
      '<code>Text</code> mit String-Interpolation <code>\\(…)</code>',
      '<code>Image(systemName:)</code> als eingebaute Vektor-Symbole, <code>Image("Name")</code> als Platzhalter',
      '<code>Label</code>, <code>ProgressView</code>, <code>Rectangle</code>, <code>RoundedRectangle</code>, <code>Circle</code>, <code>Capsule</code>',
      '<code>LinearGradient</code> als Hintergrund'
    ]],
    ['Steuerung', [
      '<code>Button</code> mit Aktion, <code>buttonStyle</code> und <code>tint</code>',
      '<code>TextField</code>, <code>SecureField</code> mit <code>$binding</code>',
      '<code>Toggle</code>, <code>Slider</code> mit <code>in:</code> und <code>step:</code>',
      '<code>disabled()</code>'
    ]],
    ['Navigation', [
      '<code>NavigationStack</code> mit <code>navigationTitle</code>',
      '<code>NavigationLink</code> mit Ziel-View, Zurück-Knopf',
      '<code>TabView</code> mit <code>.tabItem { Label(…) }</code>'
    ]],
    ['Zustand und Logik', [
      '<code>@State</code> und <code>@Binding</code>, auch als Parameter eigener Views',
      '<code>if</code> / <code>else</code>, <code>ForEach</code> über Bereiche und Arrays',
      'Aktionen: Zuweisungen, <code>+=</code>, <code>-=</code>, einfache Rechnungen, <code>+</code> für Arrays',
      'Eigene Views als <code>struct</code> mit Eigenschaften und <code>body</code>'
    ]],
    ['Modifier', [
      '<code>padding</code>, <code>frame</code>, <code>background</code>, <code>foregroundStyle</code>',
      '<code>font</code>, <code>fontWeight</code>, <code>lineLimit</code>, <code>multilineTextAlignment</code>',
      '<code>cornerRadius</code>, <code>clipShape</code>, <code>overlay</code>, <code>opacity</code>',
      '<code>shadow</code>, <code>offset</code>, <code>scaleEffect</code>, <code>rotationEffect</code>',
      '<code>tint</code>, <code>buttonStyle</code>, <code>textFieldStyle</code>, <code>listStyle</code>',
      '<code>navigationTitle</code>, <code>tabItem</code>, <code>disabled</code>, <code>animation</code>'
    ]],
    ['Nicht unterstützt', [
      '<code>func</code>, <code>init()</code>, <code>extension</code>, Protokolle, Generics',
      '<code>Picker</code>, <code>Stepper</code>, <code>DatePicker</code>, <code>Menu</code>, <code>Grid</code>, <code>GeometryReader</code>',
      '<code>.sheet</code>, <code>.alert</code>, <code>.onAppear</code>-Logik, echte Animationen, <code>async</code>',
      'Bilder aus Dateien, eigene <code>Shape</code>-Pfade, <code>@Environment</code>, <code>@Observable</code>',
      'Mehrere Dateien, echte Swift-Bibliotheken, UIKit'
    ]],
    ['Grenzen', [
      'Kein Swift-Compiler: ein eigener Tokenizer, Parser und Renderer lesen den Code.',
      'Unbekannte SF-Symbole zeigen ein Platzhalter-Symbol. Bekannte Namen liegen als Vektor bei.',
      'Das Layout ist eine Nachbildung mit CSS Flex und Grid, nicht die echte SwiftUI-Engine.',
      'Beim Umschalten des Geräts bleibt der Zustand erhalten. Beim Laden eines Beispiels wird er zurückgesetzt.',
      'Fehler stoppen die Vorschau nicht: die letzte gültige Version bleibt stehen, die Meldung erscheint darunter.'
    ]]
  ];

  function buildDocs() {
    const body = $('#docsBody');
    let html = '';
    html += '<p>Ein einzelnes <code>struct ContentView: View</code> mit <code>var body: some View</code>. Die letzte View mit <code>body</code> wird angezeigt, <code>ContentView</code> hat Vorrang.</p>';
    html += '<div class="cols">';
    DOCS.forEach(function (group) {
      html += '<section><h3>' + group[0] + '</h3><ul>';
      group[1].forEach(function (item) { html += '<li>' + item + '</li>'; });
      html += '</ul></section>';
    });
    html += '</div>';
    body.innerHTML = html;
  }

  /* ---------------- boot ---------------- */

  function codeFromUrl() {
    const hash = window.location.hash || '';
    if (hash.indexOf('#c=') === 0) {
      const code = dec(hash.slice(3));
      if (code) return code;
    }
    return null;
  }

  function boot() {
    setTheme(state.theme);
    setScheme(state.scheme);
    setDevice(state.device);
    setMobileView(state.mobileView);
    buildDocs();

    const fromUrl = codeFromUrl();
    const stored = localStorage.getItem(LS.code);
    const initial = fromUrl || stored || SS.defaultCode;
    editor.setValue(initial);
    if (fromUrl) toast('Code aus dem Link geladen');

    runtime.invalidate = function () { debounceRender(0); };
    run(false);
    applyZoom();

    /* controls */
    $('#examplesBtn').addEventListener('click', openExamples);
    $('#docsBtn').addEventListener('click', function () { openModal('docsModal'); });
    $('#shareBtn').addEventListener('click', share);
    $('#themeBtn').addEventListener('click', function () { setTheme(state.theme === 'dark' ? 'light' : 'dark'); });
    $('#schemeBtn').addEventListener('click', function () {
      setScheme(state.scheme === 'dark' ? 'light' : 'dark');
    });
    $('#formatBtn').addEventListener('click', function () {
      const formatted = SS.formatSwift(editor.value());
      editor.setValue(formatted);
      localStorage.setItem(LS.code, formatted);
      run(true);
      toast('Eingerückt');
    });
    $('#resetBtn').addEventListener('click', function () {
      editor.setValue(SS.defaultCode);
      localStorage.setItem(LS.code, SS.defaultCode);
      runtime = new SS.Runtime();
      runtime.invalidate = function () { debounceRender(0); };
      run(true);
      toast('Beispiel zurückgesetzt');
    });
    $('#zoomIn').addEventListener('click', function () { zoomStep(1); });
    $('#zoomOut').addEventListener('click', function () { zoomStep(-1); });
    $('#zoomFit').addEventListener('click', function () {
      state.zoomMode = 'fit';
      applyZoom();
    });

    $$('#deviceGroup button').forEach(function (b) {
      b.addEventListener('click', function () { setDevice(b.getAttribute('data-device')); });
    });

    $$('#mobileTabs button').forEach(function (b) {
      b.addEventListener('click', function () {
        setMobileView(b.getAttribute('data-view'));
        if (b.getAttribute('data-view') === 'preview') applyZoom();
      });
    });

    $$('[data-close]').forEach(function (el) {
      el.addEventListener('click', function () { closeModal(el.getAttribute('data-close')); });
    });

    document.addEventListener('keydown', function (ev) {
      const meta = ev.metaKey || ev.ctrlKey;
      if (meta && (ev.key === 'k' || ev.key === 'K')) {
        ev.preventDefault();
        openExamples();
      } else if (meta && (ev.key === 's' || ev.key === 'S')) {
        if (document.activeElement !== editor.input) {
          ev.preventDefault();
          share();
        }
      } else if (ev.key === 'Escape') {
        closeModal('examplesModal');
        closeModal('docsModal');
      }
    });

    window.addEventListener('resize', function () {
      applyZoom();
    });

    if ('ResizeObserver' in window) {
      new ResizeObserver(function () { applyZoom(); }).observe(stage);
    }

    window.addEventListener('hashchange', function () {
      const code = codeFromUrl();
      if (code && code !== editor.value()) {
        editor.setValue(code);
        runtime = new SS.Runtime();
        runtime.invalidate = function () { debounceRender(0); };
        run(true);
      }
    });

    /* clock in the status bar */
    function tick() {
      const d = new Date();
      $('#clock').textContent = d.getHours() + ':' + String(d.getMinutes()).padStart(2, '0');
    }
    tick();
    setInterval(tick, 20000);

    /* service worker */
    if ('serviceWorker' in navigator) {
      window.addEventListener('load', function () {
        navigator.serviceWorker.register('sw.js').then(function (reg) {
          if (reg.waiting) {
            toast('Neue Version bereit. Seite neu laden.', 4000);
          }
          reg.addEventListener('updatefound', function () {
            const worker = reg.installing;
            if (!worker) return;
            worker.addEventListener('statechange', function () {
              if (worker.state === 'installed' && navigator.serviceWorker.controller) {
                toast('Neue Version installiert. Seite neu laden.', 4000);
              }
            });
          });
        }).catch(function () {});
      });
    }

    /* test hook */
    SS.app = {
      run: run,
      state: state,
      editor: editor,
      getRuntime: function () { return runtime; },
      resetRuntime: function () {
        runtime = new SS.Runtime();
        runtime.invalidate = function () { debounceRender(0); };
      },
      loadExample: loadExample,
      setDevice: setDevice,
      setScheme: setScheme,
      shareUrl: buildShareUrl,
      compute: function (code) {
        const ast = SS.parse(code);
        return { diagnostics: ast.diagnostics };
      }
    };
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', boot);
  else boot();
})();
