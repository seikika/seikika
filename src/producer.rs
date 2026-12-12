//! Explicit local execution. Neither a clause nor a verdict enters this module.
use crate::{
    Identity, Result,
    files::{read, snapshot},
};
use clap::Args;
use seikika_core::{Measurement, Subject, Trust, signatures};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Args)]
/// Explicit command and the subject whose contents it measures.
pub struct Producer {
    /// File or directory to snapshot.
    subject: PathBuf,
    #[command(flatten)]
    pub identity: Identity,
    #[arg(long, requires = "save")]
    /// Sign with the Ed25519 private key at this path.
    sign: Option<PathBuf>,
    #[arg(last=true,num_args=1..,required=true)]
    /// Trusted command and arguments that emit a JSON measurement.
    command: Vec<OsString>,
}
/// Exact statement or signed envelope returned by local measurement.
pub struct Capture {
    pub subject: Subject,
    pub bytes: Vec<u8>,
    key: Option<String>,
}
impl Capture {
    /// Match verification to the encoding chosen by the producer.
    pub fn trust(&self) -> Trust<'_> {
        self.key.as_deref().map_or(Trust::Local, Trust::Ed25519)
    }
}
impl Producer {
    /// Collect observations only if the selected inputs stay unchanged.
    pub fn capture(&self, save: Option<&Path>) -> Result<Capture> {
        let path = &self.subject;
        let mut subject = snapshot(&self.identity.name, path)?;
        if let Some(dest) = save {
            let parent = dest
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .canonicalize()?;
            if dest.try_exists()? || parent.starts_with(path.canonicalize()?) {
                return Err("use a new receipt path outside the subject".into());
            }
        }
        let output = Command::new(&self.command[0])
            .args(&self.command[1..])
            .env("SEIKIKA_SUBJECT", path.canonicalize()?)
            .env("SEIKIKA_NAME", &subject.name)
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            return Err(format!("measurement did not complete: {}", output.status).into());
        }
        let data: Measurement = serde_json::from_slice(&output.stdout)?;
        if snapshot(&subject.name, path)? != subject {
            return Err("subject changed during measurement".into());
        }
        subject.annotations = self.identity.context();
        let payload = serde_json::to_vec_pretty(&data.bind(subject.clone())?)?;
        let (bytes, key) = match &self.sign {
            Some(path) => {
                let (bytes, key) = signatures::sign(&read(path)?, &payload)?;
                (bytes, Some(key))
            }
            None => (payload, None),
        };
        Ok(Capture {
            subject,
            bytes,
            key,
        })
    }
}
