const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const web = path.resolve(__dirname, '..');
const context = vm.createContext({ window: {} });
for (const name of ['lexer', 'parser', 'vdom', 'runtime', 'examples']) {
  vm.runInContext(fs.readFileSync(path.join(web, 'js', `${name}.js`), 'utf8'), context, { filename: `${name}.js` });
}
const SS = context.window.SS;

function walk(node, visit) {
  if (!node) return;
  visit(node);
  for (const child of node.children || []) walk(child, visit);
}
function texts(root) {
  const values = [];
  walk(root, node => { if (node.type === 'text') values.push(node.text); });
  return values;
}

for (const example of SS.examples) {
  test(`example: ${example.id} parses and renders without diagnostics`, () => {
    const parsed = SS.parse(example.code);
    assert.equal(parsed.diagnostics.length, 0, JSON.stringify(parsed.diagnostics));
    const result = SS.renderProgram(parsed, new SS.Runtime());
    assert.equal(result.warnings.length, 0, JSON.stringify(result.warnings));
    assert.equal(result.node.type, 'el');
    assert.ok(texts(result.node).length > 0);
  });
}

test('state mutation survives rerender', () => {
  const source = String.raw`struct ContentView: View {
    @State var count = 0
    var body: some View {
      VStack {
        Text("Count: \(count)")
        Button("Add") { count += 1 }
      }
    }
  }`;
  const parsed = SS.parse(source);
  assert.equal(parsed.diagnostics.length, 0);
  const runtime = new SS.Runtime();
  const render = () => SS.renderProgram(parsed, runtime).node;
  const root = render();
  assert.ok(texts(root).includes('Count: 0'));
  let button;
  walk(root, node => { if (node.handlers?.click) button = node; });
  assert.ok(button, 'the button should expose an interaction');
  button.handlers.click();
  assert.ok(texts(render()).includes('Count: 1'));
});

test('malformed string reports a source-position diagnostic', () => {
  const broken = SS.parse('struct ContentView: View { var body: some View { Text("unfinished) } }');
  assert.ok(broken.diagnostics.length > 0);
  assert.ok(broken.diagnostics.every(d => d.line >= 1 && d.col >= 1));
});

test('PWA manifest and precache references are present', () => {
  const manifest = JSON.parse(fs.readFileSync(path.join(web, 'manifest.webmanifest'), 'utf8'));
  for (const icon of manifest.icons) assert.ok(fs.existsSync(path.join(web, icon.src)), icon.src);
  const sw = fs.readFileSync(path.join(web, 'sw.js'), 'utf8');
  const precache = sw.match(/const ASSETS = \[([\s\S]*?)\];/)[1];
  for (const [, asset] of precache.matchAll(/'([^']+)'/g)) assert.ok(fs.existsSync(path.join(web, asset)), asset);
  for (const icon of manifest.icons) assert.ok(precache.includes(`'./${icon.src}'`), `icon missing from precache: ${icon.src}`);
});

function worker() {
  const handlers = {};
  const deleted = [];
  const cached = new Map();
  const origin = 'https://example.org';
  const self = {
    location: { origin },
    addEventListener(name, callback) { handlers[name] = callback; },
    skipWaiting() {}, clients: { claim() {} }
  };
  const caches = {
    keys: async () => ['swiftstudio-old', 'other-project', 'swiftstudio-v3'],
    delete: async key => deleted.push(key),
    open: async () => ({
      addAll: async items => items.forEach(item => cached.set(item.url, item.cache)),
      match: async key => cached.get(key)
    })
  };
  const Request = class { constructor(url, options) { Object.assign(this, {url}, options); } };
  const fetch = async () => { throw new Error('offline'); };
  vm.runInNewContext(fs.readFileSync(path.join(web, 'sw.js'), 'utf8'), { self, caches, URL, Request, fetch });
  const run = (name, request) => {
    let promise;
    const save = value => { promise = value; };
    handlers[name]({ request, waitUntil: save, respondWith: save });
    return promise;
  };
  return { run, deleted, cached, origin };
}

test('install refreshes assets and activation only deletes obsolete app caches', async () => {
  const { run, cached, deleted } = worker();
  await run('install');
  assert.equal(cached.get('./js/examples.js'), 'reload');
  await run('activate');
  assert.deepEqual(deleted, ['swiftstudio-old']);
});

test('offline navigation can use the installed index or root document', async () => {
  const { run, cached, origin } = worker();
  const navigate = () => run('fetch', { method: 'GET', url: origin + '/demo', mode: 'navigate' });
  cached.set('./index.html', 'index');
  cached.set('./', 'root');
  assert.equal(await navigate(), 'index');
  cached.delete('./index.html');
  assert.equal(await navigate(), 'root');
});

test('service worker ignores cross-origin requests and writes', () => {
  const { run, origin } = worker();
  assert.equal(run('fetch', { method: 'GET', url: 'https://other.example/test' }), undefined);
  assert.equal(run('fetch', { method: 'POST', url: origin + '/save' }), undefined);
});
