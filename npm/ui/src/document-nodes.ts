import { defineComponent, h, type PropType, type VNodeChild } from "vue";
import CopyButton from "./components/CopyButton.vue";
import DocumentDiagram from "./diagrams";

/**
 * A node of a parsed page (crates/seikika-serve/src/capabilities/documents/markdown.rs). Pages are written by
 * anyone who can edit a repository, so this renderer builds only the elements it names below and
 * puts every string in a text node or a checked attribute. Never pass a page to `v-html`.
 */
export interface DocumentNode {
  type: string;
  children?: DocumentNode[];
  [property: string]: unknown;
}

/** Page anchors get a prefix, so a heading cannot take the id of one of the portal's own elements. */
export const anchorId = (id: string) => "doc-" + id;

export function documentHref(entity: string, page?: string, focus?: string) {
  const query = new URLSearchParams({ entity });
  if (page) query.set("page", page);
  if (focus) query.set("focus", focus);
  return "#docs?" + query;
}

/** Addresses a page may link to. The server checks them too; this is the last gate before the DOM. */
export function safeHref(value: unknown): string | undefined {
  return typeof value === "string" && /^(https?:\/\/|mailto:)/i.test(value) ? value : undefined;
}

const image = /^data:image\/(png|jpeg|gif|webp|avif|svg\+xml);base64,[A-Za-z0-9+/=]*$/;
const text = (value: unknown) => typeof value === "string" ? value : "";

export function plainText(nodes: DocumentNode[] = []): string {
  return nodes.map(node => text(node.text) || text(node.alt) || plainText(node.children)).join("");
}

interface Place { entity: string; page: string }

const SIMPLE: Record<string, string> = {
  paragraph: "p", quote: "blockquote", emphasis: "em", strong: "strong", strike: "s", item: "li",
};

function render(node: DocumentNode, place: Place): VNodeChild {
  const inner = () => (node.children ?? []).map(child => render(child, place));
  if (Object.hasOwn(SIMPLE, node.type)) return h(SIMPLE[node.type], inner());
  switch (node.type) {
    case "text": return text(node.text);
    case "code": return h("code", text(node.text));
    case "break": return h("br");
    case "rule": return h("hr");
    case "heading": {
      // The portal's own headings are above the page's, so its levels start one lower.
      const level = Math.min(6, Math.max(1, Number(node.level) || 1) + 1);
      return h("h" + level, { id: anchorId(text(node.id)), tabindex: -1 }, inner());
    }
    case "codeBlock":
      if (text(node.language) === "mermaid") return h(DocumentDiagram, { source: text(node.text) });
      return h("div", { class: "doc-code" }, [
        h("pre", { tabindex: 0, "data-language": text(node.language) || undefined }, h("code", text(node.text))),
        h("div", { class: "doc-code-copy" }, h(CopyButton, { text: text(node.text), what: "this block" })),
      ]);
    case "list":
      return node.ordered ? h("ol", { start: Number(node.start) || 1 }, inner()) : h("ul", inner());
    case "task":
      return h("input", { type: "checkbox", checked: node.done === true, disabled: true, "aria-label": node.done ? "Done" : "Not done" });
    case "link": {
      const external = safeHref(node.href);
      if (external) {
        const label = inner();
        if (node.image) label.unshift("Image: ");
        return h("a", { href: external, rel: "noopener noreferrer nofollow" }, plainText(node.children) ? label : [...label, external]);
      }
      if (node.page || node.focus) {
        return h("a", { href: documentHref(place.entity, text(node.page) || place.page, text(node.focus)) }, inner());
      }
      return inner();
    }
    case "image": {
      const src = text(node.src);
      return image.test(src) ? h("img", { src, alt: text(node.alt) }) : text(node.alt);
    }
    case "table": {
      const align = Array.isArray(node.align) ? node.align : [];
      const cells = (row: DocumentNode, tag: string) => (row.children ?? []).map((cell, at) => {
        const side = ["left", "center", "right"].includes(align[at]) ? "doc-" + align[at] : undefined;
        return h(tag, { class: side, scope: tag === "th" ? "col" : undefined }, (cell.children ?? []).map(child => render(child, place)));
      });
      const rows = node.children ?? [];
      return h("div", { class: "portal-table-wrap", role: "region", "aria-label": "Table", tabindex: 0 }, h("table", { class: "portal-table" }, [
        h("thead", rows.filter(row => row.type === "tableHead").map(row => h("tr", cells(row, "th")))),
        h("tbody", rows.filter(row => row.type === "tableRow").map(row => h("tr", cells(row, "td")))),
      ]));
    }
    case "admonition": {
      const kind = text(node.kind);
      const title = typeof node.title === "string" ? node.title : kind.charAt(0).toUpperCase() + kind.slice(1);
      const props = { class: "doc-note", "data-kind": kind };
      if (typeof node.open === "boolean") {
        return h("details", { ...props, open: node.open }, [h("summary", title), ...inner()]);
      }
      return h("div", { ...props, role: "note", "aria-label": title || kind }, [title ? h("p", { class: "doc-note-title" }, title) : null, ...inner()]);
    }
    case "footnoteRef":
      return h("sup", h("a", { href: documentHref(place.entity, place.page, "fn-" + text(node.name)) }, text(node.name)));
    case "footnote":
      return h("div", { class: "doc-footnote", id: anchorId("fn-" + text(node.name)), tabindex: -1 }, [h("sup", text(node.name)), " ", ...inner()]);
    default: return inner();
  }
}

/** Draws the nodes of a page, or of a description inside an API definition. */
export default defineComponent({
  name: "DocumentNodes",
  props: {
    nodes: { type: Array as PropType<DocumentNode[] | null>, default: null },
    entity: { type: String, default: "" },
    page: { type: String, default: "" },
  },
  setup: props => () => (props.nodes ?? []).map(node => render(node, props)),
});
