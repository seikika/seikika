// Draws Mermaid diagrams for ../src/diagrams.ts, inside a frame that has no origin of its own: a
// diagram is written by whoever can edit a repository, and Mermaid builds HTML from it. Only the
// drawing leaves the frame, and the portal shows that as an image, which runs nothing.
/* global mermaid */
if (typeof mermaid === "undefined") {
  parent.postMessage({ ready: false }, "*");
} else {
  start();
}

function start() {
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    htmlLabels: false,
    flowchart: { htmlLabels: false },
    theme: "neutral",
    fontFamily: "system-ui, sans-serif",
  });
  let drawn = 0;
  addEventListener("message", async event => {
    if (event.source !== parent) return;
    const { id, source } = event.data;
    try {
      const { svg } = await mermaid.render("diagram-" + drawn++, source);
      parent.postMessage({ id, svg }, "*");
    } catch (error) {
      parent.postMessage({ id, problem: String(error?.message ?? error) }, "*");
    }
  });
  parent.postMessage({ ready: true }, "*");
}
