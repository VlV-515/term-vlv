/** Text to paste. An escape character could end the paste and run the rest. */
export const cleanPaste = (text: string) => text.replace(/\r\n?/g, '\n').replace(/[\x00-\x08\x0b-\x1f\x7f]/g, '');
/** Several lines, or something that asks for more permissions. */
export const isRisky = (text: string) => /\n/.test(text.trim()) || /(^|[\s;&|(])(sudo|doas)\s/.test(text);
