# Batch 16 reproductions

## Connector source evidence

The focused workspace connector tests pass with method calls and qualified calls as source evidence. A comment, a bare string, a declaration and a call inside a test function leave the flags unset. The check observes Rust syntax. A connector conformance run remains the evidence that each path emits the message at runtime.

```sh
cargo test -p seikika-connector-workspace connectors::tests
```

## Actionlint configuration

Actionlint 1.7.12 reported one syntax diagnostic in a temporary repository on an otherwise inert workflow with a nonnumeric step timeout. A path-scoped exclusion matching that diagnostic in the repository's own configuration removed it from the JSON result. The session archive contains the synthetic workflow, config, version and both tool results. These observations concern Actionlint's output and the scorecard inputs, with the original repository untouched.

## Archived comparison

The archived comparison records its third-round Seikika build at `581be50` and its harness at `e66526c`. The adjudication records which evidence was accepted and why the credential-isolation score changed. The final comparison results and the committed facts agree. These sources let another assessor reproduce the historical assessment of the comparison standard. Current release behavior would require a fresh benchmark. [Results](../../../../../experiments/backstage-compare/RESULTS.md) · [Adjudication](../../../../../experiments/backstage-compare/ADJUDICATION.md)
