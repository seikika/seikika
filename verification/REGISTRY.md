# Check one portable requirement

A test runner can exit successfully without collecting a test. Write the requirement
once, collect the counts separately, and check the same evidence against a new
threshold without running the suite again.

This release implements [OpenClauseSpec 0.3.0-draft.1](https://github.com/seikika/seikika/blob/main/openclausespec/FORMAT.md),
a public working draft. Pin both the draft and the contract that defines your counts.
The verifier and Seikika portal have independent versions.

## Use the command line

With Rust 1.97 and Cargo installed, run the following in a terminal.

```sh
cargo install seikika-verify --version 0.1.0 --locked
seikika-verify --version
```

Expect `seikika-verify 0.1.0`. [Check a requirement against Python and Rust test results](https://seikika.com/start/openclausespec/). Use `measure` to run a **trusted** command and
save a receipt. Use `verify` to evaluate that receipt against a clause.
Keep unsigned receipts local. When accepting another producer's statement,
require its signature and select the trusted public key and expected subject
independently. A valid signature identifies a signer. It cannot establish
that a measurement was accurate.

## Embed the library

```sh
cargo add seikika-core@=0.1.0
```

[The Rust API](https://docs.rs/seikika-core/0.1.0/seikika_core/) accepts
bytes, an expected subject and a trust decision. It does no file, process or
network I/O. Review the [source and conformance tests](https://github.com/seikika/seikika/tree/main/verification)
before adopting this draft for a release gate.
