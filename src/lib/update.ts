/** When to look for a new version, and its notes. */
const EVERY = 6 * 3_600_000;

/** Uses the clock, not a timer that sleeps with the Mac. A clock set back must not stop it. */
export const isDue = (last: number | null, now: number) => last === null || now < last || now - last >= EVERY;

/** The notes are Markdown, and are shown as plain text. */
export const plainNotes = (notes: string) => notes.replace(/^#+ /gm, '').replaceAll('**', '');
