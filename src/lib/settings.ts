/** What the settings file holds, and how to read one that is old or was edited by hand. */
export const LANGUAGES = ['en', 'es'] as const;
export const THEMES = ['dark', 'light', 'system'] as const;
export const FONT = { min: 9, max: 24, normal: 13 };

export type Language = (typeof LANGUAGES)[number];
export type Theme = (typeof THEMES)[number];

export interface Settings {
  version: 1;
  language: Language;
  theme: Theme;
  /** Text of the terminal, in pixels. */
  fontSize: number;
  /** Opens the tabs of the last time. */
  restore: boolean;
  notify: boolean;
  /** Asks before pasting several lines or `sudo`. */
  safePaste: boolean;
  /** Looks for new versions on opening and every six hours. */
  autoUpdate: boolean;
}

export const defaults: Settings = { version: 1, language: 'en', theme: 'dark', fontSize: FONT.normal, restore: true, notify: true, safePaste: true, autoUpdate: true };

export const clamp = (value: number, min: number, max: number) => Math.min(Math.max(value, min), max);
export const record = (value: unknown) => (typeof value === 'object' && value !== null ? value : {}) as Record<string, unknown>;

/** Values it does not know become the default ones. */
export function readSettings(saved: unknown): Settings {
  const from = record(saved);
  const pick = <T>(values: readonly T[], value: unknown, fallback: T) => (values.includes(value as T) ? (value as T) : fallback);
  const flag = (key: 'restore' | 'notify' | 'safePaste' | 'autoUpdate') => (typeof from[key] === 'boolean' ? from[key] : defaults[key]);
  return {
    version: 1,
    language: pick(LANGUAGES, from.language, defaults.language),
    theme: pick(THEMES, from.theme, defaults.theme),
    fontSize: Number.isFinite(from.fontSize) ? clamp(Math.round(from.fontSize as number), FONT.min, FONT.max) : defaults.fontSize,
    restore: flag('restore'),
    notify: flag('notify'),
    safePaste: flag('safePaste'),
    autoUpdate: flag('autoUpdate'),
  };
}
