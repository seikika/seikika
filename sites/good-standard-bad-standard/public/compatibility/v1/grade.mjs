import { readFileSync } from "node:fs";

const load = (name) =>
  JSON.parse(readFileSync(new URL(name, import.meta.url), "utf8"));

const statuses = new Set(["verified", "contrary", "unknown"]);

export function grade(candidate, expected) {
  if (!candidate || Array.isArray(candidate) || typeof candidate !== "object") {
    throw new Error("Submit a JSON object mapping case IDs to status strings.");
  }
  const extra = Object.keys(candidate).filter(
    (id) => !Object.hasOwn(expected, id),
  );
  if (extra.length) throw new Error("Unknown case IDs: " + extra.join(", "));
  for (const [id, status] of Object.entries(candidate)) {
    if (!statuses.has(status))
      throw new Error(
        "Invalid status for " + id + ". Use verified, contrary or unknown.",
      );
  }
  const mismatches = Object.entries(expected)
    .filter(([id, answer]) => candidate[id] !== answer)
    .map(([id, answer]) => ({
      id,
      submitted: candidate[id] ?? "missing",
      expected: answer,
    }));
  return {
    matched: Object.keys(expected).length - mismatches.length,
    total: Object.keys(expected).length,
    mismatches,
  };
}

if (import.meta.main) {
  try {
    const expected = load("expected.json");
    const argument = process.argv[2];
    if (argument === "--self-test") {
      const cases = load("cases.json");
      if (
        new Set(cases.map((item) => item.id)).size !== cases.length ||
        cases.length !== Object.keys(expected).length ||
        cases.some((item) => !statuses.has(expected[item.id]))
      ) {
        throw new Error("The case packet and answer key do not match.");
      }
      const reference = grade(expected, expected);
      const id = cases[0].id;
      const changed = grade(
        {
          ...expected,
          [id]: expected[id] === "verified" ? "unknown" : "verified",
        },
        expected,
      );
      if (
        reference.matched !== reference.total ||
        changed.mismatches.length !== 1 ||
        changed.mismatches[0].id !== id
      ) {
        throw new Error(
          "The grader did not detect the intentional disagreement.",
        );
      }
      console.log(
        reference.total +
          " reference cases matched; one altered answer detected.",
      );
    } else {
      if (!argument)
        throw new Error("Usage: node grade.mjs answers.json | --self-test");
      const result = grade(
        JSON.parse(readFileSync(argument, "utf8")),
        expected,
      );
      console.log(JSON.stringify(result, null, 2));
      if (result.mismatches.length) process.exitCode = 1;
    }
  } catch (error) {
    console.error(error.message);
    process.exitCode = 2;
  }
}
