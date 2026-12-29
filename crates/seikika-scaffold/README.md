# seikika-scaffold

[Connect GitHub to a portal](https://seikika.com/connectors/github/).

Runs a Backstage software template without a Backstage scaffolder. It reads the template file, evaluates its
expressions and filters, carries out its steps and returns the files and outputs. It also imports a template:
it writes the portal action, the form and the connector settings, and it names what needs an edit.

The crate reads no disk, network or clock. A run stops with a `Need` when it wants a directory, a file, catalog
entities or a change to a remote service, and the caller answers. The caller therefore decides what a template
may reach, and a preview can stop before the first change.

Expressions run in Backstage's own template engine, `nunjitsu`, inside QuickJS. The engine has a memory limit
and no access to files, the network or the clock. Its source is in `npm/scaffold-engine/`, and its licenses are
in `engine/LICENSES.txt`.

This Rust crate is a tool that the GitHub connector uses.

## Where to start

- `run::Run` for the steps of one template and what the caller must supply.
- `run::import` for the conversion that `seikika template import` prints.
- `workspace` for the files that the steps work on.

```sh
cargo test -p seikika-scaffold
```

- [How the parts fit and what is not supported](https://github.com/seikika/seikika/blob/main/docs/design/backstage-compatibility.md)
