import { getCollection, type CollectionEntry } from "astro:content";
import { scoreFor } from "./scores";

type Entry = CollectionEntry<"standards">;

export async function sortedEntries() {
  const entries = await getCollection("standards");
  return entries.sort((a, b) => a.id.localeCompare(b.id, "en"));
}

export function routes(id: string) {
  const slug = encodeURIComponent(id);
  return {
    html: `/standards/${slug}/`,
    markdown: `/standards/${slug}/index.md`,
    skill: `/skills/${slug}/SKILL.md`,
  };
}

export function markdown(entry: Entry) {
  const { id, data } = entry;
  const { passed, total, unknown, contrary, rules, reviewedOn, rubricVersion } =
    scoreFor(id);
  const lines = [
    `# ${data.name}`,
    "",
    data.standard,
    "",
    data.description,
    "",
    `Category: ${data.category}`,
    `Languages: ${data.languages.join(", ")}`,
    "",
    "## Standard evidence",
    "",
    `Rubric v${rubricVersion} · ${passed}/${total} verified · ${unknown} unknown · ${contrary} contrary · reviewed ${reviewedOn}`,
    "",
    ...rules.flatMap((rule) => [
      `- **${rule.label}** (${rule.status}) — ${rule.evidence}${rule.reviewedOn ? ` Reviewed ${rule.reviewedOn}.` : ""}${rule.source ? ` [${rule.kind}](${rule.source})` : ""}`,
      ...(rule.status === "unknown"
        ? [
            `  - ${rule.question} [Contribute evidence](${rule.contributionUrl})`,
          ]
        : []),
      ...(rule.tests ?? []).map(
        (test) =>
          `  - ${test.harness}: ${test.result}. [Test result](${test.source})`,
      ),
    ]),
    "",
    "## Adoption",
    "",
    data.prompt,
  ];
  if (data.command)
    lines.push("", "### Tool command", "", "```", data.command, "```");
  if (data.package) {
    lines.push(
      "",
      "### Seikika package",
      "",
      `[${data.package.name}](${data.package.source})`,
      "",
      data.package.install,
    );
  } else {
    lines.push("", "Seikika package: no verified installation is listed.");
  }
  lines.push(
    "",
    "## References",
    "",
    `- [Tool documentation](${data.source})`,
    `- [Agent skill](${routes(id).skill})`,
    "",
  );
  return lines.join("\n");
}

export function respond(body: string, type: string) {
  return new Response(body, {
    headers: { "Content-Type": `${type}; charset=utf-8` },
  });
}
