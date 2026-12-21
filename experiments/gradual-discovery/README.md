# Gradual discovery registration

Can a maintainer find a project's existing executable standards without running the project? This tests deterministic discovery in the Seikika CLI (the box). It measures source evidence, not CI enforcement, project quality, execution success or agent productivity. The running gates are calibrated separately.

## Frozen task

Start at Seikika b7569079. Use the 30 [pinned repositories](sample.json), ten each selected for JavaScript, Rust and mixed development. These are intended strata, not measured language labels. The list excludes the earlier standards scan and portfolio sample. Selected by name before reading the checks, it is purposive and cannot establish performance in the wider population. No substitutions after registration. Inspect Git source at those revisions, excluding vendored dependencies, generated output, test fixtures, example projects, docs-only examples and submodules. Do not run repository code. Keep retrieval failures visible and withhold a pass on an incomplete roster.

Score all 90 repository × practice pairs. A positive means at least one invocable, maintained analysis entry point for that tool family, even when conditional. Accept package tasks, build recipes, active CI steps or checked-in developer scripts. Include ESLint or Biome lint/check, TypeScript compiler or vue-tsc checking (ordinary tsc builds count unless explicitly disabling checks), and cargo clippy. Exclude formatter-only commands, transpilation alone, tool installation, configuration files alone, comments and indeterminate external delegates. Use yes with path and line, no after a search or uncertain with reason. Review the evidence separately since project-level agreement can conceal a wrong location.

## Conditions and decision

Independent reviewers inspect source without scanner output or implementation. A separate curator may select up to five additional maintained task files per repository without seeing labels or predictions. A path is one annotation. No verdict, command, tool name or line number can be supplied as the annotation value. Use the same snapshot for all arms. Freeze code and annotations before prediction. No tuning on the corpus. An independent auditor checks scores and challenges evidence. Keep disputed labels and report sensitivity separately.

1. Root-only baseline reads direct package scripts, Cargo aliases and Make recipes.
2. Library discovery adds nested tasks, common workflows and tool-specific interpretation.
3. Annotated discovery also inspects curator-nominated files. Report the annotation count including zeros.

Require precision at least 98% in each arm, recall at least 80% without annotations and 95% with them. Require median annotations at most five. The cap makes this last target a construction check. Count a positive on no or uncertain against precision. A missing signal on yes costs recall. Absence is unknown. Empty precision or recall denominators cannot pass. Report exact counts and all disagreements. Freeze one deterministic run and require identical replay.

Separately inject one regression and one neutral edit for each of type checking, lint and Clippy, plus one missing-evidence control per practice. Require at least 95% detection, at most 1% false failures and zero missing evidence passes. For these small denominators all cases must agree. These are interface checks on controlled subjects, not population error rates.

The [grader](grade.py) checks the exact roster, revisions, practices and decisions. Run `python3 experiments/gradual-discovery/grade.py controls`. A positive must pass, blanket predictions must miss and omitted, malformed or stale rows must be rejected. The [proposal](proposals.json) binds the grader and its receipt. The evidence track is owned by group:maintainers.

Source inspection uses public open-source repositories for local analysis only. Retain paths and labels, without redistributing snapshots. Existing tool use covers local analysis by Git, Rust and Cargo (MIT or Apache-2.0 for Rust), TypeScript (Apache-2.0), ESLint (MIT), Python (PSF) and local Open Code Review (Apache-2.0). Use licensed tool installations and keep project license files with local sources.

## Pre-run amendment

The independent reviewer rejected the first grader (registration 3618e320). It accepted fabricated evidence strings on correct labels and counted arbitrary annotations. No scored run took place with that grader. Preserve that challenge in Git. Require an independent site decision for every distinct predicted positive at its pinned repository, practice and exact path:line. Review the first returned site, without searching for a better one. A rejected or uncertain site loses both credit and precision. Reviewers label project presence separately, before seeing any calls. Require existing, relative task paths as hints. Withhold claims on changed inputs, unchecked sites or differing replays.

The [archive reader](fetch.py) extracts regular files of at most 1 MiB without NULs. The [tree hashes](trees.sha256) pin the actual inputs. Excluded files limit recall and the reference judgments. All sources are held out from development by procedure in a shared workspace, without a filesystem isolation claim. Register controls first, then collect judgments, then freeze the detector and predictions for site review.
