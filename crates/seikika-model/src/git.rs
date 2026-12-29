//! Git for the portal's own plumbing.
//!
//! When the portal runs `git` itself — fetching a source, preparing a worktree, committing a
//! change, cloning a federated child — it pins `core.hooksPath` and `core.fsmonitor` to fixed
//! values, so neither a repository it operates in nor the environment it runs in can point the
//! portal's own git at those settings. It is applied as command-line options, which hold even
//! over a repository's own `.git/config`, and it leaves the rest of the operator's git
//! configuration (credentials, proxies, URL rewrites) in place. Operator-authored executor
//! commands are separate: they are the operator's own code and keep their normal environment.
//!
//! [`harden`] applies [`CONFIG_ARGS`] to a [`std::process::Command`]; a caller that runs git
//! through a different command type (for example `tokio::process::Command`) applies the constant
//! directly, since it holds the same values.

use std::process::Command;

/// Command-line options, placed before the subcommand, that pin `core.hooksPath` and
/// `core.fsmonitor` to fixed values. A command-line `-c` holds even over a repository's own
/// `.git/config`.
pub const CONFIG_ARGS: &[&str] = &[
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.fsmonitor=false",
];

/// Apply [`CONFIG_ARGS`] to a `git` command, before its subcommand and its `-C` directory. Call
/// this on every `git` the portal runs itself.
pub fn harden(command: &mut Command) {
    command.args(CONFIG_ARGS);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harden_pins_the_settings_that_would_run_a_program() {
        let mut cmd = Command::new("git");
        harden(&mut cmd);
        let args: Vec<_> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(
            args.windows(2)
                .any(|w| w == ["-c", "core.hooksPath=/dev/null"])
        );
        assert!(args.windows(2).any(|w| w == ["-c", "core.fsmonitor=false"]));
    }
}
