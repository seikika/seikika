import { h } from "vue";
import "./review-board.css";

// These are links to the existing, executable stories. The fixture names remain in their
// Storybook IDs so existing shared links and the probe's interaction contracts keep working.
import sections from "./review-map.json";

export default { title: "Start here" };

export const ReviewMap = {
  render: () => ({
    setup: () => () => h("main", { class: "review-board" }, [
      h("header", { class: "review-intro" }, [
        h("p", { class: "review-eyebrow" }, "Seikika · design review"),
        h("h1", "Review the experience"),
        h("p", { class: "review-lede" }, "Start with a reader’s task, compare the states, then open a live story to try the interaction."),
        h("div", { class: "review-note" }, [
          h("strong", "How to review"),
          h("p", "Open a scenario and resize the browser or open the canvas in a separate tab. Check keyboard focus, content, and what happens next. These examples use controlled fixtures; they are not evidence of real user testing."),
        ]),
      ]),
      h("nav", { class: "review-journeys", "aria-label": "Review journeys" }, [
        h("h2", "Choose a journey"),
        h("ul", sections.map((section, index) => h("li", [
          // Storybook aims every link at the page around the canvas. This one stays inside it.
          h("a", { href: `#review-journey-${index + 1}`, target: "_self" }, [
            h("span", section.title),
            h("span", { class: "review-journey-count" }, `${section.scenarios.length} ${section.scenarios.length === 1 ? "scenario" : "scenarios"}`),
          ]),
        ]))),
      ]),
      ...sections.map((section, index) => h("section", { id: `review-journey-${index + 1}`, tabindex: "-1", class: "review-section", "aria-label": section.title }, [
        h("div", { class: "review-heading" }, [h("h2", section.title), h("p", section.purpose)]),
        h("div", { class: "review-grid" }, section.scenarios.map(item => h("article", { class: "review-card" }, [
          // A story that acts by itself would take the keyboard focus, even inside a preview.
          item.state === "preview" || item.state === "pending" || item.state === "recovery" || item.state === "error" || item.state === "interactive"
            ? h("div", { class: "review-preview review-replay" }, "Open this story to see the state and try its next step.")
            : h("div", { class: "review-preview", "aria-hidden": "true", inert: true }, [
                h("iframe", { title: `${item.name} preview`, src: `./iframe.html?id=${item.id}&viewMode=story`, loading: "lazy", tabindex: "-1" }),
              ]),
          h("div", { class: "review-card-copy" }, [
            h("p", { class: "review-card-note" }, `${item.note} · ${item.state}`),
            h("h3", item.name),
            h("a", { href: `./?path=/story/${item.id}`, target: "_top", "aria-label": `Open interactive story: ${item.name}` }, "Open interactive story →"),
          ]),
        ]))),
      ])),
      h("aside", { class: "review-gap" }, [
        h("h2", "Review coverage is still growing"),
        h("p", "The examples answer from fixtures, so no approval here reaches a real portal. Representative reader research remains open. The Storybook probe cannot establish that the experience works for real people."),
        h("a", { href: "./?path=/story/start-here--assessment-at-two-widths", target: "_top" }, "Compare an assessment at two widths →"),
      ]),
    ]),
  }),
};

// Each frame runs the real story independently; its viewport is the frame width, not a device emulator.
export const AssessmentAtTwoWidths = {
  render: () => ({
    setup: () => () => h("main", { class: "review-board" }, [
      h("header", { class: "review-intro" }, [
        h("p", { class: "review-eyebrow" }, "Seikika · design review"),
        h("h1", "Compare an assessment"),
        h("p", "Explore the same failed review at a wide and narrow viewport. Each frame is interactive and has independent navigation."),
        h("p", "On a narrow screen the frames stack, and the wide frame is constrained by the available space. Use the browser’s responsive tools for exact device dimensions."),
      ]),
      h("div", { class: "review-comparison" }, [
        ...[{ title: "Wide viewport", cls: "review-wide" }, { title: "Narrow viewport · up to 390px", cls: "review-narrow" }].map(frame =>
          h("section", { class: frame.cls }, [
            h("h2", frame.title),
            h("iframe", { title: frame.title + " assessment", src: "./iframe.html?id=pages-assessments--failed-review&viewMode=story" }),
          ])),
      ]),
    ]),
  }),
};
