---
"seikika": minor
---

A package can say which Seikika releases it works with

- `seikika: ">=0.25 <1.0"` in `seikika-package.yaml` now has an effect: a release outside the range refuses the package and names the range. `"0.25"` means 0.25 or later. Releases up to 0.23 ignore the key.
- **Check your packages:** the key was documented but ignored. A package that already states a range without this release no longer loads. Correct or remove the range.
- `seikika validate` warns about keys in `seikika-package.yaml` that have no effect.
