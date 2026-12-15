# Try the public practices on another checkout

This [organization portal](https://github.com/seikika/seikika/tree/main/examples/github-org-federation)
example pairs the [portable standard](https://github.com/seikika/seikika/blob/main/openclausespec/FORMAT.md)
with Seikika's repository checks. The site packages the clauses, examples and
reader with a standalone portal. Download the kit from the public practice library.
Inspect its files before running it. Keep an existing portal intact.
The [federation design](https://github.com/seikika/seikika/blob/main/docs/design/federation.md)
explains how the organization assembles reports. This kit can check a single
checkout without sending its results to that organization.

From a clean Git checkout, unpack the archive into a new directory named
`.public-practices`. Install Seikika 0.12.1 with its workspace connector,
Python 3.11 or newer and PyYAML 6.0.3. Run from the checkout root.

```sh
seikika report .public-practices/portal -o web --out /tmp/practice-report
python3 .public-practices/check.py report /tmp/practice-report/report.json
```

Use an empty output directory. The workspace connector measures local files.
Use the supplied portal with the matching checker. The adapter checks the rule expressions
against the portal and trusts the reported outcomes. It does not authenticate a
publisher or prove that your working tree matches a particular commit.

To examine a single workflow, install zizmor 1.32.0 and replace the path below.

```sh
python3 .public-practices/check.py workflow .github/workflows/ci.yml
```

The checker runs an offline audit of a temporary copy and never executes
the workflow. The JSON includes the clause ID, SHA-256 edition, observed
facts and verdict. Exit 0 means all selected requirements passed, 1 means
a failure and 2 means incomplete evidence or invalid invocation. Inspect
errors before interpreting an exit status. See library.yaml for the exact
fact bindings, scope limits and examples. The reference examples illustrate
decisions and provide no assurance about a project.

## Check the implementation

In a Seikika source checkout, run `mise run test:org-federation` with the
maintainer tools installed. The test extracts a new kit, scores a temporary
repository and substitutes a weaker rule to check that the adapter rejects it.
Install the pinned zizmor to include both offline workflow cases.

In a local replay on 2026-12-14 the kit returned 11 findings for
[the Linguist evaluation copy](https://github.com/seikika/linguist/blob/d446f8d2d27d1b28b486082fbc88a0aafbceae4b/.github/workflows/ci.yml)
and zero for [the Kubernetes evaluation copy](https://github.com/seikika/kubernetes/blob/2795fb9e20e05ea10c884e5d15aede6d4aa3b69d/.github/workflows/seikika-scorecard.yml).
Both counts matched the public demo snapshot. The second result describes
one Seikika workflow in a fork. It tells us nothing about upstream Kubernetes
or whether that job actually ran. A snapshot collected without zizmor left
both files unknown.
