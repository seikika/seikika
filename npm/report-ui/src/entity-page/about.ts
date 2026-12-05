/** The about block's words: its parameters (from `display.about`), else the kind's description. */
import type { BlockContext } from "./types";

const web = (url: unknown) => typeof url === "string" && /^https?:\/\//.test(url) ? url : undefined;

export function aboutOf(ctx: BlockContext, params: Record<string, unknown>): { text?: string; link?: string } {
  const text = typeof params.text === "string" && params.text.trim() ? params.text.trim() : ctx.data.kinds?.[ctx.kind]?.description?.trim();
  return { text, link: web(params.link) };
}
