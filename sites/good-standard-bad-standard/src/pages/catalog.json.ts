import { routes, sortedEntries } from "../lib/agent-catalog";
import { scoreFor } from "../lib/scores";

export async function GET() {
  const standards = (await sortedEntries()).map(({ id, data }) => ({
    id,
    ...data,
    package: data.package ?? null,
    score: scoreFor(id),
    links: routes(id),
  }));
  return Response.json({ version: 1, standards });
}
