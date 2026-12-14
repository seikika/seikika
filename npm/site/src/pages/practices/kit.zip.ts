import { readFileSync } from "node:fs";

export function GET() {
  return new Response(readFileSync(".generated/kit.zip"), { headers: { "Content-Type": "application/zip" } });
}
