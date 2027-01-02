import { defineComponent, h, ref, watch } from "vue";

export interface Drawing { src: string; width: number; height: number }

const TIMEOUT = 20_000;
let frame: Promise<Window> | undefined;
let asked = 0;

/** The frame that draws (src/diagram-frame.js), loaded with the first diagram. */
function drawer(): Promise<Window> {
  return frame ??= new Promise((resolve, reject) => {
    const element = document.createElement("iframe");
    element.setAttribute("sandbox", "allow-scripts");
    element.src = "/diagram";
    element.title = "Draws diagrams";
    element.setAttribute("aria-hidden", "true");
    element.tabIndex = -1;
    // Text is measured there, so it needs a size and cannot be `display: none`.
    element.className = "diagram-frame";
    function finish(loaded: boolean) {
      clearTimeout(timer);
      removeEventListener("message", ready);
      if (loaded && element.contentWindow) resolve(element.contentWindow);
      else {
        frame = undefined;
        element.remove();
        reject(new Error("The diagram renderer did not load"));
      }
    }
    function ready(event: MessageEvent) {
      if (event.source === element.contentWindow && typeof event.data?.ready === "boolean") finish(event.data.ready);
    }
    const timer = setTimeout(() => finish(false), TIMEOUT);
    addEventListener("message", ready);
    document.body.append(element);
  });
}

export async function draw(source: string): Promise<Drawing> {
  const target = await drawer();
  const id = ++asked;
  const svg = await new Promise<string>((resolve, reject) => {
    const timer = setTimeout(() => { removeEventListener("message", answer); reject(new Error("The diagram took too long to draw")); }, TIMEOUT);
    function answer(event: MessageEvent) {
      if (event.source !== target || event.data?.id !== id) return;
      clearTimeout(timer);
      removeEventListener("message", answer);
      if (typeof event.data.svg === "string") resolve(event.data.svg);
      else reject(new Error(String(event.data.problem)));
    }
    addEventListener("message", answer);
    target.postMessage({ id, source }, "*");
  });
  // An SVG image without its own size would take the whole column.
  const box = /viewBox="[-\d.]+ [-\d.]+ ([\d.]+) ([\d.]+)"/.exec(svg);
  return { src: "data:image/svg+xml," + encodeURIComponent(svg), width: Math.ceil(Number(box?.[1] ?? 600)), height: Math.ceil(Number(box?.[2] ?? 400)) };
}

/** A Mermaid block of a page: its drawing, with its source for readers who cannot see it. */
export default defineComponent({
  name: "DocumentDiagram",
  props: { source: { type: String, required: true } },
  setup(props) {
    const drawing = ref<Drawing | null>(null);
    const problem = ref("");
    watch(() => props.source, async (source, _, onCleanup) => {
      let current = true;
      onCleanup(() => { current = false; });
      drawing.value = null;
      problem.value = "";
      try {
        const made = await draw(source);
        if (current) drawing.value = made;
      } catch (error) {
        if (current) problem.value = (error as Error).message;
      }
    }, { immediate: true });
    const code = () => h("pre", { tabindex: 0, "data-language": "mermaid" }, h("code", props.source));
    return () => drawing.value
      ? h("figure", { class: "doc-diagram" }, [
        h("img", { ...drawing.value, alt: "Diagram, described by its source below" }),
        h("details", [h("summary", "Diagram source"), code()]),
      ])
      : h("div", [code(), problem.value ? h("p", { class: "sub" }, "This diagram could not be drawn: " + problem.value) : null]);
  },
});
