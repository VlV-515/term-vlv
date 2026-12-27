/** Every action with a key. The native menu (`menu.rs`) has the same ids and keys and answers in
 * the app; only ⌘1 to ⌘9 are read here. In a browser all of them are. */
import type { Key } from './i18n.svelte';

export interface Shortcut {
  id: string;
  label: Key;
  /** As it is shown. */
  keys: string;
  code: string;
  shift?: boolean;
  alt?: boolean;
}

export const SHORTCUTS: Shortcut[] = [
  { id: 'palette', label: 'palette', keys: '⌘K', code: 'KeyK' },
  { id: 'tabs', label: 'toggleTabs', keys: '⌘B', code: 'KeyB' },
  { id: 'bookmarks', label: 'bookmarks', keys: '⇧⌘B', code: 'KeyB', shift: true },
  { id: 'favorites', label: 'favorites', keys: '⇧⌘F', code: 'KeyF', shift: true },
  { id: 'history', label: 'history', keys: '⇧⌘H', code: 'KeyH', shift: true },
  { id: 'servers', label: 'servers', keys: '⇧⌘S', code: 'KeyS', shift: true },
  { id: 'files', label: 'files', keys: '⇧⌘E', code: 'KeyE', shift: true },
  { id: 'add-bookmark', label: 'addBookmark', keys: '⌥⌘B', code: 'KeyB', alt: true },
  { id: 'new-tab', label: 'newTab', keys: '⌘T', code: 'KeyT' },
  { id: 'close', label: 'close', keys: '⌘W', code: 'KeyW' },
  { id: 'next-tab', label: 'nextTab', keys: '⇧⌘]', code: 'BracketRight', shift: true },
  { id: 'previous-tab', label: 'previousTab', keys: '⇧⌘[', code: 'BracketLeft', shift: true },
  { id: 'move-up', label: 'moveUp', keys: '⌥⌘↑', code: 'ArrowUp', alt: true },
  { id: 'move-down', label: 'moveDown', keys: '⌥⌘↓', code: 'ArrowDown', alt: true },
  { id: 'split-right', label: 'splitRight', keys: '⌘D', code: 'KeyD' },
  { id: 'split-down', label: 'splitDown', keys: '⇧⌘D', code: 'KeyD', shift: true },
  { id: 'next-pane', label: 'nextPane', keys: '⌘]', code: 'BracketRight' },
  { id: 'previous-pane', label: 'previousPane', keys: '⌘[', code: 'BracketLeft' },
  { id: 'find', label: 'findInTerminal', keys: '⌘F', code: 'KeyF' },
  { id: 'clear', label: 'clear', keys: '⌥⌘K', code: 'KeyK', alt: true },
  { id: 'bigger', label: 'bigger', keys: '⌘=', code: 'Equal' },
  { id: 'smaller', label: 'smaller', keys: '⌘-', code: 'Minus' },
  { id: 'normal-size', label: 'normalSize', keys: '⌘0', code: 'Digit0' },
  { id: 'settings', label: 'settings', keys: '⌘,', code: 'Comma' },
];

export const keysOf = (id: string) => SHORTCUTS.find((s) => s.id === id)?.keys ?? '';

/** `tab-1` to `tab-9`, or the id of a shortcut. */
export function shortcutOf(event: Pick<KeyboardEvent, 'metaKey' | 'ctrlKey' | 'shiftKey' | 'altKey' | 'code'>): string | null {
  if (!event.metaKey || event.ctrlKey) return null;
  const digit = /^Digit([1-9])$/.exec(event.code);
  if (digit && !event.shiftKey && !event.altKey) return `tab-${digit[1]}`;
  return SHORTCUTS.find((s) => s.code === event.code && !!s.shift === event.shiftKey && !!s.alt === event.altKey)?.id ?? null;
}
