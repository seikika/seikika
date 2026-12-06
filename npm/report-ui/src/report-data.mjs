// The snapshot of a path-routed report, served once for every page (D01M8X6TNQA34YD06YRCKPH2WYX).
import { readFile } from "node:fs/promises";
import { dataFile } from "virtual:seikika-report";

export const prerender = true;

export async function GET() {
  return new Response(await readFile(dataFile), { headers: { "Content-Type": "application/json" } });
}
