// Build the same downloadable recipe that is served as individual source files.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  cpSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const recipes = fileURLToPath(new URL("../public/recipes/", import.meta.url));
const temporary = mkdtempSync(join(tmpdir(), "lighthouse-recipe-"));
const filename = "lighthouse.tar.gz";
try {
  cpSync(join(recipes, "lighthouse"), join(temporary, ".lighthouse"), {
    recursive: true,
  });
  const archive = join(temporary, filename);
  execFileSync("tar", ["-czf", archive, "-C", temporary, ".lighthouse"], {
    stdio: "inherit",
  });
  const bytes = readFileSync(archive);
  const digest = createHash("sha256").update(bytes).digest("hex");
  writeFileSync(join(recipes, filename), bytes);
  writeFileSync(
    join(recipes, filename + ".sha256"),
    digest + "  " + filename + "\n",
  );
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
