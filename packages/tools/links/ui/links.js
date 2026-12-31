// A page of links from the portal's settings, under their groups. Plain JavaScript, served as it is.

const css = new CSSStyleSheet();
css.replaceSync(`
.seikika-links ul { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 17rem), 1fr)); gap: 12px; margin: 0; padding: 0; list-style: none; }
.seikika-links li { padding: 12px 16px; border: 1px solid var(--line); border-radius: var(--radius-sm); background: var(--card); }
.seikika-links li p { margin: 4px 0 0; color: var(--muted); }
`);

function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

/** Only an address that opens a page. A `javascript:` one would run as the reader. */
function opens(link) {
  try {
    return ["http:", "https:"].includes(new URL(link.url, location.href).protocol);
  } catch {
    return false;
  }
}

export default [{
  apiVersion: 2,
  target: "portal-page",
  id: "seikika/links",
  mount(element, page) {
    if (!document.adoptedStyleSheets.includes(css)) document.adoptedStyleSheets.push(css);
    const groups = Map.groupBy(page.with.links.filter(link => link.title && opens(link)), link => link.group ?? "");
    element.className = "seikika-links";
    for (const [group, links] of groups) {
      if (group) element.append(el("h3", {}, group));
      element.append(el("ul", {}, ...links.map(link => el("li", {},
        el("a", { href: link.url }, link.title), ...(link.about ? [el("p", {}, link.about)] : [])))));
    }
    if (!groups.size) element.append(el("p", {}, "The portal's settings name no link yet."));
  },
}];
