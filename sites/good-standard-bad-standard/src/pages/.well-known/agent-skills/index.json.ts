import type { APIContext } from "astro";
import { createHash } from "node:crypto";
import { sortedEntries, routes } from "../../../lib/agent-catalog";
import { renderSkill } from "../../../lib/agent-skill";

export async function GET({ site, url }: APIContext) {
  const skills = (await sortedEntries()).map((entry) => {
    const { description, body } = renderSkill(entry, site ?? url);
    return {
      name: entry.id,
      type: "skill-md",
      description,
      url: routes(entry.id).skill,
      digest: "sha256:" + createHash("sha256").update(body).digest("hex"),
    };
  });
  return Response.json({
    $schema: "https://schemas.agentskills.io/discovery/0.2.0/schema.json",
    skills,
  });
}
