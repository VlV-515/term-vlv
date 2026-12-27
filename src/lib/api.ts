/** Calls to the Rust side. In a plain browser (`npm run dev`) sample answers replace them. */
import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { openUrl } from '@tauri-apps/plugin-opener';
import type { Settings } from './settings';

export interface Api {
  /** `null` the first time. */
  loadSettings(): Promise<unknown>;
  saveSettings(settings: Settings): Promise<void>;
  setMenuLanguage(spanish: boolean): Promise<void>;
  openUrl(url: string): Promise<void>;
  onMenu(run: (id: string) => void): Promise<UnlistenFn>;
}

const native: Api = {
  loadSettings: () => invoke('load_settings'),
  saveSettings: (settings) => invoke('save_settings', { settings }),
  setMenuLanguage: (spanish) => invoke('set_menu_language', { spanish }),
  openUrl: (url) => openUrl(url),
  onMenu: (run) => listen<string>('menu', (event) => run(event.payload)),
};

const browser: Api = {
  loadSettings: async () => JSON.parse(sessionStorage.getItem('settings') ?? 'null'),
  saveSettings: async (settings) => sessionStorage.setItem('settings', JSON.stringify(settings)),
  setMenuLanguage: async () => {},
  openUrl: async (url) => void window.open(url, '_blank', 'noopener'),
  onMenu: async () => () => {},
};

export const api: Api = isTauri() ? native : browser;

/** The text of an error from Rust (`{ code, detail }`), a plugin or JavaScript. */
export function detail(error: unknown): string {
  if (typeof error === 'object' && error !== null && 'detail' in error) return String(error.detail);
  return error instanceof Error ? error.message : String(error);
}
