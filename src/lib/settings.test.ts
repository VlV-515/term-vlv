import { expect, test } from 'vitest';
import { messages } from './i18n.svelte';
import { defaults, readSettings } from './settings';

test('a first run, or a damaged file, gives the default settings', () => {
  for (const saved of [null, undefined, 'text', 7, [], {}]) expect(readSettings(saved)).toEqual(defaults);
});

test('known values are kept and the rest are replaced', () => {
  expect(readSettings({ version: 1, language: 'es', theme: 'blue', fontSize: 99, notify: false, autoUpdate: false, extra: 1 })).toEqual({ ...defaults, language: 'es', fontSize: 24, notify: false, autoUpdate: false });
});

test('every text exists in both languages, with the same holes', () => {
  const holes = (text: string) => (text.replace(/\{\{.*?\}\}/g, '').match(/\{\w+\}/g) ?? []).sort();
  for (const [key, [en, es]] of Object.entries(messages)) {
    expect(en && es, key).toBeTruthy();
    expect(holes(es), key).toEqual(holes(en));
  }
});
