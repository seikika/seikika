---
"seikika": minor
"actions/report": minor
"pnpm-expo": minor
"storybook": minor
"github-actions": minor
"file-size": minor
"pattern-count": minor
"service-inventory": minor
"service-catalog": minor
---

Breaking change for checkout packages in 0.17. Packages now select their own measurements. Install the matching seikika-facts utility and runner.
The new Expo, Storybook and GitHub Actions packages use Node.js 22 or later.
Move Expo, Storybook and workflow globs into the package parameters. The new
sources are pnpm-expo, storybook and workflow-inventory. Keep older package pins
to retain existing source provenance. The workspace executable has retired.
