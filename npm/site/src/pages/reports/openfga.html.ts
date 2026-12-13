import { openFgaEdition, standalone } from "../../lib/report-edition.mjs";

export function GET() {
  return new Response(standalone(openFgaEdition()), {
    headers: { "Content-Type": "text/html; charset=utf-8" },
  });
}
