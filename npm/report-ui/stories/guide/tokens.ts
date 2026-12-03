// Token data for the guide, read from the DTCG source so the pages can never drift from it.
import light from "../../../design/tokens/seikika.tokens.json";
import dark from "../../../design/tokens/seikika.dark.tokens.json";

export interface Token { path: string; css: string; type: string; description: string; value: string; dark?: string }

type Node = Record<string, unknown> & { $type?: string; $value?: unknown; $description?: string };

function show(type: string, value: unknown): string {
  if (type === "color") return (value as { hex: string }).hex;
  if (type === "dimension" || type === "duration") { const v = value as { value: number; unit: string }; return v.value + v.unit; }
  if (type === "fontFamily") return (value as string[]).join(", ");
  if (type === "cubicBezier") return "cubic-bezier(" + (value as number[]).join(", ") + ")";
  if (type === "shadow") return (value as { offsetY: { value: number }; blur: { value: number } }[]).map(s => `y ${s.offsetY.value}px, blur ${s.blur.value}px`).join(" + ");
  return String(value);
}

/** Every token under a path such as `color` or `font.size`, in document order. */
export function tokens(path: string): Token[] {
  const pick = (doc: unknown) => path.split(".").reduce<unknown>((node, key) => (node as Record<string, unknown>)?.[key], doc) as Node | undefined;
  const out: Token[] = [];
  const walk = (node: Node, at: string[], darkNode?: Node) => {
    for (const [key, child] of Object.entries(node)) {
      if (key.startsWith("$") || !child || typeof child !== "object") continue;
      const c = child as Node;
      const d = darkNode?.[key] as Node | undefined;
      if ("$value" in c) {
        const type = c.$type ?? "";
        out.push({ path: [...at, key].join("."), css: "--" + [...at, key].join("-"), type, description: c.$description ?? "",
          value: show(type, c.$value), dark: d && "$value" in d ? show(type, d.$value) : undefined });
      } else walk(c, [...at, key], d);
    }
  };
  const root = pick(light);
  if (root) walk(root, path.split("."), pick(dark));
  return out;
}

const lum = (hex: string) => {
  const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255).map(c => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

/** WCAG 2 contrast ratio between two hex colors. */
export function contrast(a: string, b: string): number {
  const [x, y] = [lum(a), lum(b)].sort((m, n) => n - m);
  return (x + 0.05) / (y + 0.05);
}

/** The hex of one semantic color in a scheme. */
export function hex(name: string, scheme: "light" | "dark" = "light"): string {
  const doc = (scheme === "light" ? light : dark) as unknown as { color: Record<string, { $value: { hex: string } }> };
  return doc.color[name].$value.hex;
}
