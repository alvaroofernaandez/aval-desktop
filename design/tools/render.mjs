// Render a canvas board to static HTML without the canvas runtime: holes, <sc-if>, <sc-for> and
// <dc-import>, which renders the imported board inside a plain div as the runtime does.
// A still of one view: each board is mounted with its timers switched off, so a scene shows the
// state its componentDidMount sets and a tour stays on its first frame. No interaction.
// Usage: node design/tools/render.mjs <Board> [prop=value …] > out.html
import fs from 'node:fs';

const DIR = new URL('../canvas/', import.meta.url);
const HOLE = /\{\{\s*([\w.$]+)\s*\}\}/g;
const WHOLE = /^\{\{\s*([\w.$]+)\s*\}\}$/;
const cache = new Map();

// The runtime's base class: props as given, state starts as {}, setState merges.
class DCLogic {
  constructor(props) { this.props = props || {}; this.state = {}; }
  setState(s) { this.state = { ...this.state, ...(typeof s === 'function' ? s(this.state, this.props) : s) }; }
  forceUpdate() {}
}

export const boards = () => fs.readdirSync(DIR).filter((f) => f.endsWith('.dc.html')).map((f) => f.slice(0, -8)).sort();

export function board(name) {
  if (cache.has(name)) return cache.get(name);
  const src = fs.readFileSync(new URL(`${name}.dc.html`, DIR), 'utf8');
  const script = src.match(/<script type="text\/x-dc"((?:[^>']|'[^']*')*)>([\s\S]*?)<\/script>/);
  const spec = JSON.parse((script[1].match(/data-props='([^']*)'/) || [, '{}'])[1]);
  const x = src.match(/<x-dc>([\s\S]*)<\/x-dc>/)[1];
  const b = {
    name,
    spec,
    preview: spec.$preview || null,
    helmet: (x.match(/<helmet>([\s\S]*?)<\/helmet>/) || [, ''])[1].trim(),
    tpl: x.replace(/<helmet>[\s\S]*?<\/helmet>/, ''),
    Logic: new Function('DCLogic', `${script[2]}\n;return Component;`)(DCLogic)
  };
  cache.set(name, b);
  return b;
}

// Every theme times every option of the first other enum prop (scene, state, step…).
export function views(name) {
  const enums = Object.entries(board(name).spec).filter(([k, v]) => k !== '$preview' && v.editor === 'enum');
  const theme = enums.find(([k]) => k === 'theme');
  const other = enums.find(([k]) => k !== 'theme');
  const a = theme ? theme[1].options.map((o) => ({ theme: o })) : [{}];
  const b = other ? other[1].options.map((o) => ({ [other[0]]: o })) : [{}];
  return a.flatMap((x) => b.map((y) => ({ ...x, ...y })));
}

const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const unesc = (s) => s.replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&');

// missing collects paths that resolve to nothing; an <sc-if> passes null because undefined is just false there.
function look(scope, path, missing) {
  let v = scope;
  for (const k of path.split('.')) v = v?.[k];
  if (missing && (v === undefined || Number.isNaN(v))) missing.push(path);
  return v;
}

// A dc-import attribute is a string, unless its whole value is a hole: then it keeps its type.
// Kebab names become camelCase; name, style and hint-size are not props.
export function importProps(tag, scope, missing = []) {
  const props = {};
  for (const [, k, v] of tag.matchAll(/\s([\w-]+)="([^"]*)"/g)) {
    if (k === 'name' || k === 'style' || k === 'hint-size') continue;
    const key = k.replace(/-([a-z])/g, (_, c) => c.toUpperCase());
    const whole = v.match(WHOLE);
    props[key] = whole ? look(scope, whole[1], missing) : unesc(v).replace(HOLE, (_, p) => String(look(scope, p, missing) ?? ''));
  }
  return props;
}

// Holes, attributes and imports in a stretch of template with no <sc-if>/<sc-for> in it.
function flat(s, scope, ctx) {
  s = s.replace(/<dc-import\b[^>]*>\s*<\/dc-import>/g, (tag) => {
    const name = tag.match(/\sname="(\w+)"/)[1];
    const style = (tag.match(/\sstyle="([^"]*)"/) || [, ''])[1].replace(HOLE, (_, p) => esc(look(scope, p, ctx.missing) ?? ''));
    const html = renderInto(name, importProps(tag, scope, ctx.missing), ctx);
    return `<div class="sc-host" data-sc-name="${name}"${style ? ` style="${style}"` : ''}>${html}</div>`;
  });
  // A whole-value attribute keeps React's rules: functions and null go, false drops a plain attribute.
  s = s.replace(/(\s)([\w:-]+)="\{\{\s*([\w.$]+)\s*\}\}"/g, (_, sp, attr, p) => {
    const v = look(scope, p, ctx.missing);
    if (typeof v === 'function' || v == null) return '';
    if (typeof v === 'boolean' && !/^(aria|data)-/.test(attr)) return v ? `${sp}${attr}` : '';
    return `${sp}${attr}="${esc(v)}"`;
  });
  return s.replace(HOLE, (_, p) => {
    const v = look(scope, p, ctx.missing);
    return v == null || typeof v === 'function' ? '' : esc(v);
  });
}

function evalTpl(s, scope, ctx) {
  const open = /<(sc-if|sc-for)\b([^>]*)>/g;
  let out = '', pos = 0, m;
  while ((m = open.exec(s))) {
    const close = new RegExp(`<(/?)${m[1]}\\b[^>]*>`, 'g');
    close.lastIndex = open.lastIndex;
    let depth = 1, c;
    while (depth && (c = close.exec(s))) depth += c[1] ? -1 : 1;
    if (depth) throw new Error(`unclosed <${m[1]}>`);
    const inner = s.slice(open.lastIndex, c.index);
    out += flat(s.slice(pos, m.index), scope, ctx);
    if (m[1] === 'sc-if') {
      if (look(scope, m[2].match(/value="\{\{\s*([\w.$]+)\s*\}\}"/)[1], null)) out += evalTpl(inner, scope, ctx);
    } else {
      const as = m[2].match(/as="(\w+)"/)[1];
      for (const it of look(scope, m[2].match(/list="\{\{\s*([\w.$]+)\s*\}\}"/)[1], ctx.missing) || []) out += evalTpl(inner, { ...scope, [as]: it }, ctx);
    }
    pos = open.lastIndex = close.lastIndex;
  }
  return out + flat(s.slice(pos), scope, ctx);
}

function renderInto(name, props, ctx) {
  const b = board(name);
  if (b.helmet && !ctx.helmets.has(name)) ctx.helmets.set(name, b.helmet);
  const c = new b.Logic(props);
  mount(c);
  return evalTpl(b.tpl, c.renderVals(), ctx);
}

function mount(c) {
  if (!c.componentDidMount) return;
  const saved = [globalThis.setTimeout, globalThis.setInterval, globalThis.requestAnimationFrame];
  globalThis.setTimeout = globalThis.setInterval = globalThis.requestAnimationFrame = () => 0;
  try { c.componentDidMount(); } finally { [globalThis.setTimeout, globalThis.setInterval, globalThis.requestAnimationFrame] = saved; }
}

// The top board gets its prop defaults, as the canvas gives them; an imported board gets only its attributes.
export function render(name, props = {}) {
  const defaults = Object.fromEntries(Object.entries(board(name).spec).filter(([k, v]) => k !== '$preview' && v && 'default' in v).map(([k, v]) => [k, v.default]));
  const ctx = { missing: [], helmets: new Map() };
  const html = renderInto(name, { ...defaults, ...props }, ctx).trim();
  return { html, missing: ctx.missing, helmets: [...ctx.helmets.values()], preview: board(name).preview };
}

// A whole page at the board's preview size. Motion is frozen at its resting frame so a shot is repeatable.
export function page(name, props = {}) {
  const r = render(name, props);
  const { width = 1280, height = 820 } = r.preview || {};
  const label = [name, ...Object.values(props)].join(' · ');
  return `<!doctype html><html lang="es"><head><meta charset="utf-8"><title>${esc(label)}</title>
${r.helmets.join('\n')}
<style>*,*::before,*::after{animation-play-state:paused!important;animation-delay:-60s!important;transition:none!important;caret-color:transparent!important}</style>
</head><body style="margin:0;width:${width}px;height:${height}px;overflow:hidden">${r.html}</body></html>`;
}

if (process.argv[1] && import.meta.url === new URL(process.argv[1], 'file://').href) {
  const [name, ...pairs] = process.argv.slice(2);
  if (!name) throw new Error('usage: node design/tools/render.mjs <Board> [prop=value …]');
  process.stdout.write(page(name, Object.fromEntries(pairs.map((p) => p.split('=')))));
}
