import { enc } from "./href";
import { hrefTo } from "./nav";

// The scorecard's block sits elsewhere on the page (in the scores beside this header), so it is found by its link.
export function jumpToChecks(event: MouseEvent, name: string) {
  if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey || event.button !== 0) return;
  const scope = (event.currentTarget as HTMLElement).closest(".report-entity-details, .view, #report-body") ?? document;
  const row = [...scope.querySelectorAll<HTMLDetailsElement>("details.rc-row")].find(r => r.dataset.scorecard === name);
  if (row) {
    event.preventDefault();
    row.open = true;
    row.scrollIntoView({ behavior: "instant", block: "start" });
    row.querySelector<HTMLElement>("summary")?.focus({ preventScroll: true });
    return;
  }
  const href = hrefTo("scorecard/" + enc(name));
  const block = [...scope.querySelectorAll<HTMLElement>(".sc-block")].find(b => b.querySelector("h3 a")?.getAttribute("href") === href);
  if (!block) return;
  event.preventDefault();
  block.scrollIntoView({ behavior: "instant", block: "start" });
  const h = block.querySelector<HTMLElement>("h3 a");
  if (h) h.focus({ preventScroll: true });
}
