// The portal's own components. The default export is an array, and each entry says what it is.
// Nothing here is built: the portal serves this file to the browser as it stands.

function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

export default [
  {
    // A page of the portal, at #page/teams. seikika.yaml gives it its name and title.
    apiVersion: 2,
    target: "portal-page",
    id: "acme/teams",
    mount(element, page, signal) {
      const rows = el("tbody");
      const status = el("p", { role: "status" }, "Reading the teams…");
      element.append(status, el("table", {}, el("thead", {}, el("tr", {}, el("th", { scope: "col" }, "Team"), el("th", { scope: "col" }, "Components"))), rows));
      // `page.fetch` asks this portal as the reader, so it answers with what they may see.
      const list = async kind => {
        const answer = await page.fetch(`/v1/entities?kind=${kind}&limit=1000`, { signal });
        if (!answer.ok) throw new Error("the portal answered " + answer.status);
        return (await answer.json()).items;
      };
      Promise.all([list("Group"), list("Component")]).then(([teams, components]) => {
        status.textContent = `${page.num(teams.length)} teams own ${page.num(components.length)} components.`;
        rows.append(...teams.map(({ id, fields }) => el("tr", {},
          el("td", {}, el("a", { href: "#entity/" + encodeURIComponent(id) }, fields.title ?? id)),
          el("td", {}, String(components.filter(c => c.fields.owner === id).length)))));
      }).catch(error => { if (!signal.aborted) status.textContent = "The teams could not be read: " + error.message; });
    },
  },
  {
    // A block on an entity's page. seikika.yaml places it in a section and fills in its settings.
    apiVersion: 2,
    target: "block",
    id: "acme/owner-note",
    mount(element, { params }) {
      if (!params.owner) return false;
      element.append(el("p", {}, params.text));
    },
  },
];
