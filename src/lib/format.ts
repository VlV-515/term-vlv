import { language } from './i18n.svelte';

const locale = () => (language.current === 'es' ? 'es-MX' : 'en-US');
const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ['year', 31536000],
  ['month', 2592000],
  ['week', 604800],
  ['day', 86400],
  ['hour', 3600],
  ['minute', 60],
];

/** `seconds` is a Unix time. */
export function ago(seconds: number): string {
  const past = seconds - Date.now() / 1000;
  const [unit, size] = UNITS.find(([, size]) => Math.abs(past) >= size) ?? ['minute', 60];
  return new Intl.RelativeTimeFormat(locale(), { numeric: 'auto', style: 'short' }).format(Math.round(past / size), unit);
}
/** With the hour if it is of this year. */
export function date(seconds: number): string {
  const when = new Date(seconds * 1000);
  const recent = when.getFullYear() === new Date().getFullYear();
  const options: Intl.DateTimeFormatOptions = recent ? { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit', hour12: false } : { year: 'numeric', month: 'short', day: 'numeric' };
  return new Intl.DateTimeFormat(locale(), options).format(when);
}
export function size(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB', 'TB'];
  let value = bytes / 1000;
  let unit = 0;
  while (value >= 999.95 && unit < units.length - 1) {
    value /= 1000;
    unit++;
  }
  return `${value.toFixed(1)} ${units[unit]}`;
}
export function duration(ms: number): string {
  const seconds = Math.round(ms / 1000);
  if (seconds < 60) return `${seconds} s`;
  if (seconds < 3600) return `${Math.floor(seconds / 60)} min ${seconds % 60} s`;
  return `${Math.floor(seconds / 3600)} h ${Math.floor((seconds % 3600) / 60)} min`;
}
