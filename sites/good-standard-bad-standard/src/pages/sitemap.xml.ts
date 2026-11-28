import type { APIRoute } from "astro";
import { respond, routes, sortedEntries } from "../lib/agent-catalog";

export const GET: APIRoute = async ({ site, url }) => {
  const paths = [
    "/",
    "/about/",
    "/compatibility/",
    "/agents/",
    ...(await sortedEntries()).map(({ id }) => routes(id).html),
  ];
  const locations = paths.map((path) => {
    const href = new URL(path, site ?? url).href.replaceAll("&", "&amp;");
    return `  <url><loc>${href}</loc></url>`;
  });
  return respond(
    [
      '<?xml version="1.0" encoding="UTF-8"?>',
      '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',
      ...locations,
      "</urlset>",
      "",
    ].join("\n"),
    "application/xml",
  );
};
