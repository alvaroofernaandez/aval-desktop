// List jargon in what a board draws (text nodes, aria/title/placeholder/alt, string literals in its logic).
// Usage: node design/tools/jargon.mjs <Name> [<Name>…]   (an aid for PLAIN.md, not a gate; exits 0)
import fs from 'node:fs';

const dir = new URL('../canvas', import.meta.url).pathname;
const TERMS = [
  ['ACP', /\bACP\b/], ['JSON', /\bJSON\b/i], ['RPC', /\bRPC\b/i], ['stdio', /\bstdio\b/i], ['socket', /\bsocket/i],
  ['PID', /\bPID\b/], ['schema', /\bschema/i], ['payload', /\bpayload/i], ['nonce', /\bnonce/i], ['UUID', /\bUUID/i],
  ['SHA/hash', /\bSHA(\d+|\b)|\bhash\b/], ['exit code', /\bexit( code)? ?\d|\bexit code/i], ['stdout/stderr', /\bstd(out|err)\b/i],
  ['PTY', /\bPTY\b/], ['tool call', /\btool[ _](call|use)/i], ['subagent', /\bsub-?agents?\b/i], ['ui.show', /\bui\.show\b/],
  ['context window', /\bcontext window/i], ['compact', /\b(auto-?)?compact(ion|ing|ed)?\b/i], ['worktree', /\bworktree/i],
  ['MCP', /\bMCP\b/], ['tokens', /\btokens?\b/i], ['daemon', /\bdaemon/i], ['translocated', /transloc/i],
  ['rate limit', /rate.?limit/i], ['ms', /\d\s?ms\b/], ['ISO date', /\b\d{4}-\d{2}-\d{2}T/], ['flag', /(^|\s)--[a-z][\w-]+/],
  ['env var', /\$[A-Z_]{3,}/], ['null/undefined', /\b(null|undefined|NaN)\b/], ['OK/Confirm/Submit', /^(OK|Confirm|Submit|Proceed|Yes|No)$/],
  ['Oops', /\boops\b/i], ['exclamation', /\w!(\s|$)/], ['session', /\bsessions?\b/i], ['diff', /\bdiffs?\b/i],
  ['subagente', /\bsubagentes?\b/i], ['sesión', /\bsesi(ón|ones)\b/i], ['compactar', /\bcompacta(r|ción|do|da)\b/i],
  ['ventana de contexto', /ventana de contexto/i], ['llamada a herramienta', /llamadas? (a|de) herramienta/i],
  ['english', /\b(the|and|you|your|with|this|that|from|into|isn't|can't|don't|won't|it's|wants|ago)\b/i],
  ['english', /^(Allow|Cancel|Settings|Open|Close|Show|Hide|Save|Delete|Remove|Done|Working|Waiting|Failed|Stopped|Copy|Send|Search|Update|Restart|Quit|Keep|New|Back|Next|Continue|Skip|Retry|Try|Reload|Add|Edit|Stop|Pause|Take over|Replay)\b/]
];
const SNAKE = /\b[a-z]+_[a-z_]+\b/;

const strip = (s) => s.replace(/\{\{[^}]*\}\}/g, ' ').replace(/&amp;/g, '&').replace(/&[a-z]+;/g, ' ').replace(/\s+/g, ' ').trim();
const cssish = (s) => /\$\{|\b(ease|linear|transform|opacity|transition)\b|cubic-bezier|rgba?\(|#[0-9a-f]{3,8}\b|\d+px|^[\w-]+:[^ ]|;\s*[\w-]+:/i.test(s) || /^[\w.-]+$/.test(s) && !/^[A-Z]/.test(s) && !/[A-Z]{2,}/.test(s);

for (const name of process.argv.slice(2)) {
  const src = fs.readFileSync(`${dir}/${name}.dc.html`, 'utf8');
  const logic = (src.match(/<script type="text\/x-dc"[\s\S]*?>([\s\S]*?)<\/script>/) || [, ''])[1];
  const tpl = src.replace(/<script[\s\S]*?<\/script>/g, '').replace(/<style[\s\S]*?<\/style>/g, '').replace(/<helmet>[\s\S]*?<\/helmet>/g, '');
  const pieces = [];
  for (const m of tpl.matchAll(/\b(aria-label|title|placeholder|alt)="([^"]*)"/g)) pieces.push(['attr', strip(m[2])]);
  for (const t of tpl.replace(/<[^>]+>/g, '\n').split('\n')) if (strip(t)) pieces.push(['text', strip(t)]);
  for (const m of logic.matchAll(/'((?:[^'\\\n]|\\.)*)'|"((?:[^"\\\n]|\\.)*)"|`((?:[^`\\]|\\.)*)`/g)) {
    const s = strip(m[1] ?? m[2] ?? m[3] ?? '');
    if (s && /[A-Za-z]/.test(s) && !cssish(s)) pieces.push(['str', s]);
  }
  const hits = new Map();
  for (const [kind, s] of pieces) {
    for (const [term, re] of TERMS) if (re.test(s)) (hits.get(term) || hits.set(term, []).get(term)).push(`${kind}: ${s.slice(0, 110)}`);
    if (s.includes(' ') && SNAKE.test(s)) (hits.get('snake_case') || hits.set('snake_case', []).get('snake_case')).push(`${kind}: ${s.slice(0, 110)}`);
  }
  const total = [...hits.values()].reduce((n, a) => n + a.length, 0);
  console.log(`${name}: ${total} hit(s) in ${pieces.length} strings`);
  for (const [term, list] of hits) {
    console.log(`  ${term} ×${list.length}`);
    for (const l of [...new Set(list)].slice(0, 4)) console.log(`    ${l}`);
  }
}
