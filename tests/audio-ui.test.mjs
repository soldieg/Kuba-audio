import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import '../docs/controles/shared/pt.js';
import '../docs/controles/shared/en.js';
import '../docs/controles/shared/audio-ui.js';

const read = path => readFileSync(new URL('../' + path, import.meta.url), 'utf8');

test('catalogs contain the same unique keys and all UI labels', () => {
  const { kuba_pt: pt, kuba_en: en } = globalThis;
  assert.deepEqual(Object.keys(pt).sort(), Object.keys(en).sort());
  for (const language of ['pt', 'en']) {
    const source = read('docs/controles/shared/' + language + '.js');
    const keys = [...source.matchAll(/^  "([^"]+)":/gm)].map(match => match[1]);
    assert.equal(new Set(keys).size, keys.length);
    const labels = globalThis['kuba_' + language];
    assert.equal(labels.gainNames.length, 8);
    for (const label of Object.values(labels).flat()) assert.ok(label.trim());
    for (const path of ['docs/controles/index.html', 'Kuba-Control-Android/app/src/main/assets/cuba_v4/index.html']) {
      for (const [, key] of read(path).matchAll(/data-(?:text|label|hint|alt)="([^"]+)"/g)) {
        assert.ok(labels[key], path + ' missing ' + key);
      }
    }
  }
});

test('English variants and Portuguese fallback apply accessible labels', () => {
  const node = { dataset: { label: 'transUp' }, setAttribute(key, value) { this[key] = value; } };
  globalThis.document = {
    documentElement: {},
    querySelectorAll: selector => selector === '[data-label]' ? [node] : []
  };
  try {
    for (const language of ['en', 'en-US', 'en-GB', 'pt-BR', 'es']) {
      const labels = KubaUI.localize(language);
      assert.equal(labels.connect, language.startsWith('en') ? 'Connect' : 'Conectar');
      assert.equal(node['aria-label'], labels.transUp);
    }
  } finally {
    delete globalThis.document;
  }
});

test('both interfaces clamp steps to the correct gain limits', () => {
  assert.equal(KubaUI.stepGain('anc', 3, 1), 3);
  assert.equal(KubaUI.stepGain('trans', 0, 1), 0);
  for (const kind of ['anc', 'trans']) {
    assert.equal(KubaUI.stepGain(kind, -30, -1), -30);
    assert.equal(KubaUI.stepGain(kind, -17.5, 1), -16.5);
  }
});

test('shared components preserve platform mode identifiers and gain limits', () => {
  class Element {
    dataset = {};
    children = [];
    append(...children) { this.children.push(...children); }
    replaceChildren(...children) { this.children = children; }
    setAttribute(name, value) { this[name] = value; }
  }
  const modes = new Element();
  const gains = new Element();
  globalThis.document = {
    createElement: () => new Element(),
    querySelector: selector => ({ '[data-modes]': modes, '[data-gains]': gains })[selector]
  };
  try {
    for (const native of [false, true]) {
      const buttons = KubaUI.mountControls({ native });
      const trans = native ? 'transparencia' : 'trans';
      assert.deepEqual(buttons.map(button => button.dataset.mode), ['normal', 'anc', trans]);
      KubaUI.selectMode(buttons, trans);
      assert.deepEqual(buttons.map(button => button['aria-pressed']), ['false', 'false', 'true']);
      assert.deepEqual(gains.children.map(row => row.dataset.kind), ['anc', 'trans']);
      const [ancRow, transRow] = gains.children;
      if (native) {
        assert.equal(ancRow.children[2].readOnly, true);
        assert.deepEqual(transRow.children[5].children.map(b => b.dataset.limit), ['-30', '0']);
      } else {
        assert.equal(ancRow.children[2].max, '3');
        assert.equal(transRow.children[2].max, '0');
      }
    }
  } finally {
    delete globalThis.document;
  }
});
