import { ROLE, ROLE_ICON, type StandardRole } from "@seikika/ui/standard-role";
import { el, svg } from "./dom";

/** The chip a report row or page shows for one role. The word is in the accessible name. */
export function roleMark(role: StandardRole | null | undefined) {
  if (role !== "standard" && role !== "meta") return null;
  const copy = ROLE[role];
  const icon = svg(
    "svg",
    { width: 12, height: 12, viewBox: "0 0 12 12", "aria-hidden": "true" },
    ...ROLE_ICON[role].map(part => svg(part.tag, part.attrs)),
  );
  return el(
    "span",
    { className: "sk-role sk-role-" + role },
    icon,
    el("span", { textContent: copy.label }),
    el("span", { className: "sk-sr", textContent: ". " + copy.detail }),
  );
}

/** A note naming each role present in a list. One role still gets its sentence. */
export function roleNote(roles: readonly (StandardRole | null | undefined)[]) {
  const present = new Set(roles.filter((role): role is StandardRole => role === "standard" || role === "meta"));
  const shown = (["standard", "meta"] as const).filter(role => present.has(role));
  if (!shown.length) return null;
  const key = el("div", { className: "sk-role-key" });
  key.setAttribute("role", "note");
  key.setAttribute("aria-label", shown.length > 1 ? "Standards and meta-standards" : ROLE[shown[0]].label);
  for (const role of shown) key.append(el("p", {}, roleMark(role), el("span", { textContent: ROLE[role].detail })));
  return key;
}
