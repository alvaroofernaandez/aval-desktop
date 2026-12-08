import { test } from 'node:test';
import assert from 'node:assert/strict';
import { boards, importProps, render, views } from './render.mjs';

test('the canvas has 66 boards', () => {
  assert.equal(boards().length, 66);
});

test('a dc-import attribute is a string unless its whole value is a hole; kebab names become camelCase', () => {
  const tag = '<dc-import name="TitleBar" theme="{{th}}" tab="0" bell-open="{{bo}}" label="Hola {{who}}" hint-size="1280px,36px">';
  assert.deepEqual(importProps(tag, { th: 'light', bo: false, who: 'Ana' }), {
    theme: 'light',
    tab: '0',
    bellOpen: false,
    label: 'Hola Ana'
  });
});

test('views are every theme times every option of the first other enum prop', () => {
  assert.deepEqual(views('Usage'), [{ billing: 'subscription' }, { billing: 'api' }]);
  assert.equal(views('Session').length, 2 * 7);
  assert.deepEqual(views('Main'), [{}]);
});

test('every board renders in every view with no unresolved hole and no import left', () => {
  for (const name of boards()) {
    for (const props of views(name)) {
      const r = render(name, props);
      const at = `${name} ${JSON.stringify(props)}`;
      assert.deepEqual(r.missing, [], `${at}: unresolved holes`);
      assert.ok(!r.html.includes('<dc-import'), `${at}: dc-import left`);
      assert.ok(!r.html.includes('{{'), `${at}: hole left`);
      assert.ok(!/>[^<]*\b(undefined|NaN)\b[^<]*</.test(r.html), `${at}: undefined or NaN in text`);
    }
  }
});
