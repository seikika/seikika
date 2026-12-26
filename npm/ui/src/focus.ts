import { nextTick } from "vue";

/**
 * Remember the control that the reader is using, before an answer removes or disables it.
 * The returned function gives the focus back once the page has changed: to that control, or else to
 * `next`, or else to the page's content. Without it the browser starts again at the top of the
 * document. It leaves the focus alone when the reader has moved it.
 */
export function holdFocus() {
  const from = document.activeElement;
  return async (next?: () => HTMLElement | null | undefined) => {
    await nextTick();
    if (from === document.body) return;
    for (const target of [from, next?.(), document.getElementById("report-body")]) {
      if (document.activeElement !== document.body && document.activeElement !== null && document.activeElement.isConnected
        && !(document.activeElement as HTMLButtonElement).disabled) return;
      if (target instanceof HTMLElement && target.isConnected) target.focus({ preventScroll: true });
    }
  };
}
