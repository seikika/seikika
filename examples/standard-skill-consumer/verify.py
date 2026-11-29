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


def rehearse(root, source):
    template = Path(__file__).resolve().parent
    publisher, consumer = root / "publisher", root / "consumer"
    shutil.copytree(source, publisher)
    consumer.mkdir()
    for name in ("recipe.json", "seikika.yaml"):
        shutil.copyfile(template / name, consumer / name)
    shutil.copytree(template / "src", consumer / "src")
    command(publisher, ["seikika", "test", "tests"])
    command(consumer, ["seikika", "vendor", str(publisher), "--portal", "."])
    command(consumer, ["seikika", "validate", "seikika.yaml"])
    recipe = json.loads((consumer / "recipe.json").read_text())
    compile_args = ["seikika", "skills", "compile", "recipe.json"]
    installed = f".agents/skills/{recipe['name']}/SKILL.md"
    command(consumer, [*compile_args, "--out-dir", ".agents/skills"])
    command(consumer, [*compile_args, "--check", installed])
    if "more than 2 lines" not in (consumer / installed).read_text():
        raise ValueError("The generated instructions omit the consumer's configured limit")
    check = ["seikika", "skills", "check", "recipe.json", recipe["exampleEntity"]]
    behavior = [sys.executable, "-B", "-c", "from src.receipt import total; assert total(2, 3) == 5"]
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
    heading = "## Verify a file-size repair"
    guide.write_text(guide.read_text().replace(
        heading, heading + "\n\nRecord the caller contract in the release handoff.", 1))
    command(publisher, ["seikika", "test", "tests"])
    command(consumer, ["seikika", "vendor", str(publisher), "--portal", "."])
    command(consumer, [*compile_args, "--check", installed], 1)
    command(consumer, [*compile_args, "--out-dir", ".agents/skills"])
    command(consumer, [*compile_args, "--check", installed])
    if "Record the caller contract" not in (consumer / installed).read_text():
        raise ValueError("The consumer did not receive the revised author guidance")
    print("Package fixtures passed. Consumer detected the size regression, the behavioral regression, exempt and absent files, and drift from both the local limit and the revised publisher guide.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path, help="Local source of the file-size package, including tests.")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        rehearse(Path(tmp), args.package.resolve())
