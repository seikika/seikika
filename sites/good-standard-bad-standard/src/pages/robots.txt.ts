import type { APIRoute } from "astro";
import { respond } from "../lib/agent-catalog";

export const GET: APIRoute = ({ site, url }) => {
  const sitemap = new URL("/sitemap.xml", site ?? url).href;
  return respond(
    `User-agent: *\nAllow: /\n\nSitemap: ${sitemap}\n`,
    "text/plain",
  );
};
