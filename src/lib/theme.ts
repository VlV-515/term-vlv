/** Reads the Ayu tokens declared in `app.css`, so the terminal shares them. */
export const token = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim();

export function terminalTheme() {
  return {
    background: token('bg'),
    foreground: token('ink'),
    cursor: token('accent'),
    cursorAccent: token('bg'),
    selectionBackground: token('selection'),
    black: token('term-black'),
    red: token('removed'),
    green: token('string'),
    yellow: token('accent-ink'),
    blue: token('modified'),
    magenta: token('constant'),
    cyan: token('tag'),
    white: token('term-white'),
    brightBlack: token('muted'),
    brightRed: token('removed'),
    brightGreen: token('added'),
    brightYellow: token('accent-ink'),
    brightBlue: token('modified'),
    brightMagenta: token('constant'),
    brightCyan: token('tag'),
    brightWhite: token('ink'),
  };
}
