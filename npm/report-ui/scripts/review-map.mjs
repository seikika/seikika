// Validate navigation in the built Storybook. This checks declared coverage and links, not
// whether a story depicts its declared state or whether the design is usable.
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";

export function reviewMapProblems(sections, index) {
  const problems = [];
  const ids = new Set();
  const states = new Set();
  if (!Array.isArray(sections) || sections.length === 0) return ["The review map has no journeys."];
  for (const section of sections) {
    if (!section.title?.trim() || !section.purpose?.trim() || !section.scenarios?.length) {
      problems.push("Each journey needs a title, reader task, and scenarios.");
      continue;
    }
    for (const story of section.scenarios) {
      if (!story.id || !story.name?.trim() || !story.note?.trim() || !story.state?.trim()) {
        problems.push(`A scenario in ${section.title} is missing its story, label, context, or state.`);
        continue;
      }
      if (ids.has(story.id)) problems.push(`Duplicate review story: ${story.id}`);
      ids.add(story.id);
      states.add(story.state);
      if (index.entries?.[story.id]?.type !== "story") problems.push(`Story not found in build: ${story.id}`);
    }
  }
  for (const state of ["populated", "empty", "restricted", "unauthenticated", "unavailable", "error"]) {
    if (!states.has(state)) problems.push(`No declared ${state} scenario.`);
  }
  return problems;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const sections = JSON.parse(readFileSync(new URL("../stories/review-map.json", import.meta.url), "utf8"));
  const indexPath = resolve(process.argv[2] || "storybook-static/index.json");
  let indexText;
  try {
    indexText = readFileSync(indexPath, "utf8");
  } catch (error) {
    if (error?.code !== "ENOENT") throw error;
    console.error(`Storybook index not found: ${indexPath}`);
    process.exitCode = 1;
  }
  if (indexText !== undefined) {
    const index = JSON.parse(indexText);
    const problems = reviewMapProblems(sections, index);
    if (problems.length) { console.error(problems.join("\n")); process.exitCode = 1; }
    else console.log(`Review map: ${sections.length} journeys and ${sections.flatMap(s => s.scenarios).length} story links resolve.`);
  }
}
