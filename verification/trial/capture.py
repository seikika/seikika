"""A real, offline adoption trial. Run the pinned upstream sources in scratch copies."""
from base64 import b64encode
from hashlib import sha256
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tarfile
import tempfile

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

HERE = Path(__file__).resolve().parent
CLICK = "656c391b60c93f2cb052967f7e9c66a8d678900d"
ITOA = "3bd1574e617a9a6c1f8f8181bd7e841e1f20e4277607ef28945765188d6284d4"
MIME = b"application/vnd.in-toto+json"


def tree(root):
    # Independent implementation of the directory digest, without reading receipts.
    digest = sha256(b"seikika-tree-v1\0")
    files = sorted((p.relative_to(root).as_posix().encode(), p) for p in root.rglob("*")
                   if not p.is_dir())
    for path, file in files:
        if file.is_symlink() or not file.is_file():
            raise ValueError(file)
        digest.update(len(path).to_bytes(8, "big") + path + sha256(file.read_bytes()).digest())
    return digest.hexdigest()


def write(path, obj):
    path.write_text(json.dumps(obj, indent=2) + "\n")


def external_click(root, mode, expectation, private, out):
    """This path has no dependency on the CLI, Rust library or policy file."""
    with (out / f"{mode}.log").open("w") as log:
        facts = json.loads(subprocess.check_output(
            [sys.executable, "-B", HERE / "click_probe.py", mode],
            env=dict(os.environ, SEIKIKA_SUBJECT=str(root)), stderr=log))
    if tree(root) != expectation["sha256"]:
        raise ValueError("modified Click snapshot")
    subject = {"name": "click", "digest": {"sha256": expectation["sha256"]},
               "annotations": {k: expectation[k] for k in ("scope", "challenge")}}
    statement = {"_type": "https://in-toto.io/Statement/v1", "subject": [subject], **facts}
    raw = json.dumps(statement, sort_keys=True).encode()
    message = b"DSSEv1 %d %s %d %s" % (len(MIME), MIME, len(raw), raw)
    write(out / f"click-{mode}.json", {"payloadType": MIME.decode(),
          "payload": b64encode(raw).decode(), "signatures": [
              {"sig": b64encode(private.sign(message)).decode()}]})


def capture(cli, click_repo, crate, out, scratch):
    out.mkdir()
    click, itoa = scratch / "click", scratch / "itoa"
    archive = scratch / "click.tar"
    subprocess.run(["git", "-C", click_repo, "archive", CLICK, "-o", archive], check=True)
    with tarfile.open(archive) as tar:
        tar.extractall(click, filter="data")
    if sha256(crate.read_bytes()).hexdigest() != ITOA:
        raise ValueError("unexpected itoa crate checksum")
    with tarfile.open(crate) as tar:
        tar.extractall(scratch, filter="data")
    (scratch / "itoa-1.0.19").rename(itoa)
    challenge = secrets.token_hex(16)
    click_key = Ed25519PrivateKey.generate()
    c = dict(sha256=tree(click), scope="linux/pytest-default", challenge=challenge,
             key=click_key.public_key().public_bytes_raw().hex(), receipt="click-events.json")
    for mode in ("events", "xml"):
        external_click(click, mode, c, click_key, out)

    private = scratch / "temp.pk8"
    pub = subprocess.check_output([cli, "keygen", private], text=True).strip()
    i = dict(sha256=tree(itoa), scope="rust/test-integration", challenge=challenge,
             key=pub, receipt="itoa.json")

    def measure(expected):
        with (out / (expected["receipt"] + ".log")).open("w") as log:
            subprocess.run([cli, "measure", itoa, "--name", "itoa", "--scope", expected["scope"],
                            "--challenge", expected["challenge"], "--save", out / expected["receipt"],
                            "--sign", private, "--", sys.executable, "-B", HERE / "itoa_probe.py"],
                           check=True, stderr=log)

    measure(i)
    addition = '\n#[test]\nfn trial_negative_one() {\n    assert_eq!(itoa::Buffer::new().format(-1i32), "-1");\n}\n'
    with (itoa / "tests/test.rs").open("a") as test:
        test.write(addition)
    modified = dict(i, sha256=tree(itoa), receipt="itoa-edited.json", challenge=secrets.token_hex(16))
    measure(modified)
    # Only the consumer below loads policies.
    pin = subprocess.check_output([cli, "pack", HERE / "suite.yaml", HERE / "selection.yaml",
                                   "--out", out / "package.json"], text=True).strip()
    subprocess.run([cli, "install", out / "package.json", "--sha256", pin,
                    "--into", out / "policy"], check=True)
    for file in ("suite.yaml", "selection.yaml"):
        if (HERE / file).read_bytes() != (out / "policy" / file).read_bytes():
            raise RuntimeError("installation changed the standard")
    suite = (HERE / "suite.yaml").read_text()
    (out / "policy/twelve.yaml").write_text(
        suite.replace("At least one selected test", "At least twelve selected tests").replace("min: 1", "min: 12"))
    write(out / "inventory.json", {"click": c, "itoa": i, "modified": modified,
                                   "click_commit": CLICK, "itoa_crate_sha256": ITOA,
                                   "added_test": addition, "bundle_sha256": pin})
    # Compare the independently computed digests to the CLI's filesystem snapshots.
    for name, path, expected in (("click", click, c), ("itoa", itoa, modified)):
        subprocess.run([cli, "verify", HERE / "suite.yaml", path, out / expected["receipt"],
                        "--name", name, "--key", expected["key"], "--scope", expected["scope"],
                        "--challenge", expected["challenge"]], check=True)


if __name__ == "__main__":
    if len(sys.argv) != 5:
        raise SystemExit("usage: capture.py CLI CLICK_GIT_CHECKOUT ITOA_CRATE NEW_OUTPUT_DIR")
    with tempfile.TemporaryDirectory() as tmp:
        capture(*(Path(arg).resolve() for arg in sys.argv[1:]), Path(tmp))
