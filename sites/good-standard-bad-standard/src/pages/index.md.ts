import { respond, routes, sortedEntries } from "../lib/agent-catalog";

export async function GET() {
  const groups = new Map<string, string[]>();
  for (const { id, data } of await sortedEntries()) {
    const group = groups.get(data.category) ?? [];
    group.push(
      `- [${data.name}](${routes(id).markdown}) — ${data.standard} (${data.languages.join(", ")})`,
    );
    groups.set(data.category, group);
  }
  const lines = [
    "# Good Standard, Bad Standard",
    "",
    "Find an engineering standard and open its guide for evidence, setup and an adoption prompt.",
    "",
  ];
  for (const [category, records] of [...groups].sort(([left], [right]) =>
    left.localeCompare(right, "en"),
  )) {
    lines.push(`## ${category}`, "", ...records, "");
  }
  return respond(lines.join("\n"), "text/markdown");
}
