import { expect, test } from 'vitest';
import { isDue, plainNotes } from './update';

test('it looks on opening and every six hours, also if the clock goes back', () => {
  const hour = 3_600_000;
  expect([null, 0, hour, 6 * hour, 7 * hour].map((last) => isDue(last, 6 * hour))).toEqual([true, true, false, false, true]);
});

test('notes are shown without the marks of Markdown', () => {
  expect(plainNotes('## New\n\n- **Tabs:** a # b')).toBe('New\n\n- Tabs: a # b');
});
