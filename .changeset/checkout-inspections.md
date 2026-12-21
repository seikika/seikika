---
"seikika": minor
"actions/report": minor
"pnpm-expo": major
"storybook": major
"github-actions": major
"file-size": minor
"pattern-count": minor
"service-inventory": minor
"service-catalog": minor
---

Packages now select their own measurements. Install the matching seikika-facts utility and runner.
The new Expo, Storybook and GitHub Actions packages use Node.js 22 or later.
Move Expo, Storybook and workflow globs into the package parameters. The new
sources are pnpm-expo, storybook and workflow-inventory. Keep older package pins
to retain existing source provenance. The workspace executable has retired.
