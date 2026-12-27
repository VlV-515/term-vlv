/** Shared state and every action. Components read it and call it. */
import { api, detail } from './api';
import { language, t, type Key } from './i18n.svelte';
import { defaults, readSettings, type Settings } from './settings';

export type Section = 'general' | 'about';

class App {
  settings = $state<Settings>({ ...defaults });
  /** Which part of the settings window is open. */
  section = $state<Section | null>(null);
  error = $state('');
  /** Saves go one after another, so the last choice is the one that stays. */
  #saving: Promise<void> = Promise.resolve();

  async start() {
    try {
      this.settings = readSettings(await api.loadSettings());
    } catch (error) {
      this.fail('loadFailed', error);
    }
    language.current = this.settings.language;
  }

  change(part: Partial<Omit<Settings, 'version'>>) {
    const previous = this.settings.language;
    this.settings = { ...this.settings, ...part };
    language.current = this.settings.language;
    const settings = $state.snapshot(this.settings);
    this.#saving = this.#saving.then(() => api.saveSettings(settings)).catch((error) => this.fail('saveFailed', error));
    if (previous !== settings.language) api.setMenuLanguage(settings.language === 'es').catch((error) => this.fail('menuFailed', error));
  }

  menu(id: string) {
    if (id === 'about') this.section = 'about';
    if (id === 'settings') this.section = 'general';
  }

  openUrl(url: string) {
    api.openUrl(url).catch((error) => this.fail('linkFailed', error));
  }

  fail(key: Key, error: unknown) {
    this.error = t(key, { detail: detail(error) });
  }
}

export const app = new App();
