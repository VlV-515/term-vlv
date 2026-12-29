/** New versions of the app: looks for them, and installs one when the person asks. */
import { api, asError } from './api';
import { app } from './app.svelte';
import type { AppError } from './types';
import { isDue } from './update';

type Phase = 'idle' | 'checking' | 'latest' | 'found' | 'downloading' | 'ready' | 'installing';

class Updates {
  /** `latest`: the person asked, and there is nothing newer. `ready`: downloaded and verified. */
  phase = $state<Phase>('idle');
  /** The one waiting for the person, or empty. */
  version = $state('');
  /** Markdown. */
  notes = $state('');
  percent = $state(0);
  error = $state.raw<AppError | null>(null);
  busy = $derived(['checking', 'downloading', 'installing'].includes(this.phase));
  #last: number | null = null;

  /** Looks if it is time to. */
  tick() {
    if (!isDue(this.#last, Date.now())) return;
    this.#last = Date.now();
    void this.check(false);
  }

  /** Unless the person asked, it says nothing when there is none or it fails. */
  async check(asked = true) {
    // One already on its way is not looked for again.
    if (this.busy || this.phase === 'ready') return;
    if (asked) {
      this.phase = 'checking';
      this.error = null;
    }
    // Something the person started meanwhile goes first.
    const late = () => (asked ? this.phase !== 'checking' : this.busy || this.phase === 'ready');
    try {
      const found = await api.checkUpdate();
      if (late()) return;
      this.version = found?.version ?? '';
      this.notes = found?.notes ?? '';
      this.phase = found ? 'found' : asked ? 'latest' : 'idle';
      this.error = null;
    } catch (error) {
      if (!asked || late()) return;
      // What was found before is still good.
      this.phase = this.version ? 'found' : 'idle';
      this.error = asError(error);
    }
  }

  /** Downloads it if it is missing, asks about what is running, and restarts. */
  async install() {
    if (this.phase !== 'found' && this.phase !== 'ready') return;
    this.error = null;
    let back: Phase = this.phase;
    try {
      if (this.phase === 'found') {
        this.percent = 0;
        this.phase = 'downloading';
        await api.downloadUpdate(this.version, (percent) => (this.percent = percent));
        this.phase = back = 'ready';
        // Closed meanwhile: restarting now would be a surprise, so it waits.
        if (app.section !== 'updates') return;
      }
      await app.leave('restart', async () => {
        this.phase = 'installing';
        await api.installUpdate();
      });
    } catch (error) {
      this.phase = back;
      this.error = asError(error);
    }
  }
}

export const updates = new Updates();
app.checkUpdate = () => updates.check();
