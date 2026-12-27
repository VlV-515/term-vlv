/** Questions, menus and short messages. Any part of the app can ask for one. */
import type { Component } from 'svelte';
import { asError } from './api';
import { messages, t, type Key } from './i18n.svelte';

export interface Field {
  /** Shares its line with the next one. */
  half?: boolean;
  name: string;
  label: string;
  value?: string;
  hint?: string;
  /** With the letter of the terminal. */
  mono?: boolean;
  options?: { value: string; label: string }[];
}
export interface Question {
  title: string;
  text?: string;
  /** Shown as is, with the letter of the terminal. */
  code?: string;
  /** What was wrong with the answer before. */
  problem?: string;
  /** Shows the production mark. */
  production?: boolean;
  fields?: Field[];
  action: string;
  danger?: boolean;
  /** A second way to accept; the answer has `other: 'yes'`. */
  other?: string;
}
export type Answer = Record<string, string> | null;

export interface MenuItem {
  label: string;
  run: () => unknown;
  icon?: Component<{ size?: number }>;
  /** A color dot instead of an icon. */
  color?: string;
  key?: string;
  disabled?: boolean;
  danger?: boolean;
  checked?: boolean;
  /** Draws a line above. */
  divider?: boolean;
}
/** Rectangle the menu opens next to. A pointer has no size. */
export type Anchor = Pick<DOMRect, 'left' | 'right' | 'top' | 'bottom'>;

export interface Toast {
  id: number;
  text: string;
  detail?: string;
  error?: boolean;
}

export function errorText(error: unknown): string {
  const key = `error.${asError(error).code}`;
  return t(key in messages ? (key as Key) : 'error.unknown');
}

class UI {
  question = $state.raw<(Question & { answer: (answer: Answer) => void }) | null>(null);
  menu = $state.raw<{ items: MenuItem[]; anchor: Anchor; label: string } | null>(null);
  toasts = $state.raw<Toast[]>([]);
  #next = 0;
  /** Gives the keyboard back to the terminal. */
  refocus = () => {};

  ask(question: Question): Promise<Answer> {
    this.question?.answer(null);
    this.menu = null;
    const before = document.activeElement;
    return new Promise((resolve) => {
      this.question = {
        ...question,
        answer: (answer) => {
          this.question = null;
          resolve(answer);
          // After the question left the screen: back to where the person was.
          requestAnimationFrame(() => {
            if (this.question || (document.activeElement && document.activeElement !== document.body)) return;
            if (before instanceof HTMLElement && before !== document.body && before.isConnected) before.focus();
            else this.refocus();
          });
        },
      };
    });
  }

  async askName(title: string, value = '', action = t('save')): Promise<string | null> {
    const answer = await this.ask({ title, fields: [{ name: 'name', label: t('name'), value }], action });
    return answer?.name.trim() || null;
  }

  openMenu(event: MouseEvent, label: string, items: MenuItem[]) {
    event.preventDefault();
    event.stopPropagation();
    // The keyboard opens it without coordinates: then it goes next to the element.
    const { left, right, top, bottom } = (event.currentTarget as Element).getBoundingClientRect();
    const pointer = event.type === 'contextmenu' && (event.clientX || event.clientY);
    const anchor = pointer ? { left: event.clientX, right: event.clientX, top: event.clientY, bottom: event.clientY } : { left, right, top, bottom };
    this.menu = { items, anchor, label };
  }

  toast(text: string, options: Partial<Omit<Toast, 'id' | 'text'>> = {}) {
    const id = this.#next++;
    this.toasts = [...this.toasts.slice(-3), { id, text, ...options }];
    setTimeout(() => this.dismiss(id), options.error || options.detail ? 10_000 : 3000);
  }
  dismiss(id: number) {
    this.toasts = this.toasts.filter((toast) => toast.id !== id);
  }

  /** Shows an error of any call. */
  fail = (error: unknown) => {
    const { code, detail } = asError(error);
    if (code !== 'stopped') this.toast(errorText(error), { error: true, detail });
  };
}
export const ui = new UI();
