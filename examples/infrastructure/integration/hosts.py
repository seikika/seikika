"""Run configuration managers twice on disposable, network-isolated host filesystems."""

from lab import execute

# The preview must predict a change while leaving the target absent. A second live
# read verifies the managed bytes and mode. The fixture source goes in via stdin.
MANAGERS = {
    "Puppet": (
        "puppet/puppet-agent:7.20.0",
        "route.pp",
        "puppet apply --noop --detailed-exitcodes /tmp/route.pp || test $? -eq 2",
        "puppet apply /tmp/route.pp",
        "Notice:",
        "west",
    ),
    "Chef Infra (Cinc)": (
        "seikika-iac-cinc:19.4.46",
        "route.rb",
        "/opt/cinc/bin/cinc-apply /tmp/route.rb --why-run",
        "/opt/cinc/bin/cinc-apply /tmp/route.rb",
        "fixture-route.conf",
        "central",
    ),
    "Salt": (
        "saltstack/salt:3006.0",
        "route.sls",
        "salt-call --local --retcode-passthrough --file-root=/tmp state.apply route test=True",
        "salt-call --local --retcode-passthrough --file-root=/tmp state.apply route",
        "fixture-route.conf",
        "east",
    ),
}


def managed_host(stack, source):
    image, recipe, preview, apply, marker, region = MANAGERS[stack["framework"]]
    path = "/tmp/fixture-route.conf"
    script = f"""
set -eu
cat > /tmp/{recipe}
test ! -e {path}
( {preview} ) > /tmp/prediction 2>&1 || {{ cat /tmp/prediction; exit 1; }}
cat /tmp/prediction
test ! -e {path}
echo ---APPLY---
{apply}
echo ---OBSERVED---
cat {path}
stat -c '%a' {path}
"""
    stdout = execute(
        "docker",
        "run",
        "--rm",
        "-i",
        "--network",
        "none",
        "--entrypoint",
        "sh",
        image,
        "-c",
        script,
        input=(source / recipe).read_text(),
    )
    prediction, tail = stdout.split("---APPLY---", 1)
    content = tail.split("---OBSERVED---", 1)[1].strip().splitlines()
    expected = ["owner=" + stack["owner"], "region=" + region, "600"]
    return {
        "preview": {
            "passed": marker in prediction,
            "detail": f"{preview} on an unconfigured host; file absent after preview",
        },
        "policy": {
            "passed": content[0] == expected[0] and content[-1] == "600",
            "detail": f"{recipe}: observed {content[0]} and mode {content[-1]}",
        },
        "drift": {
            "passed": content == expected,
            "detail": f"Read {path} after apply; compared owner, region and file mode",
        },
    }
