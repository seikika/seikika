---
id: D01M99YZSS9ZJTVZBBAVVTZEQ1J
decided: 2026-12-08T05:00:00Z
---

# Docs pages are scored for a current release, readable commands and filler, and reviewed for plain sentences

## Decision Outcome

**`maintainer-site` gains three rules. `current-release` (bronze) fails a page that pins, installs
or calls latest a Seikika release older than the one before the root `Cargo.toml` version.
`short-commands` (silver) fails a shell line wider than 100 characters that could break at a space,
or one command longer than 160 characters with its continuation lines joined. `plain-words` (gold)
fails the filler words the style guide already bans. Open Code Review reviews every docs page
against a checklist compiled from the writing recipe, which now includes the guide's "Write plain
sentences" section.**

This extends the [site standards](../design/site-standards.md) (D91) and the
[compiled review checklists](./D01M9616437CTVT76DEVSKSVGVW.md).

## Decision Drivers

1. **Problem.** A review of all 187 pages after v0.7.0 found 47 lines on 41 pages that told readers
   to install 0.2.1, pin `seikika: "0.2"`, use "the 0.2 source CLI" or v0.4.0 packages, or said
   features were "not in a release yet; the latest is v0.5.0" when v0.7.0 shipped them. 13 pages had
   commands wider than a code block, up to 234 characters. The style guide banned filler and asked
   for current versions, but nothing checked either. Open Code Review skipped Markdown entirely:
   `.opencodereview/rule.json` had no docs rule and its `include` list had no `.md`.
2. **Compared with the workspace version.** The current release is the root `Cargo.toml` version,
   which Version Packages bumps. No outside tool knows Seikika's release, so the fact belongs in the
   maintainer connector. The release before the current one is allowed: the release commit would
   otherwise fail every page at once, and a page one release behind still installs a build with the
   commands the site describes. Only Seikika contexts count (pins, `github:seikika/seikika` refs,
   release links, "Seikika 0.2", availability claims), so other products' versions on comparison
   pages and history such as "Releases up to 0.6.0" pass.
3. **Width and length, not one.** A wide line scrolls inside the code block; a long command wrapped
   over five lines still cannot be read before it runs. markdownlint's `MD013` checks width but
   cannot join continuation lines, cannot tell a breakable line from one long URL, and is not
   installed here. The limits are 100 and 160 characters, from the widest lines that stayed
   readable in the rendered site at laptop width once the audit's pages were fixed.
4. **Filler as a deny list, the rest in review.** The style guide's ban fits in one regular
   expression of fourteen words, so a fact is cheaper than pinning a prose linter. Vale is the tool
   to adopt if the list grows into style rules with exceptions. Structural problems (software
   verbs such as "the report names", invented "X, not Y" contrasts, bold run-in labels, fragments,
   internal shorthand) need judgement, so they are criteria in the guide that Open Code Review and
   authors read from the compiled checklist.

## Confirmation

Guarded by `.seikika/guards/site-pages.yaml` (`site-pages-current-release`, `site-pages-commands`,
`site-pages-filler`, `site-pages-review-rule`).
