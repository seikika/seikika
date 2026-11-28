import { respond } from "../lib/agent-catalog";

export function GET() {
  return respond(
    [
      "# Good Standard, Bad Standard",
      "",
      "> A field guide to software development standards, the tools that enforce them, and their adoption through Seikika.",
      "",
      "Choose a standard that matches the project language and goal. Open its Markdown guide for the adoption prompt, upstream documentation and package availability.",
      "",
      "## Catalog",
      "",
      "- [Standards by category](/index.md)",
      "- [Structured records, commands, evidence scores and skill URLs](/catalog.json)",
      "- [Discover agent skills and verify their digests](/.well-known/agent-skills/index.json)",
      "",
    ].join("\n"),
    "text/plain",
  );
}
