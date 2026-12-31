// The Cloud costs page, and a block that shows one component's months, from the catalog's `cost`
// fields: `{seikika/cost-trend: {}}` in a page's sections.
// Plain JavaScript, served as it is. It asks the portal as its reader, so it adds up only the
// components that they may see.

const css = new CSSStyleSheet();
css.replaceSync(`
.cloud-costs { display: grid; gap: 20px; }
.cloud-costs-bar { display: flex; flex-wrap: wrap; align-items: end; gap: 16px 32px; }
.cloud-costs-bar label { display: grid; gap: 4px; }
.cloud-costs-total { font-size: var(--font-size-2xl); font-weight: var(--font-weight-bold); }
.cloud-costs-chart { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); max-inline-size: 48rem; }
.cloud-costs-month { display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: 1.4em 160px 1.6em; justify-items: center; padding: 0; border: 0; background: none; color: var(--muted); font: inherit; font-size: 12px; }
.cloud-costs-month span { visibility: hidden; white-space: nowrap; justify-self: center; color: var(--fg); }
.cloud-costs-month:is(:hover, :focus-visible, :last-child) span { visibility: visible; }
.cloud-costs-chart:is(:hover, :focus-within) .cloud-costs-month:last-child:not(:hover, :focus-visible) span { visibility: hidden; }
.cloud-costs-month i { align-self: end; inline-size: min(60%, 28px); min-block-size: 1px; border-radius: 4px 4px 0 0; background: var(--accent); }
.cloud-costs-month small { border-block-start: 1px solid var(--line); inline-size: 100%; text-align: center; font-size: inherit; }
.cloud-costs > * { min-inline-size: 0; }
.cloud-costs-scroll { overflow-x: auto; }
.cloud-costs table { inline-size: 100%; max-inline-size: 48rem; }
.cloud-costs :is(th, td).n { text-align: end; font-variant-numeric: tabular-nums; white-space: nowrap; padding-inline-end: 12px; }
@media (forced-colors: active) { .cloud-costs-month i { background: CanvasText; } }
`);

/** Make an element. Text always goes in as text, never as markup. */
function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

/** Everything of a kind that this reader may see, page by page. */
async function list(fetch, kind, signal) {
  const found = [];
  let cursor = "";
  do {
    const query = new URLSearchParams({ kind, limit: "1000", ...(cursor && { cursor }) });
    const answer = await fetch("/v1/entities?" + query, { signal });
    if (!answer.ok) throw new Error("The portal answered " + answer.status);
    const body = await answer.json();
    found.push(...body.items);
    cursor = body.next_cursor ?? "";
  } while (cursor);
  return found;
}

/** Every component that has a cost in a currency with a three-letter code. */
async function read(fetch, kind, signal) {
  const [components, groups] = await Promise.all([list(fetch, kind, signal), list(fetch, "Group", signal)]);
  const teams = new Map(groups.map(({ id, fields }) => [id, fields.title]));
  return components.filter(({ fields }) => fields.cost?.months?.length && /^[A-Z]{3}$/.test(fields.cost.currency))
    .map(({ id, fields }) => {
      const owner = fields.owner ?? "";
      return { id, title: fields.title ?? id, owner, team: teams.get(owner) ?? name(owner), ...fields.cost };
    });
}

const add = (rows, month) => rows.reduce((sum, row) => sum + (row.months.find(m => m.month === month)?.amount ?? 0), 0);
const name = ref => ref.slice(ref.indexOf(":") + 1).replace(/^default\//, "") || "No owner";

/** How amounts read in this currency, without cents. */
function amounts(locale, currency) {
  const format = new Intl.NumberFormat(locale, { style: "currency", currency, maximumFractionDigits: 0 });
  return value => format.format(value);
}

/** One bar for each month. Each is a button, so its amount can be read by keyboard and by touch. */
function bars(months, money) {
  const highest = Math.max(...months.map(m => m.amount), 1);
  const chart = el("div", { className: "cloud-costs-chart" }, ...months.map(({ month, amount }) => {
    const bar = el("i");
    bar.style.blockSize = Math.max(amount, 0) / highest * 100 + "%";
    const button = el("button", { type: "button", className: "cloud-costs-month" }, el("span", {}, money(amount)), bar, el("small", {}, month.slice(5)));
    button.setAttribute("aria-label", month + ": " + money(amount));
    return button;
  }));
  chart.setAttribute("role", "group");
  chart.setAttribute("aria-label", "Cost of each month");
  return chart;
}

function draw(root, rows, page, signal) {
  const currencies = [...new Set(rows.map(row => row.currency))].sort();
  const teams = [...new Map(rows.map(row => [row.owner, row.team]))].sort((a, b) => a[1].localeCompare(b[1]));
  const chosen = { team: page.query.team ?? "", currency: currencies.find(c => c === page.query.currency) ?? currencies[0] };
  const result = el("div", { className: "cloud-costs" });

  function choice(label, key, options) {
    const select = el("select", {}, ...options.map(([value, text]) => el("option", { value, selected: value === chosen[key] }, text)));
    select.addEventListener("change", () => {
      chosen[key] = select.value;
      // In the address, so that a link shows a colleague the same thing.
      page.setQuery({ team: chosen.team, currency: chosen.currency === currencies[0] ? "" : chosen.currency });
      show();
    }, { signal });
    return el("label", {}, label, select);
  }

  function show() {
    const money = amounts(page.locale, chosen.currency);
    const mine = rows.filter(row => row.currency === chosen.currency && (!chosen.team || row.owner === chosen.team));
    const months = [...new Set(mine.flatMap(row => row.months.map(m => m.month)))].sort().slice(-12);
    if (!months.length) return result.replaceChildren(el("p", {}, "Nothing here has a cost in " + chosen.currency + "."));
    const [before, latest] = [months.at(-2), months.at(-1)];
    const totals = months.map(month => add(mine, month));
    const change = (now, then) => then > 0 ? (now >= then ? "+" : "−") + Math.abs((now / then - 1) * 100).toFixed(0) + "%" : "New";
    const chart = bars(months.map((month, i) => ({ month, amount: totals[i] })), money);

    const line = (label, now, then) => el("tr", {}, el("td", {}, label), el("td", { className: "n" }, money(now)),
      el("td", { className: "n" }, before ? change(now, then) : ""));
    const table = (title, heading, lines) => el("section", {}, el("h3", {}, title), el("div", { className: "cloud-costs-scroll" }, el("table", {},
      el("thead", {}, el("tr", {}, el("th", { scope: "col" }, heading), el("th", { scope: "col", className: "n" }, latest),
        el("th", { scope: "col", className: "n" }, before ? "Since " + before : ""))),
      el("tbody", {}, ...lines.sort((a, b) => b.now - a.now).map(l => line(l.label, l.now, l.then))))));
    const link = id => el("a", { href: "#entity/" + encodeURIComponent(id) });
    const byTeam = [...new Map(mine.map(row => [row.owner, row.team]))].map(([owner, team]) => {
      const own = mine.filter(row => row.owner === owner);
      const label = owner ? link(owner) : el("span");
      label.append(team);
      return { label, now: add(own, latest), then: add(own, before) };
    });
    const byComponent = mine.map(row => {
      const label = link(row.id);
      label.append(row.title);
      return { label, now: add([row], latest), then: add([row], before) };
    });
    result.replaceChildren(
      el("p", {}, el("span", { className: "cloud-costs-total" }, money(totals.at(-1))), " in " + latest,
        before ? ", " + change(totals.at(-1), totals.at(-2)) + " since " + before : ""),
      chart,
      ...(chosen.team ? [] : [table("By team", "Team", byTeam)]),
      table("By component", "Component", byComponent),
    );
  }

  const bar = el("div", { className: "cloud-costs-bar" }, choice("Team", "team", [["", "All teams"], ...teams]));
  if (currencies.length > 1) bar.append(choice("Currency", "currency", currencies.map(c => [c, c])));
  root.replaceChildren(bar, result);
  show();
}

export default [{
  apiVersion: 2,
  target: "portal-page",
  id: "seikika/cloud-costs",
  mount(element, page, signal) {
    if (!document.adoptedStyleSheets.includes(css)) document.adoptedStyleSheets.push(css);
    const root = el("div", { className: "cloud-costs" }, el("p", {}, "Reading the costs…"));
    element.append(root);
    read(page.fetch, page.with.kind ?? "Component", signal).then(rows => {
      if (rows.length) draw(root, rows, page, signal);
      else root.replaceChildren(el("p", {}, "No component that you can see has a cost yet."));
    }).catch(error => {
      if (signal.aborted) return;
      console.warn("Cannot read the costs", error);
      root.replaceChildren(el("p", { role: "alert" }, "The costs could not be read. Reload the page to try again."));
    });
  },
}, {
  apiVersion: 2,
  target: "block",
  id: "seikika/cost-trend",
  requires: ["fields.cost"],
  mount(element, { fields: { cost }, locale }) {
    if (!cost.months?.length || !/^[A-Z]{3}$/.test(cost.currency)) return false;
    element.getRootNode().adoptedStyleSheets.push(css);
    element.append(bars(cost.months.slice(-12), amounts(locale, cost.currency)));
  },
}];
