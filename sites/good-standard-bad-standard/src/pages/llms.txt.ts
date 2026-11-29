import { respond } from "../lib/agent-catalog";

export function GET() {
  return respond(
    [
      "# Good Standard, Bad Standard",
      "",
      "> A community field guide to software standards, the tools that enforce them, and the evidence for adopting each practice.",
      "",
      "Choose a standard that matches the project language and goal. Open its Markdown guide for the adoption prompt, upstream documentation and package availability.",
      "",
      "## Catalog",
      "",
      "- [Community rubric, research and how to challenge a score](/about/)",
      "- [Rubric self-assessment](/standards/community-rubric/index.md)",
      "- [Reviewer compatibility kit](/compatibility/)",
      "- [Standards by category](/index.md)",
      "- [Structured records, commands, evidence scores and skill URLs](/catalog.json)",
      "- [Discover agent skills and verify their digests](/.well-known/agent-skills/index.json)",
      "",
    ].join("\n"),
    "text/plain",
  );
}
