"""Local smoke test for a reviewed gate. This helper is not a security sandbox."""
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile


def check(gate, kit, tools, cargo):
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        work = folder / "mirror"
        shutil.copytree(kit, work)
        isolated = folder / "trusted/gate.py"
        isolated.parent.mkdir()
        shutil.copyfile(gate, isolated)
        env = dict(PATH=os.pathsep.join([str(tools), str(cargo), "/usr/bin", "/bin"]),
                   HOME=tmp, TMPDIR=tmp, CARGO_NET_OFFLINE="true", CARGO_TARGET_DIR=str(folder / "target"),
                   LC_ALL="C.UTF-8")
        process = subprocess.Popen([sys.executable, "-IB", isolated], cwd=work, env=env,
                                   stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            output, _ = process.communicate(timeout=45)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            process.communicate()
            raise
        return process.returncode, output.decode(errors="replace")


if __name__ == "__main__":
    here = Path(__file__).resolve().parent
    code, output = check(here / "gate.py", here / "kit", here / "bin", here / "bin")
    print(output[-2200:])
    sys.exit(code)
