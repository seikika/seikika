/** Keyboard movement for a tab list or radio group whose buttons are siblings in `keys` order, as
 * the WAI-ARIA Authoring Practices describe: Left and Right move to the previous and next button
 * (wrapping), Home and End to the ends. Only the selected button is in the Tab order
 * (`tabindex="0"`, the rest `-1`). Returns the key to select, after focusing its button, or
 * `undefined` for any other key, which is left alone. */
export function rove<T>(e: KeyboardEvent, keys: readonly T[], current: T): T | undefined {
  if (e.altKey || e.ctrlKey || e.metaKey) return undefined;
  const j = target(e.key, keys.indexOf(current), keys.length);
  if (j === undefined) return undefined;
  e.preventDefault();
  ((e.currentTarget as HTMLElement).parentElement?.children[j] as HTMLElement | undefined)?.focus();
  return keys[j];
}

/** The index a key moves to from `i` among `n` buttons, or `undefined` if the key does not move. */
function target(key: string, i: number, n: number): number | undefined {
  switch (key) {
    case 'Home': return 0;
    case 'End': return n - 1;
    case 'ArrowRight': return (i + 1) % n;
    case 'ArrowLeft': return (i - 1 + n) % n;
    default: return undefined;
  }
}
