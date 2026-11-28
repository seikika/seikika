# Try a package standard in a consumer checkout

An operator can generate guidance for a local scorecard using a package author's reviewed instructions. This example binds the file-size package to a two-line limit for a small Python function. The deliberately low threshold makes both sides of the boundary easy to exercise. [Public operator and author procedure](../../npm/site/src/content/docs/operators/compiled-skills.md) · [Package design](../../docs/design/packages.md)

Run from the source checkout with a compatible `seikika` CLI and workspace connector installed. Python 3 runs the consumer check. No remote service is required.

```sh
python3 examples/standard-skill-consumer/verify.py packages/file-size
```

The script copies the author package and the example consumer to separate temporary directories. It runs the author's fixture suite and vendors the package into the consumer. The consumer installs and checks the generated skill, crosses the size limit and checks the reported evidence. A second change preserves the line count but computes a wrong result. The consumer's own test detects it. Changing the configured limit makes the installed skill stale. Success prints a summary and the temporary directories are removed.

To adapt the example, copy `recipe.json` to the consuming checkout. Edit the portal path, local scorecard name, guide path, exact headings and example entity ID. The paths resolve from that checkout's root. The package guide travels with the vendored package. The local recipe belongs to the operator.
