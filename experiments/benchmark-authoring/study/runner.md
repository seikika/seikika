# Author isolation and receipts

The author harness is Pi 0.73.1 using Workers AI `@cf/zai-org/glm-4.7-flash` through the OpenAI-compatible Chat Completions API. Each author starts in an empty host directory with session persistence, ambient instructions, automatic skills and extension discovery disabled. The only enabled tools are `shell` and `run_benchmark` from the pinned extension. In both conditions the author reads project files from `/work`. The standard condition adds the compiled skill and the project files needed to check it. Each arm has identical access to the same three Seikika executables. A complete skill read is counted when its text appears in tool output. The receipt also records individual calls to the normal `seikika skills check` CLI, returned entity and finding count where available, and failures with no returned entity.

Each tool launches a fresh Python container with a read-only root, 768 MiB memory limit, one CPU, no network, no added capabilities and the host user's mapped UID. The only writable persistent mount is that author’s disposable workspace. The other mounts contain three read-only executables and the read-only Seikika CLI observer. No grader, repository checkout, other author workspaces, Docker socket, cloud credentials or author allocation is mounted. The host serializes tool calls and captures the command, status, output, changed file paths and elapsed time. A measured run selects a public subject by name. The host records the current benchmark, subject and plan hashes before invoking the requested Python command. Neither CLI prose nor the author's report can generate a successful execution receipt. Command output is capped at 32 KiB per stream. Each call has 90 seconds. Every author gets 32 completed model turns, 4096 output tokens per turn and 900 seconds of wall time. The SDK reports token usage. Elapsed times include tool container startup.

## Reproduce

Use Python 3.11+ on a Linux host with local Docker, a writable study state directory, a Workers AI account with inference permission, and Node with Pi installed. Set `CLOUDFLARE_API_TOKEN` in the model-host process. For an account token with access to multiple accounts set `AUTHOR_PROVIDER_URL` to the selected account’s Workers AI OpenAI-compatible base URL. Configure Docker socket access with `AUTHOR_DOCKER_HOST` if the local endpoint differs from `unix:///var/run/docker.sock`.

From the frozen checkout, install Pi and pre-pull the pinned Python image. Build three executables from the frozen Seikika source. Place only copies of `seikika`, `seikika-connector-workspace` and `seikika-connector-runner` in an external binaries directory. Stripping debug symbols is permitted; the per-run receipt records the exact binary hashes. The following commands expect absolute paths in the variables naming external private directories.

```sh
npm install --prefix "$PI_INSTALL" --ignore-scripts --no-audit --no-fund @mariozechner/pi-coding-agent@0.73.1
docker pull python@sha256:5b5fe805d367f8f5a359ded6ab2652b7f9a206453ee6ee789c0045ba6ec15016
python3 .seikika/author-benchmark/stage.py "$TREATMENT"
study=experiments/benchmark-authoring/study
python3 "$study/runner-batch.py" allocate --state "$PRIVATE_STATE" --out "$BLIND_RESULTS"
python3 "$study/runner-batch.py" dispatch --state "$PRIVATE_STATE" --out "$BLIND_RESULTS" \
  --packet "$study/packet" --treatment "$TREATMENT" --binaries "$BINARIES" \
  --pi "$PI_INSTALL/node_modules/.bin/pi" --revision "$(git rev-parse HEAD)"
```

The assignment file is private until adjudication. Its published SHA-256 fixes six anonymous slots in advance, one randomly ordered pair of arms in each of three sequential blocks. Peers within a block run concurrently. The adjudicator receives the public packet, submitted file deltas and the measured run attestations. The custodian retains the richer receipts and raw Pi event stream separately. After independent verdicts have been sealed, run `runner-batch.py disclose --state "$PRIVATE_STATE" --out "$BLIND_RESULTS"`. The published receipts include authored tool calls, observed outputs, timings, usage, arm and final response. The raw event stream contains private model reasoning and remains outside publication.
