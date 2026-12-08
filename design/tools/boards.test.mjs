import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { boards } from './render.mjs';
import { OUT, boardsMd } from './boards.mjs';

test('boards.md is up to date with canvas.json (run node design/tools/boards.mjs)', () => {
  assert.equal(fs.existsSync(OUT) ? fs.readFileSync(OUT, 'utf8') : '', boardsMd());
});

test('every board is listed once, under a flow', () => {
  const md = boardsMd();
  for (const name of boards()) assert.equal(md.split(`](canvas/${name}.dc.html)`).length - 1, 1, name);
});
