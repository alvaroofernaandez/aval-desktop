import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { boards } from './render.mjs';

const tokens = JSON.parse(fs.readFileSync(new URL('../tokens.json', import.meta.url), 'utf8'));
const DIR = new URL('../canvas/', import.meta.url);

// A board palette is a `dark: { … }` or `light: { … }` literal of quoted values in its logic.
// One with a `cyan` key is the terminal (ANSI) palette; any other is checked against the UI colors.
function palettes() {
  const out = [];
  for (const board of boards()) {
    const src = fs.readFileSync(new URL(`${board}.dc.html`, DIR), 'utf8');
    for (const [, theme, body] of src.matchAll(/\b(dark|light)\s*:\s*\{([^{}]*)\}/g)) {
      const values = Object.fromEntries([...body.matchAll(/([\w$]+)\s*:\s*'([^']*)'/g)].map((m) => [m[1], m[2]]));
      out.push({ board, theme, group: 'cyan' in values ? 'ansi' : 'color', values });
    }
  }
  return out;
}

// rgba(0,0,0,0.60) and rgba(0, 0, 0, .60) are the same color.
const norm = (v) => v.toLowerCase().replace(/\s+/g, '').replace(/([(,])0\./g, '$1.');
const drifted = (board, path, value) =>
  tokens.drift.some((d) => d.path === path && norm(d.value) === norm(value) && d.boards.includes(board));

test('every board palette uses the token values, apart from the listed drift', () => {
  const off = [];
  for (const { board, theme, group, values } of palettes()) {
    for (const [key, value] of Object.entries(values)) {
      const want = tokens[group][theme][key];
      const path = `${group}.${theme}.${key}`;
      if (want !== undefined && norm(value) !== norm(want) && !drifted(board, path, value)) off.push(`${board} ${path} = ${value}, tokens say ${want}`);
    }
  }
  assert.deepEqual(off, []);
});

test('the drift list names only boards that still drift', () => {
  const seen = new Set();
  for (const { board, theme, group, values } of palettes()) {
    for (const [key, value] of Object.entries(values)) seen.add(`${board} ${group}.${theme}.${key} ${norm(value)}`);
  }
  const stale = tokens.drift.flatMap((d) => d.boards.filter((b) => !seen.has(`${b} ${d.path} ${norm(d.value)}`)).map((b) => `${b} ${d.path}`));
  assert.deepEqual(stale, []);
});

test('both themes define the same keys', () => {
  for (const group of ['color', 'ansi']) assert.deepEqual(Object.keys(tokens[group].light), Object.keys(tokens[group].dark), group);
});
