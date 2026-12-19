# What a good Seikika package looks like

*Status: Charter, measured by `packages/package-contract` (D01M95S4SCV0HFGRSW0WHZT89F4).*

This charter is about the box: what a package promises the portals that include it. It does not
cover what a standard should check. It does cover the shape every package's contract takes,
whatever tool it carries. [package-field-guides.md](./package-field-guides.md) covers how a package
is presented to operators, and [package-author-sdlc.md](./package-author-sdlc.md) covers how it is
tested and released. Both apply alongside this one.

**In one sentence:** a consumer writes only what they want measured, in their own words, and the
package can change everything else without asking them.

## 1. The contract is what consumers write and read

A package's public surface is everything a consumer's portal, dashboard, ratchet baseline or agent
can come to depend on. Hyrum's law applies: anything observable will be depended on, so the
surface must be small and stated.

| Part of the contract | Consumers depend on it through |
|---|---|
| Package name and version | `include:` pins and `seikika.lock` |
| Parameters: name, type, default, meaning | their `with:` block |
| Kind, field, scorecard and rule names | CEL in their own rules, saved queries, links, and the ratchet baseline, which keys results on them |
| The record shape the adapter emits | fixtures, other connectors' maps, and tools that read the NDJSON directly |
| Prerequisites: programs on `PATH`, minimum Seikika | their CI image and tool pins |
| What *unknown* means | how they read a result they could not measure |

Everything else is implementation: the adapter's language, its file names, its flags, how it walks
the tree, and the fragments' internal layout.

## 2. Principles

Each principle names the failure it prevents and how it is measured. *Measured* means the
`package-contract` scorecard checks it from files. *Judged* means the `package-contract-review`
rubric asks a reviewer.

| # | Principle | Prevents | How it is checked |
|---|---|---|---|
| P1 | **Hide the implementation.** Consumers never copy, name or choose an interpreter for a file the package ships. Fragments run the package's own code as `${seikika:package}/…`, and the lock pins it. | Rewriting the adapter in Rust or shell breaks every consumer's `with:` block; a copied script drifts from the pinned package. | Measured: `ships-its-own-code` (no shipped file named in a consumer example or a parameter default). Judged: `survives-a-rewrite`. |
| P2 | **Parameters name intent, not mechanism.** Ask for `stages: [maintainer:test]`, not `command: [python3, x.py, --stage, maintainer:test]`. Pass a command only when the consumer owns the program it runs, such as a lint tool or a readiness script they wrote. In that case, publish the record shape as the seam. | Consumer config that encodes the adapter's argv, so any change to flags is a breaking change. | Judged: `names-intent`. |
| P3 | **Every parameter is typed and described.** The description says what changes when you set it, not how it is used inside. | Consumers guessing, or reading fragments to find out. | Measured: `parameters-described`. |
| P4 | **Every parameter does something.** A declared parameter appears in a fragment, or is marked `deprecated:` with what replaces it. | Settings that silently do nothing, so consumers believe a check is configured when it is not. | Measured: `no-dead-parameters`. |
| P5 | **Safe defaults, few required values.** Including the package with only its required parameters gives a useful result. A threshold declares the direction it may move (`tighten:`). | Packages that need a page of configuration to say anything, and consumers who loosen a gate by accident. | Judged: `safe-defaults`. |
| P6 | **Change by adding.** A new parameter is optional. A rename keeps the old name working, marked `deprecated: <replacement>`, until the next major version. Removing or renaming a parameter, kind, field, scorecard or rule, or making a rule stricter at its level, is a major change; before 1.0, a minor one. The version is SemVer. | Upgrades that break a portal, or drop a baseline, without warning. | Measured: `semver-version`, `deprecations-point-forward`. Judged: `compatibility-stated`. |
| P7 | **Examples are runnable and match the contract.** Every `include:` example in the README and the public guide uses only declared parameters, and sets every required one. | Copy-paste setups that fail `seikika validate` on first use. | Measured: `examples-match-contract`. |
| P8 | **Declare what it needs and what it can't see.** The README names each program a job runs and the minimum Seikika. A missing input yields *unknown*, never a pass or a fail. | A CI job that passes because a tool was missing, or fails with an unexplained error. | Measured: `prerequisites-named`, for programs. Judged: `limits-stated`, and the minimum Seikika under `compatibility-stated`. |
| P9 | **Tested at the contract.** A test portal includes the package exactly as a consumer would, with fixtures that make every rule pass and fail (D71). The fixture is the adapter's real output, so it is also a contract test of the record shape. | A package that passes its own tests and breaks in a consumer. | Measured: `tested-at-contract`; meta-scoring's D71 rules. |
| P10 | **Taken out, it still works.** The adapter runs on its own with the same arguments and prints the same records (D01M7ZRAJT47W11X5X3FEJ6QTX8). | A tool that only works inside Seikika, so nobody can debug it alone. | Run the standalone adapter and compare its records with the consumer fixture. See `packages/package-contract/tests/test_inspect_packages.py` for one verified adapter. |

## 3. Recommendations beyond the checks

These are the author's own perspective, drawn from interface design practice. They are not yet
measured.

1. **Treat names as API.** Scorecard and rule names are keys in every consumer's
   `results.json`. Rename one only in a major version, and say so in the changelog.
2. **Let a package be included twice.** Take the connector, kind and scorecard names from
   parameters with defaults (`name`, `kind`), as `file-size` and `sarif` do. Two teams can then
   use it side by side in one portal without a collision.
3. **Prefer a deep interface.** A few parameters that each carry a decision beat many that
   each carry a flag (Ousterhout). If a parameter's description has to explain the adapter,
   the parameter belongs inside the package.
4. **Keep the record shape boring.** Flat records, stable field names and lists of strings make
   the adapter replaceable, because any language can print them. Version the shape with the
   package.
5. **Least privilege.** A package's job runs on the consumer's machine. Say what it reads, never
   write outside the output it is given, and never reach the network unless a parameter asks it
   to.
6. **Fail loudly at load, quietly at run.** Reject a bad `with:` value at `seikika validate`
   (unknown key, wrong type, weakened threshold); at run time, report *unknown* and the reason.

## 4. How this is measured

The `package-contract` package (`packages/package-contract`) reads each `seikika-package.yaml`,
its fragments, README and public guide, and prints one record per package. Its scorecard has three
levels:

| Level | Rules |
|---|---|
| Bronze: consumers can configure it correctly | `parameters-described`, `examples-match-contract`, `no-dead-parameters`, `semver-version` |
| Silver: the implementation is hidden | `ships-its-own-code`, `tested-at-contract` |
| Gold: upgrades and prerequisites are explicit | `prerequisites-named`, `deprecations-point-forward` |

The `package-contract-review` rubric covers what files can't show: `names-intent`,
`survives-a-rewrite`, `safe-defaults`, `compatibility-stated` and `limits-stated`. Seikika for
Seikika includes the package over `packages/*`, so this charter's own package is scored by its own
rules.

## Sources

- D. L. Parnas, "On the Criteria To Be Used in Decomposing Systems into Modules",
  *Communications of the ACM* 15(12), 1972: hide each design decision likely to change.
- J. Ousterhout, *A Philosophy of Software Design*, 2nd ed., 2021, ch. 4: deep modules.
- H. Wright, "Hyrum's Law", <https://www.hyrumslaw.com/>: observable behaviour becomes a
  dependency.
- Semantic Versioning 2.0.0, <https://semver.org/>.
- J. Bloch, "How to Design a Good API and Why it Matters", OOPSLA 2006 companion: easy to use,
  hard to misuse; when in doubt, leave it out.
- [packages.md](./packages.md) §3, the parameter rules and the `${seikika:portal}` and
  `${seikika:package}` tokens.
