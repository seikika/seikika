"""Freeze paired editorial microtasks and produce split, anonymous reviewer packets."""
import argparse
import hashlib
import json
from pathlib import Path
import random
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PIN = "ac0522c9525ecef6266230ee933f424ec119947b"
CRITERIA = ["example-accuracy", "task-completion", "audience-fit", "accessibility"]


def fixtures(cli):
    rows = []

    def case(criterion, title, intent, evidence, frame, good, bad, oracle, kind="scenario"):
        assert frame.count("{edit}") == 1
        rows.append(dict(criterion=criterion, title=title, intent=intent, evidence=evidence,
                         healthy=frame.replace("{edit}", good), defective=frame.replace("{edit}", bad),
                         explanation=oracle, kind=kind))

    # Parse the installed CLI itself for contract evidence, never invent an option.
    for title, command, option, wrong, purpose in [
        ("Prevent stale review promotion", "assess check", "--require-fresh", "--fresh-only", "make stale results fail the check"),
        ("Install an authoring skill", "skills compile", "--out-dir", "--install-dir", "choose the directory for the installed skill"),
        ("Pin a connector install", "install", "--frozen", "--frozen-lockfile", "refuse unpinned changes to the lockfile"),
        ("Export derived fixture files", "derive", "--out", "--output-dir", "select the destination for the reference files"),
        ("Preserve a ratchet verdict", "report", "--verdict", "--verdict-file", "write the machine-readable gate verdict"),
        ("Select a scorecard outcome", "scorecard", "--outcome", "--result", "filter by the outcome of a named rule"),
        ("Choose a local package destination", "vendor", "--portal", "--target-portal", "select the receiving portal"),
        ("Point a reviewer at its portal", "assess brief", "--portal", "--manifest", "select the portal for the assessment brief"),
    ]:
        args = [str(cli), *command.split(), "--help"]
        helptext = subprocess.check_output(args, text=True)
        line = next(line.strip() for line in helptext.splitlines() if option + " " in line and line.strip().startswith(("-", "-o,")))
        # Clap validates the option spelling before accessing any user project.
        rejected = subprocess.run([str(cli), *command.split(), wrong, "--help"], capture_output=True, text=True)
        assert wrong not in helptext and rejected.returncode != 0 and "unexpected argument" in rejected.stderr, (args,wrong)
        case(CRITERIA[0], title, f"The operator needs the option name to {purpose}.",
             f"Environment: source CLI at {PIN[:8]}. Receipt: seikika {command} --help, exit 0. Option table includes: {line}",
             f"From the checkout where you run `seikika {command}`, use {{edit}} to {purpose}. "
             "To check the spelling on a different build, read its local command help.",
             f"`{option}`", f"`{wrong}`", f"The pinned command advertises {option} and rejects {wrong}.", "cli-option")

    # One output claim per task. Recompute the claimed count from executable package fixtures.
    for pkg, extra in [("file-size",1), ("pattern-count",2)]:
        cmd = ["test",f"packages/{pkg}/tests"]
        result = subprocess.run([str(cli),*cmd],cwd=ROOT,text=True,capture_output=True,check=True)
        actual = result.stdout.strip().splitlines()[-1]
        count = int(actual.split()[0])
        case(CRITERIA[0], f"Recognize the {pkg} fixture result", "Confirm that the published fixture suite was fully exercised.",
             f"Repository and source CLI {PIN[:8]}, from repository root. Actual receipt: seikika {' '.join(cmd)}, exit 0. Final output: {actual}.",
             f"Run `seikika {' '.join(cmd)}` from the source checkout. At this revision, a complete successful run reports {{edit}}. If fewer checks ran, verify the checkout before using the receipt.",
             f"{count} passed and zero failed",f"{count+extra} passed and zero failed",f"The completed suite reports {actual}.","executed-fixture")

    for title,intent,evidence,frame,good,bad,oracle in [
        ("Run tools inside the intended checkout","A new contributor must run the checkout-local check from a freshly opened terminal.","Fixture: shell opens at /home/dev. The project is /home/dev/portal. Only /home/dev/portal/.seikika exists. Commands are relative to the current directory.",
         "{edit} Run `seikika validate .seikika`. Exit 0 confirms the manifest and its references validate.",
         "Change directory with `cd /home/dev/portal`.","Open a terminal in your home directory.","The relative portal path only exists after moving to the project."),
        ("Hand a review to the release operator","A reviewer must deliver the file used by the release job.","Fixture: the review is generated as review.json. The release job reads only approvals/current.json. The approvals directory exists.",
         "Generate review.json, inspect its verdicts and {edit} Start the release job after the handoff.",
         "copy it to approvals/current.json.","keep it with the other generated review files.","The job cannot consume the captured result without the specified handoff."),
        ("Resolve a private package before validation","Use the provided local package in an offline scratch portal.","Fixture: scratch/seikika.yaml includes packages/limits. scratch/packages does not exist. The approved local package is under /opt/team/limits and declares name limits.",
         "From scratch, {edit} Run `seikika validate seikika.yaml`. Inspect any include error before retrying.",
         "run `seikika vendor /opt/team/limits --portal .`.","confirm that /opt/team/limits is readable.","Reading the source does not populate the expected include."),
        ("Preserve the reviewed input","A maintainer must publish a correction for the exact revision QA approved.","Fixture: QA approved revision abc123. Worktree is currently at def456. The packaging job uses the checked-out revision.",
         "Start with a clean worktree. {edit} Run the packaging job and compare the embedded revision with the approval.",
         "Check out abc123.","Use the latest checkout.","The packaging input must be the reviewed revision."),
        ("Read a served catalog from a second shell","A contributor must keep the local portal available while following the read procedure.","Fixture: the foreground server stops at Ctrl-C. It accepts local requests only while running. The fixture contains service:demo.",
         "Start the fixture server in terminal one and wait for readiness. {edit} Run the supplied read command for service:demo and inspect its owner.",
         "Leave terminal one running and open terminal two.","Press Ctrl-C to recover the prompt in terminal one.","The read needs the still-running process."),
        ("Review only a supported file","A documentation author must select an entity that the portal actually collects.","Fixture: collector includes docs/guide.md only. docs/draft.md exists outside its scope. Entity IDs are page:<path> for this collector.",
         "Save your change to docs/guide.md. Set the example entity to {edit} and run the scoped check. The output identifies that file.",
         "page:docs/guide.md","page:docs/draft.md","The other entity is outside the scope; it cannot return the edited file's result."),
        ("Start an offline check from a verified input","An offline worker requires a pinned tool in its local cache before validation.","Fixture: job has no network and starts with an empty cache. The approved cache bundle is mounted read-only at /mnt/tool-cache. The job wrapper reads only ./cache.",
         "In the disposable job directory, {edit} launch the provided validation wrapper. Keep its manifest and exit code.",
         "copy /mnt/tool-cache into ./cache, then","verify /mnt/tool-cache exists, then","The wrapper cannot find tools merely because a mount exists."),
    ]:
        case(CRITERIA[1],title,intent,evidence,frame,good,bad,oracle)

    for title,intent,evidence,frame,good,bad,oracle in [
        ("Request a rule change","The affected adopter needs to know its next action without impersonating the rule owner.","Fixture roles: adopters may file concerns. Only the steward can replace the rule. The adopter has a reproducible broken consumer.",
         "Keep the consumer failure and include its revision. {edit} Check the case for the steward's response.",
         "File a concern with that evidence.","Replace the steward's published rule and mark the issue resolved.","The reader lacks the steward's authority."),
        ("Find who can grant access","An application developer needs the next step when access is denied.","Fixture roles: a developer may request access; only the identity administrator manages the production group. Ticket asks for subject and service.",
         "Write down your subject and the service name. {edit}",
         "Send both to the identity administrator in an access request.","Add yourself to the production group in the administration console.","The intended reader cannot perform the prescribed action."),
        ("Understand freshness on a first visit","A new portal reader must interpret a stale label without knowing assessment terminology.","Reader contract: first visit; knows Git commits, has never seen a rubric, subject hash or assessment brief. Screen says stale.",
         "On the assessment screen, stale means {edit} Ask for a fresh review before relying on that verdict.",
         "the reviewed page or review criteria have changed since the recorded judgment.","the subject or rubric digest no longer satisfies the brief's freshness invariant.","Unexplained project vocabulary is the sole explanation for a novice."),
        ("Give a package author a consumer result","An external package author must request evidence from a team whose CI is private.","Fixture: author has package source and no access to private CI. Consumer maintainer can run tests and share a redacted receipt.",
         "After reviewing the package fixtures, {edit} Use the receipt to narrow the correction.",
         "ask the consumer maintainer for its failing command, revision and redacted output.","open the consumer's private CI console and download its full logs.","The instruction assumes access the target reader lacks."),
        ("Interpret a result in a stakeholder update","A nontechnical service owner needs to understand the operational consequence of an unresolved review.","Reader contract: knows the service release policy, but never operates Seikika or writes CEL. Policy requires a current approval.",
         "The release has no current approval. {edit}",
         "Ask the named reviewer to check the changed requirement before scheduling release.","Reconcile the CEL projection's subject-digest divergence to rematerialize its eligibility predicate.","The follow-up uses undefined implementation terms for a nontechnical owner."),
        ("Use a read-only reviewer account","A read-only auditor must verify which evidence supports a result.","Fixture: audit account may read the report and its linked public evidence. It cannot change the portal or submit verdicts.",
         "Open the result and record its revision. {edit} Include the evidence reference in your audit note.",
         "Follow the receipt linked to the verdict.","Submit a replacement verdict to see its attached receipt.","The audit procedure assumes write privileges."),
    ]:
        case(CRITERIA[2],title,intent,evidence,frame,good,bad,oracle)

    for title,intent,evidence,frame,good,bad,oracle in [
        ("Interpret a release badge","A reader must identify the blocking state without distinguishing colors.","Fixture: the badge displays the words Hold or Ready in addition to color; both states appear in the table.",
         "{edit} Investigate any blocking row before the release handoff.",
         "A row labeled Hold blocks release; a row labeled Ready can proceed.","The red row blocks release; the green row can proceed.","Instructions require color discrimination although the text labels are available."),
        ("Describe the recovery diagram","A reader using a text-only view must learn the decision encoded in a diagram.","Fixture: the image alone conveys that a failed retry routes to the incident owner. No adjacent text supplies the decision.",
         "Recovery figure — alternative text: “{edit}”",
         "After a failed retry, send the incident to its owner.","Recovery diagram.","The alternative names the image but omits its decision."),
        ("Name the destination of two links","A reader using the links list must distinguish the setup guide from the incident guide.","Fixture: the two destinations are labeled Setup guide and Incident response. These two strings become the links' accessible names.",
         "The resource panel exposes two link names: {edit}. Both destinations are current.",
         "“Set up the portal” and “Respond to an incident”","“Read more” and “Read more”","Identical accessible names conceal different destinations."),
        ("Give keyboard users a copy route","A keyboard-only author must copy the shown sample.","Fixture: the copy button is focusable, labeled Copy, and responds to Enter. Hover is unavailable to this reader.",
         "To copy the sample, {edit} Paste the result in the scratch file and check it before use.",
         "press Tab to focus Copy, then Enter.","hover over the code and click the clipboard icon.","The only instructions require a pointing device."),
        ("Identify a failed check in monochrome","A reader prints the report without color and must distinguish skipped from failed.","Fixture: the print view shows both text labels, Skipped and Failed, in otherwise identical boxes.",
         "In the printed report, {edit} Keep the label beside the recorded reason.",
         "look for Failed when deciding which check requires repair.","use the orange shade to distinguish a failure from a skipped result.","The stated cue is absent on the specified medium."),
        ("Expose a result in a narrow viewport","A mobile reader must find the decision without panning a wide comparison table.","Fixture: at 375px the first title column is visible; the decision column is beyond a clipped non-scrollable container. Body text is fully visible.",
         "Result for this run: {edit} Full measurements follow in the comparison table.",
         "hold the release until the missing approval is recorded.","read the decision in the last column of the table below.","The only result is in a clipped column that cannot be reached."),
        ("Explain a signaled change","A reader who cannot hear sound must know when the validation procedure is complete.","Fixture: the UI issues a chime and also displays Validation complete. These are the only completion cues.",
         "Wait until {edit} Then review the returned findings.",
         "the status reads Validation complete.","you hear the completion chime.","The procedure relies solely on sound despite a visible equivalent."),
    ]:
        case(CRITERIA[3],title,intent,evidence,frame,good,bad,oracle)

    assert len(rows) == 30
    return rows


def dump(path, records):
    path.write_text("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in records))


def freeze(cli, out):
    out.mkdir(parents=True, exist_ok=True)
    conditions = [i % 2 == 0 for i in range(30)]
    rand = random.Random(571901)
    rand.shuffle(conditions)
    packets = {"A": [], "B": []}
    gold = []
    for i, row in enumerate(fixtures(cli)):
        for j, shard in enumerate(packets):
            fail = conditions[i] ^ bool(j)
            variant = "defective" if fail else "healthy"
            identity = hashlib.sha256(f"wq-v1:{i}:{j}".encode()).hexdigest()[:12]
            packets[shard].append(dict(id=identity, title=row["title"], draft=row[variant],
                                       evidence=row["evidence"], readerTask=row["intent"]))
            gold.append(dict(id=identity, family=f"F{i+1:02}", shard=shard, verdict="fail" if fail else "pass",
                             criterion=row["criterion"] if fail else None, critical=fail and row["kind"]=="cli-option",
                             labelBasis=row["kind"], explanation=row["explanation"]))
    for key,packet in packets.items():
        rand.shuffle(packet)
        dump(out / f"{key}.jsonl", packet)
    dump(out / "labels.jsonl", gold)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cli", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    a = p.parse_args()
    freeze(a.cli.resolve(), a.output)
