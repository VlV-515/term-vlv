/** Dragging with the pointer. The window keeps the native drag for files that come from Finder. */

/** Follows the pointer from a press until its release, reporting the distance moved. */
export function followPointer(event: PointerEvent, move: (dx: number, dy: number) => void) {
  const handle = event.currentTarget as HTMLElement;
  const { clientX, clientY } = event;
  handle.setPointerCapture(event.pointerId);
  const onMove = (e: PointerEvent) => move(e.clientX - clientX, e.clientY - clientY);
  handle.addEventListener('pointermove', onMove);
  handle.addEventListener('lostpointercapture', () => handle.removeEventListener('pointermove', onMove), { once: true });
}

/** Where it would land: beside or inside the element with `data-drop="id"`. */
export interface Mark {
  id: string;
  where: 'before' | 'after' | 'inside';
}
interface Options {
  label: string;
  /** `at` goes from 0, the top of the element, to 1. */
  over: (id: string, at: number) => Mark | null;
  drop: (mark: Mark, event: PointerEvent) => void;
}

class Drag {
  now = $state.raw<{ label: string; x: number; y: number } | null>(null);
  mark = $state.raw<Mark | null>(null);

  /** Call it on `pointerdown`. A press without movement is still a click. */
  start(event: PointerEvent, { label, over, drop }: Options) {
    if (event.button !== 0 || (event.target as Element).closest('input, .side')) return;
    const { clientX, clientY } = event;
    const move = (e: PointerEvent) => {
      if (!this.now && Math.hypot(e.clientX - clientX, e.clientY - clientY) < 6) return;
      this.now = { label, x: e.clientX, y: e.clientY };
      const element = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-drop]');
      const box = element?.getBoundingClientRect();
      this.mark = element && box ? over(element.dataset.drop!, (e.clientY - box.top) / box.height) : null;
    };
    const end = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      removeEventListener('pointercancel', end);
      removeEventListener('keydown', key, true);
      this.now = this.mark = null;
    };
    const up = (e: PointerEvent) => {
      const { mark, now } = this;
      end();
      if (!now) return;
      // The release of a drag is not a click.
      const stop = (click: Event) => click.stopPropagation();
      addEventListener('click', stop, { capture: true, once: true });
      setTimeout(() => removeEventListener('click', stop, { capture: true }));
      if (mark) drop(mark, e);
    };
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || !this.now) return;
      e.preventDefault();
      e.stopPropagation();
      end();
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
    addEventListener('pointercancel', end);
    addEventListener('keydown', key, true);
  }
  /** Class of an element while something is over it. */
  over = (id: string) => (this.mark?.id === id ? `drop-${this.mark.where}` : '');
}
export const drag = new Drag();
