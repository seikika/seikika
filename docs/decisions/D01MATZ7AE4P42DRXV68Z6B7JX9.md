---
id: D01MATZ7AE4P42DRXV68Z6B7JX9
decided: 2026-12-27T05:52:00Z
---

# `seikika catalog draft` writes the catalog files that repositories lack

**`seikika catalog draft DIR --members teams.csv` writes a `catalog-info.yaml` for each repository from its CODEOWNERS, and one `org.yaml` with groups and users from a list of memberships.**
This is about the box, the operator SDLC and the top-down end.

1. **Every agent without catalog files wrote this program by hand.** That was so for all 12 scored agents of both products that
   [started without files](../../experiments/setup-signin-ab/RESULTS.md), and it was the largest piece of work that they reported for Seikika.
2. **It drafts files and is no connector.** A file in the repository is Backstage's own convention, is reviewed there, and works without Seikika. A connector that made components up from
   CODEOWNERS would leave nowhere to correct a type or a lifecycle.
3. **It guesses nothing.** Type and lifecycle say `unknown`. A repository without a team for all its files is listed and gets no file. A file that exists is never changed.
4. **Memberships are a CSV file with `team,email`.** Emails decide who can sign in, and GitHub's API does not give them, so the list has to come from the identity provider or whoever
   keeps it. Any of these can export two columns. The operator still names the `org` directory to `init` as the one that decides access.
5. **Rejected: an option of `init`.** `init` writes one new directory. This writes into checkouts of other teams, so it is a command of its own, with `--dry-run`.

**Limits:** it drafts once and does not follow later changes to CODEOWNERS. It reads only the first team of the last rule for all files. It has no measurement yet of what it saves.

**Owner:** the maintainers of the CLI.

**Reopen when** operators keep the drafts in step with CODEOWNERS by hand, or ask for another source of memberships.

**Status:** ✅

**Where:** [catalog_draft.rs](../../crates/seikika-cli/src/init/catalog_draft.rs), [the guide](../../npm/site/src/content/docs/operators/catalog-files.md)
