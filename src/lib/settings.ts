/** What the settings file holds, and how to read one that is old or was edited by hand. */
export const LANGUAGES = ['en', 'es'] as const;
export const THEMES = ['dark', 'light', 'system'] as const;

export type Language = (typeof LANGUAGES)[number];
export type Theme = (typeof THEMES)[number];

export interface Settings {
  version: 1;
  language: Language;
  theme: Theme;
}

export const defaults: Settings = { version: 1, language: 'en', theme: 'dark' };

/** Values it does not know become the default ones. */
export function readSettings(saved: unknown): Settings {
  const from = (typeof saved === 'object' && saved !== null ? saved : {}) as Record<string, unknown>;
  const pick = <T>(values: readonly T[], value: unknown, fallback: T) => (values.includes(value as T) ? (value as T) : fallback);
  return {
    version: 1,
    language: pick(LANGUAGES, from.language, defaults.language),
    theme: pick(THEMES, from.theme, defaults.theme),
  };
}
