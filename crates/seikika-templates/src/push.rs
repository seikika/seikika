//! The first commit of an empty repository, as Git sends it.
//!
//! A host whose REST API cannot commit an executable file still takes a push. Here that is one commit
//! without a parent, so its pack holds every object whole.

use crate::service::Service;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use seikika_scaffold::publish::Files;
use seikika_scaffold::{Change, File};
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;

type Id = [u8; 20];

/// The numbers that a pack gives to each type of object.
const COMMIT: u8 = 1;
const TREE: u8 = 2;
const BLOB: u8 = 3;

fn hex(id: &Id) -> String {
    id.iter().map(|b| format!("{b:02x}")).collect()
}

/// The objects of a commit, each one once.
#[derive(Default)]
struct Pack {
    body: Vec<u8>,
    known: BTreeSet<Id>,
}

/// The files and directories in one directory.
#[derive(Default)]
struct Directory {
    entries: BTreeMap<String, (&'static str, Id)>,
    directories: BTreeMap<String, Directory>,
}

impl Pack {
    fn add(&mut self, kind: u8, content: &[u8]) -> Result<Id, String> {
        let name = ["", "commit", "tree", "blob"][usize::from(kind)];
        let mut hash = Sha1::new();
        hash.update(format!("{name} {}\0", content.len()));
        hash.update(content);
        let id: Id = hash.finalize().into();
        if !self.known.insert(id) {
            return Ok(id);
        }
        // The type and the low four bits of the size, then seven bits at a time.
        let mut size = content.len();
        let mut byte = (kind << 4) | (size & 15) as u8;
        size >>= 4;
        while size > 0 {
            self.body.push(byte | 128);
            byte = (size & 127) as u8;
            size >>= 7;
        }
        self.body.push(byte);
        let mut packed = ZlibEncoder::new(&mut self.body, Compression::default());
        let done = packed.write_all(content).and_then(|()| packed.finish());
        done.map_err(|e| e.to_string())?;
        Ok(id)
    }

    fn tree(&mut self, directory: Directory) -> Result<Id, String> {
        let mut entries = directory.entries;
        for (name, inner) in directory.directories {
            let id = self.tree(inner)?;
            // Git sorts a directory as if its name ended in a slash.
            entries.insert(format!("{name}/"), ("40000", id));
        }
        let mut content = vec![];
        for (name, (mode, id)) in entries {
            content.extend(format!("{mode} {}\0", name.trim_end_matches('/')).bytes());
            content.extend(id);
        }
        self.add(TREE, &content)
    }

    fn finish(self) -> Vec<u8> {
        let mut pack = b"PACK\0\0\0\x02".to_vec();
        pack.extend((self.known.len() as u32).to_be_bytes());
        pack.extend(self.body);
        let sum = Sha1::digest(&pack);
        pack.extend(sum);
        pack
    }
}

/// Who makes a commit, and why.
pub struct Said<'a> {
    pub message: &'a str,
    pub name: &'a str,
    pub email: &'a str,
    /// Seconds since 1970.
    pub at: u64,
}

/// A commit of `files` without a parent: its id, and the pack that holds it.
fn commit(files: &Files, said: &Said<'_>) -> Result<(String, Vec<u8>), String> {
    let mut pack = Pack::default();
    let mut root = Directory::default();
    for (path, change) in files {
        let Change::Write(file) = change else {
            continue;
        };
        let (mode, content) = match file {
            File::Link(to) => ("120000", to.as_bytes()),
            File::Regular {
                content,
                executable,
            } => (if *executable { "100755" } else { "100644" }, &**content),
        };
        let id = pack.add(BLOB, content)?;
        let (inside, name) = path.rsplit_once('/').unwrap_or(("", path));
        let mut directory = &mut root;
        for part in inside.split('/').filter(|part| !part.is_empty()) {
            directory = directory.directories.entry(part.to_owned()).or_default();
        }
        directory.entries.insert(name.to_owned(), (mode, id));
    }
    let tree = hex(&pack.tree(root)?);
    // These end a name or an address in a commit.
    let clean = |s: &str| s.replace(|c: char| c.is_control() || "<>".contains(c), "");
    let who = format!(
        "{} <{}> {} +0000",
        clean(said.name),
        clean(said.email),
        said.at
    );
    let message = said.message.trim_end();
    let text = format!("tree {tree}\nauthor {who}\ncommitter {who}\n\n{message}\n");
    let id = pack.add(COMMIT, text.as_bytes())?;
    Ok((hex(&id), pack.finish()))
}

/// Push a first commit to `branch` of the repository at `path`. Returns the commit.
pub async fn first(
    service: &Service,
    path: &str,
    branch: &str,
    files: &Files,
    said: &Said<'_>,
) -> Result<String, String> {
    let (id, pack) = commit(files, said)?;
    let command = format!("{:040} {id} refs/heads/{branch}\0report-status\n", 0);
    let mut body = format!("{:04x}{command}0000", command.len() + 4).into_bytes();
    body.extend(pack);
    let access = ("seikika", service.token());
    let kind = "application/x-git-receive-pack-request";
    let (status, answer) = service
        .post_as(access, &format!("{path}/git-receive-pack"), kind, body)
        .await?;
    let answer = String::from_utf8_lossy(&answer);
    let taken =
        answer.contains("unpack ok\n") && answer.contains(&format!("ok refs/heads/{branch}"));
    match status == 200 && taken && !answer.contains(&format!("ng refs/heads/{branch}")) {
        true => Ok(id),
        false => {
            let said: String = answer
                .chars()
                .filter(|c| !c.is_control())
                .take(500)
                .collect();
            Err(format!(
                "the push to {branch} was refused: HTTP {status} {said}"
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    /// Git itself reads the pack, and finds the files with their modes.
    #[test]
    fn git_reads_what_is_pushed() {
        let regular = |text: &str, executable| {
            Change::Write(File::Regular {
                content: text.into(),
                executable,
            })
        };
        let files = Files::from([
            ("a.txt".into(), regular("a\n", false)),
            ("a/run.sh".into(), regular("echo\n", true)),
            ("a/b/large".into(), regular(&"x".repeat(5000), false)),
            ("a/b/same".into(), regular("a\n", false)),
            ("link".into(), Change::Write(File::Link("a.txt".into()))),
        ]);
        let said = Said {
            message: "first\n\nmore",
            name: "Ann <x>",
            email: "ann@example.com",
            at: 1_700_000_000,
        };
        let (id, pack) = commit(&files, &said).unwrap();
        let directory = std::env::temp_dir().join(format!("seikika-push-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let git = |args: &[&str], input: &[u8]| {
            let mut git = Command::new("git")
                .args(args)
                .current_dir(&directory)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            git.stdin.take().unwrap().write_all(input).unwrap();
            let done = git.wait_with_output().unwrap();
            assert!(
                done.status.success(),
                "{args:?}: {}",
                String::from_utf8_lossy(&done.stderr)
            );
            String::from_utf8(done.stdout).unwrap()
        };
        git(&["init", "-q"], b"");
        git(&["index-pack", "--strict", "--stdin"], &pack);
        git(&["fsck", "--strict", &id], b"");
        let listed = git(
            &["ls-tree", "-r", "--format=%(objectmode) %(path)", &id],
            b"",
        );
        assert_eq!(
            listed,
            "100644 a.txt\n100644 a/b/large\n100644 a/b/same\n100755 a/run.sh\n120000 link\n"
        );
        let log = git(&["log", "--format=%an|%ae|%at|%B", &id], b"");
        assert_eq!(
            log.trim_end(),
            "Ann x|ann@example.com|1700000000|first\n\nmore"
        );
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
