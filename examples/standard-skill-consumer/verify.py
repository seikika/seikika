"""Rehearse author and operator workflows in disposable directories using installed Seikika."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory


def command(root, args, expected=0):
    result = subprocess.run(args, cwd=root, capture_output=True, text=True)
    if result.returncode != expected:
        raise RuntimeError(f"{args} returned {result.returncode}, expected {expected}\n"
                           f"{result.stdout}\n{result.stderr}")
    return result.stdout


def publishing(consumer, portal, guide):
    publish = ["seikika", "skills", "publish", "receipt-size", "--portal", "seikika.yaml"]

    def render():
        outputs = {kind: command(consumer, [*publish, "--format", kind])
                   for kind in ("reference", "skill", "json")}
        index = json.loads(outputs["json"])
        for artifact in ("reference", "skill"):
            assert index["sourceDigest"] in outputs[artifact]
            assert index["bindingDigest"] in outputs[artifact]
        return outputs, index

    outputs, index = render()
    assert render() == (outputs, index)
    assert index["id"] == "file-size/within-limit"
    assert index["source"]["package"] == "file-size"
    assert index["source"]["file"] == "README.md"
    reference = command(consumer, ["seikika", "report", "seikika.yaml", "-o", "standard"])
    assert f"### Guidance for {index['scorecard']}" in reference
    assert "Record the caller contract" in reference
    assert "[Run the receipt consumer example]" in reference
    install = consumer / "SKILL.md"
    install.write_text(outputs["skill"])
    compare = [*publish, "--format", "skill", "--check", str(install)]
    command(consumer, compare)

    def assignment(path):
        return json.loads(command(
            consumer, ["seikika", "skills", "preflight", path, "--portal", "seikika.yaml"]
        ))

    receipt_lookup = assignment("src/receipt.py")
    active, = receipt_lookup["scorecards"]
    consumer_check, = receipt_lookup["consumerChecks"]
    assert consumer_check["command"] == ["python3", "-B", "check-receipt.py"]
    assert consumer_check["status"] == "not-run"
    exempt, = assignment("src/generated.py")["scorecards"]
    assert active["state"] == "applies" and active["guidance"] == index
    assert exempt["state"] == "outside" and exempt["guidance"] == index
    assert assignment("other/ignored.py")["scorecards"] == []

    portal.write_text(portal.read_text().replace("limit: 3", "limit: 4"))
    changed, bound = render()
    assert bound["sourceDigest"] == index["sourceDigest"]
    assert bound["bindingDigest"] != index["bindingDigest"]
    assert "entity.lines <= 4" in changed["skill"]
    assert assignment("src/receipt.py")["scorecards"][0]["guidance"] == bound
    command(consumer, compare, 1)

    guide.write_text(guide.read_text().replace("Record the caller contract", "Verify the caller contract"))
    command(consumer, ["seikika", "vendor", str(guide.parent), "--portal", "."])
    changed, updated = render()
    assert updated["sourceDigest"] != bound["sourceDigest"]
    assert updated["bindingDigest"] != bound["bindingDigest"]
    assert all("Verify the caller contract" in changed[artifact] for artifact in ("reference", "skill"))
    assert assignment("src/receipt.py")["scorecards"][0]["guidance"] == updated
    command(consumer, compare, 1)
    vendored = consumer / "packages/file-size/README.md"
    vendored.write_text(vendored.read_text().replace("<!-- /seikika:guide verify-file-size -->", ""))
    command(consumer, publish, 2)


def rehearse(root, source):
    template = Path(__file__).resolve().parent
    publisher, consumer = root / "publisher", root / "consumer"
    shutil.copytree(source, publisher)
    consumer.mkdir()
    for name in ("recipe.json", "seikika.yaml", "check-receipt.py"):
        shutil.copyfile(template / name, consumer / name)
    shutil.copytree(template / "src", consumer / "src")
    command(publisher, ["seikika", "test", "tests"])
    command(consumer, ["seikika", "vendor", str(publisher), "--portal", "."])
    command(consumer, ["seikika", "validate", "seikika.yaml"])
    command(consumer, ["seikika", "connector", "test", "--all", "--portal", "seikika.yaml"])
    recipe = json.loads((consumer / "recipe.json").read_text())
    compile_args = ["seikika", "skills", "compile", "recipe.json"]
    installed = f".agents/skills/{recipe['name']}/SKILL.md"
    command(consumer, [*compile_args, "--out-dir", ".agents/skills"])
    command(consumer, [*compile_args, "--check", installed])
    if "more than 2 lines" not in (consumer / installed).read_text():
        raise ValueError("The generated instructions omit the consumer's configured limit")
    check = ["seikika", "skills", "check", "recipe.json", recipe["exampleEntity"]]
    behavior = [sys.executable, "-B", "check-receipt.py"]
    page = consumer / "src/receipt.py"
    healthy = page.read_text()
    command(consumer, check)
    command(consumer, behavior)
    page.write_text(healthy + "# one line above the configured limit\n")
    failed = json.loads(command(consumer, check, 1))
    finding, = failed["findings"]
    if finding["rule"] != "within-limit" or "limit of 2" not in str(finding["evidence"]):
        raise ValueError(finding)
    command(consumer, behavior)
    page.write_text(healthy.replace("amount + fee", "amount - fee"))
    command(consumer, check)
    command(consumer, behavior, 1)
    page.write_text(healthy)
    command(consumer, behavior)
    command(consumer, check)
    portal = consumer / "seikika.yaml"
    portal.write_text(portal.read_text().replace("limit: 2", """limit: 2
      exempt: {src/generated.py: output of the receipt generator}"""))
    generated = consumer / "src/generated.py"
    generated.write_text(healthy + "# generated file exceeds the limit\n")
    command(consumer, [*compile_args, "--check", installed], 1)
    command(consumer, [*compile_args, "--out-dir", ".agents/skills"])
    guidance = (consumer / installed).read_text()
    for fact in ["Files have at most 2 lines", "group:receipts", "src/generated.py",
                 "output of the receipt generator", "entity.lines <= 2", "each split count",
                 "Move code out", "https://github.com/seikika/seikika"]:
        if fact not in guidance:
            raise ValueError(f"Missing compiled obligation or explanation: {fact}")
    exempt = json.loads(command(consumer, [*check[:-1], "receipt-size:src/generated.py"], 2))
    if (exempt["level"] != "skipped" or exempt["rules"] != {} or exempt["findings"]
            or exempt["scope"]["owner"] != "group:receipts"
            or "src/generated.py" not in exempt["scope"]["selector"]):
        raise ValueError(exempt)
    if command(consumer, [*check[:-1], "receipt-size:src/absent.py"], 2):
        raise ValueError("An absent entity must not produce a skipped score.")
    portal.write_text(portal.read_text().replace("limit: 2", "limit: 3"))
    command(consumer, [*compile_args, "--check", installed], 1)
    command(consumer, [*compile_args, "--out-dir", ".agents/skills"])
    command(consumer, [*compile_args, "--check", installed])
    # A revised publisher guide must invalidate the consumer artifact too.
    guide = publisher / "README.md"
    heading = "<!-- seikika:guide verify-file-size -->"
    guide.write_text(guide.read_text().replace(
        heading, heading + "\n\nRecord the caller contract in the release handoff.", 1))
    command(publisher, ["seikika", "test", "tests"])
    command(consumer, ["seikika", "vendor", str(publisher), "--portal", "."])
    command(consumer, [*compile_args, "--check", installed], 1)
    command(consumer, [*compile_args, "--out-dir", ".agents/skills"])
    command(consumer, [*compile_args, "--check", installed])
    if "Record the caller contract" not in (consumer / installed).read_text():
        raise ValueError("The consumer did not receive the revised author guidance")
    publishing(consumer, portal, guide)
    print("Package fixtures passed. Consumer detected the size regression, the behavioral regression, exempt and absent files, and drift from both the local limit and the revised publisher guide.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path, help="Local source of the file-size package, including tests.")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        rehearse(Path(tmp), args.package.resolve())
