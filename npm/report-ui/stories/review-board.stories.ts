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
      ...sections.map(section => h("section", { class: "review-section", "aria-label": section.title }, [
        h("div", { class: "review-heading" }, [h("h2", section.title), h("p", section.purpose)]),
        h("div", { class: "review-grid" }, section.scenarios.map(item => h("article", { class: "review-card" }, [
          item.state === "preview" || item.state === "pending" || item.state === "recovery" || item.state === "error"
            ? h("div", { class: "review-preview review-replay" }, "Open this story to replay the interaction.")
            : h("div", { class: "review-preview", "aria-hidden": "true", inert: true }, [
                h("iframe", { title: `${item.name} preview`, src: `./iframe.html?id=${item.id}&viewMode=story`, loading: "lazy", tabindex: "-1" }),
              ]),
          h("div", { class: "review-card-copy" }, [
            h("p", { class: "review-card-note" }, item.note),
            h("h3", item.name),
            h("a", { href: `./?path=/story/${item.id}`, target: "_top", "aria-label": `Open interactive story: ${item.name}` }, "Open interactive story →"),
          ]),
        ]))),
      ])),
      h("aside", { class: "review-gap" }, [
        h("h2", "Review coverage is still growing"),
        h("p", "Real approval decisions and side-by-side small-screen comparisons need dedicated review stories. The Storybook probe checks rendered stories; it cannot establish that the experience works for real people."),
      ]),
    ]),
  }),
};
