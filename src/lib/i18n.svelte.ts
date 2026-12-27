/** Interface texts: `key: [English, Spanish]`. The native menu has its own in `menu.rs`. */
import type { Language as Code } from './settings';

export const messages = {
  settings: ['Settings', 'Ajustes'],
  close: ['Close', 'Cerrar'],
  'section.general': ['General', 'General'],
  'section.about': ['About', 'Acerca de'],
  language: ['Language', 'Idioma'],
  theme: ['Theme', 'Tema'],
  'theme.dark': ['Dark', 'Oscuro'],
  'theme.light': ['Light', 'Claro'],
  'theme.system': ['System', 'Sistema'],
  tagline: ['Your tabs, your servers, your files. One window.', 'Tus pestañas, tus servidores, tus archivos. Una ventana.'],
  version: ['Version {version}', 'Versión {version}'],
  profile: ['GitHub profile', 'Perfil de GitHub'],
  source: ['Source code', 'Código fuente'],
  license: ['MIT License', 'Licencia MIT'],
  createdBy: ['Created by VlV', 'Creado por VlV'],
  copyright: ['© 2026 VlV. Free and open source.', '© 2026 VlV. Gratis y de código abierto.'],
  soon: ['The terminal arrives in the next step.', 'La terminal llega en la siguiente etapa.'],
  loadFailed: ['Your settings could not be read: {detail}', 'No se pudieron leer tus ajustes: {detail}'],
  saveFailed: ['Your settings could not be saved: {detail}', 'No se pudieron guardar tus ajustes: {detail}'],
  linkFailed: ['The link could not be opened: {detail}', 'No se pudo abrir el enlace: {detail}'],
  menuFailed: ['The menu could not be translated: {detail}', 'No se pudo traducir el menú: {detail}'],
} satisfies Record<string, [string, string]>;

export type Key = keyof typeof messages;

class Language {
  current = $state<Code>('en');
}
export const language = new Language();

export function t(key: Key, values: Record<string, string | number> = {}): string {
  const text = messages[key][language.current === 'es' ? 1 : 0];
  return text.replace(/\{(\w+)\}/g, (hole, name) => String(values[name] ?? hole));
}
