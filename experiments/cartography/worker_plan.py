"""Generate local Terraform plans without a real token, state backend or apply step."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from fixtures import ROOT

ACCOUNT = "a" * 32
GATE = ROOT / "integrations/cloud/cloudflare_gate.py"


def exercise(root):
    env = {
        k: os.environ[k]
        for k in (
            "PATH",
            "TF_CLI_CONFIG_FILE",
            "HTTPS_PROXY",
            "HTTP_PROXY",
            "NO_PROXY",
            "SSL_CERT_FILE",
        )
        if k in os.environ
    }
    env.update(HOME=str(root), CHECKPOINT_DISABLE="1", TF_IN_AUTOMATION="1")

    def terraform(*args):
        return subprocess.check_output(
            ["terraform", *args], env=env, cwd=root, timeout=180
        )

    (root / "provider.tf").write_text("""
terraform {
  required_providers {
    cloudflare = { source = "cloudflare/cloudflare", version = "5.10.1" }
  }
}
provider "cloudflare" {
  api_token = "0000000000000000000000000000000000000000"
}
""")
    terraform("init", "-input=false", "-backend=false")
    outcomes = {}
    for label, value, expected in [
        ("disabled", "false", 1),
        ("enabled", "true", 0),
        ("unknown", 'terraform_data.value.id != ""', 2),
    ]:
        text = f'''resource "cloudflare_workers_script" "demo" {{
  account_id = "{ACCOUNT}"
  script_name = "telemetry-demo"
  content = "export default {{fetch() {{ return new Response('Demo') }} }}"
  observability = {{ enabled = {value} }}
}}
'''
        if expected == 2:
            text += 'resource "terraform_data" "value" {}\n'
        (root / "worker.tf").write_text(text)
        terraform("plan", "-refresh=false", "-input=false", "-out=plan")
        doc = terraform("show", "-json", "plan")
        result = subprocess.run(
            [sys.executable, "-B", GATE, "--account", ACCOUNT, "-"],
            cwd=root,
            env=env,
            input=doc,
            capture_output=True,
            timeout=90,
        )
        outcome = json.loads(result.stdout)
        if (
            result.returncode != expected
            or outcome["status"] != ("pass", "fail", "unknown")[expected]
        ):
            raise ValueError("unexpected result for " + label)
        if expected != 2 and outcome["scripts"] != {
            "cloudflare_workers_script.demo": outcome["status"]
        }:
            raise ValueError("wrong subject")
        outcomes[label] = outcome["status"]
    return outcomes


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        print(json.dumps(exercise(Path(tmp)), indent=2))
