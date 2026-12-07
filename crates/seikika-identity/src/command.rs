//! A provider in an external program: the extension point for identities no built-in provider
//! knows, and for evidence such as signatures.
//!
//! The program is run as `<command…> claim` or `<command…> verify`, with a cleared environment
//! except `PATH`, `HOME` and the variables the manifest lists.
//!
//! - `claim`: `SEIKIKA_PORTAL` names the portal. Print `{"id": …, "via": …, "attributes": {…}}`
//!   and exit 0, or exit 3 when this environment is not the provider's. The id's provider must
//!   be the provider's own name.
//! - `verify`: the publication's bytes arrive on standard input and the claim, as JSON, in
//!   `SEIKIKA_PUBLISHER`. Exit 0 when evidence verifies, printing one line that says what was
//!   verified; 3 when there is no evidence for this publication; anything else refuses, and
//!   standard error says why.

use crate::{Claim, Env, Evidence, Provider};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long the program may run.
const DEADLINE: Duration = Duration::from_secs(60);
const LIMIT: usize = 1024 * 1024;

#[derive(Debug, Clone)]
pub struct CommandProvider {
    pub name: String,
    pub command: Vec<String>,
    /// Variables passed through from the caller's environment.
    pub env: Vec<String>,
    /// Where the program runs: the manifest's directory.
    pub dir: PathBuf,
}

struct Ran {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

type Output = std::sync::mpsc::Receiver<(u8, Vec<u8>)>;

impl CommandProvider {
    /// The program for `verb`, in the manifest's directory with a cleared environment except
    /// `PATH`, `HOME`, the listed variables and `vars`.
    fn command(
        &self,
        verb: &str,
        vars: &[(&str, String)],
        env: Env<'_>,
    ) -> Result<Command, String> {
        let (program, args) = self
            .command
            .split_first()
            .ok_or_else(|| format!("identity provider {} has no command", self.name))?;
        let mut cmd = Command::new(program);
        cmd.args(args)
            .arg(verb)
            .current_dir(&self.dir)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Its own process group, so whatever it starts ends with it.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        for name in ["PATH", "HOME"]
            .iter()
            .copied()
            .chain(self.env.iter().map(String::as_str))
        {
            if let Some(v) = env(name) {
                cmd.env(name, v);
            }
        }
        for (k, v) in vars {
            cmd.env(k, v);
        }
        Ok(cmd)
    }

    fn run(
        &self,
        verb: &str,
        vars: &[(&str, String)],
        input: &[u8],
        env: Env<'_>,
    ) -> Result<Ran, String> {
        let mut cmd = self.command(verb, vars, env)?;
        let mut child = cmd.spawn().map_err(|e| {
            format!(
                "identity provider {}: {}: {e}",
                self.name,
                cmd.get_program().to_string_lossy()
            )
        })?;
        let group = Group(child.id());
        let mut stdin = child.stdin.take().expect("piped");
        let input = input.to_vec();
        std::thread::spawn(move || {
            // A program that does not read its input closes the pipe; that is its choice.
            let _ = stdin.write_all(&input);
        });
        let (sent, output) = std::sync::mpsc::channel();
        let read = |stream: u8, pipe: Option<Box<dyn std::io::Read + Send>>| {
            let sent = sent.clone();
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                if let Some(p) = pipe {
                    let _ = p.take(LIMIT as u64 + 1).read_to_end(&mut buf);
                }
                let _ = sent.send((stream, buf));
            });
        };
        read(1, child.stdout.take().map(|p| Box::new(p) as _));
        read(2, child.stderr.take().map(|p| Box::new(p) as _));
        let status = self.wait(&mut child, &group, verb)?;
        // Whatever it left running would hold its output open.
        group.kill();
        let (stdout, stderr) = self.collect(&output)?;
        Ok(Ran {
            code: status.code(),
            stdout: String::from_utf8_lossy(&stdout).into_owned(),
            stderr: String::from_utf8_lossy(&stderr).trim().to_owned(),
        })
    }

    /// Its exit status, or an error once it has run past the deadline and been killed.
    fn wait(
        &self,
        child: &mut std::process::Child,
        group: &Group,
        verb: &str,
    ) -> Result<std::process::ExitStatus, String> {
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                return Ok(status);
            }
            if start.elapsed() > DEADLINE {
                group.kill();
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "identity provider {} did not finish {verb} within {}s",
                    self.name,
                    DEADLINE.as_secs()
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Standard output and error, once both are closed, with output capped at `LIMIT`.
    fn collect(&self, output: &Output) -> Result<(Vec<u8>, Vec<u8>), String> {
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        for _ in 0..2 {
            match output.recv_timeout(Duration::from_secs(1)) {
                Ok((1, buf)) => stdout = buf,
                Ok((_, buf)) => stderr = buf,
                Err(_) => {
                    return Err(format!(
                        "identity provider {}: its output stayed open after it exited",
                        self.name
                    ));
                }
            }
        }
        if stdout.len() > LIMIT {
            return Err(format!("identity provider {} printed too much", self.name));
        }
        Ok((stdout, stderr))
    }
}

/// A provider's process group, killed once the provider exits or runs out of time.
struct Group(u32);

impl Group {
    fn kill(&self) {
        #[cfg(unix)]
        if let Some(pid) = rustix::process::Pid::from_raw(self.0 as i32) {
            let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
        }
    }
}

impl Provider for CommandProvider {
    fn name(&self) -> &str {
        &self.name
    }

    fn claim(&self, portal: &str, env: Env<'_>) -> Result<Option<Claim>, String> {
        let ran = self.run("claim", &[("SEIKIKA_PORTAL", portal.to_owned())], b"", env)?;
        match ran.code {
            Some(0) => {}
            Some(3) => return Ok(None),
            _ => {
                return Err(format!(
                    "identity provider {} could not claim: {}",
                    self.name, ran.stderr
                ));
            }
        }
        let value: serde_json::Value = serde_json::from_str(&ran.stdout)
            .map_err(|e| format!("identity provider {} printed no claim: {e}", self.name))?;
        let claim = Claim::from_json(&value)?;
        if claim.id.provider != self.name {
            return Err(format!(
                "identity provider {} claimed {}, outside its own scheme",
                self.name, claim.id
            ));
        }
        Ok(Some(claim))
    }

    fn verify(&self, claim: &Claim, publication: &[u8]) -> Result<Evidence, String> {
        let publisher = claim.to_json().to_string();
        let ran = self.run(
            "verify",
            &[("SEIKIKA_PUBLISHER", publisher)],
            publication,
            &crate::process_env,
        )?;
        match ran.code {
            Some(0) => Ok(Evidence::Verified(
                ran.stdout
                    .lines()
                    .next()
                    .unwrap_or("verified")
                    .trim()
                    .to_owned(),
            )),
            Some(3) => Ok(Evidence::Absent),
            _ if ran.stderr.is_empty() => Err("no reason given".into()),
            _ => Err(ran.stderr),
        }
    }
}
