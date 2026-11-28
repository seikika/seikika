import type { CollectionEntry } from "astro:content";

export function renderSkill(
  { id, data }: CollectionEntry<"standards">,
  origin: URL,
) {
  if (id.length > 64 || !/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(id)) {
    throw new Error(`Invalid Agent Skills directory name: ${id}`);
  }
  const description = `Use when adopting ${data.name} to assess this standard: ${data.standard}`;
  if (description.length > 1024)
    throw new Error(`Skill description too long: ${id}`);
  const packageUrl = data.package
    ? new URL(data.package.source, origin).href
    : undefined;
  const prompt =
    data.package && packageUrl
      ? data.prompt.replaceAll(data.package.source, packageUrl)
      : data.prompt;
  const lines = [
    "---",
    `name: ${id}`,
    `description: ${JSON.stringify(description)}`,
    "---",
    "",
    `# Apply ${data.name}`,
    "",
    data.description,
    "",
    "## Procedure",
    "",
    `1. Inspect the repository configuration and identify the files or targets covered by ${data.name}.`,
    `2. ${prompt}`,
    "3. Record the tool version, configuration, scope and findings. Explain any checks that could not run.",
    "4. Use the same invocation after changes and compare the evidence against the baseline.",
    "",
    `Refer to [the upstream documentation](${data.source}) for configuration and prerequisites.`,
  ];
  const guidance = data.evidence?.guidance;
  if (guidance?.status === "verified") {
    lines.push(
      "",
      "## Worked check",
      "",
      guidance.detail,
      "",
      `[Evidence and example](${guidance.source})`,
    );
  }
  if (data.command)
    lines.push("", "## Tool invocation", "", "```", data.command, "```");
  if (data.package)
    lines.push(
      "",
      "## Optional Seikika installation",
      "",
      `Package: [${data.package.name}](${packageUrl}).`,
      "",
      data.package.install,
    );
  return { description, body: lines.join("\n") + "\n" };
}
