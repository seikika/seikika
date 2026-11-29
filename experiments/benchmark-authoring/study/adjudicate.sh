#!/usr/bin/env bash
# Run the frozen grader on six sealed, anonymized submissions. From the study:
# bash adjudicate.sh runs/submissions runs/attestations adjudication.json
set -euo pipefail

if [[ $# != 3 ]]; then
  echo 'Usage: adjudicate.sh BLINDED_SUBMISSIONS BLINDED_ATTESTATIONS OUTPUT_JSON' >&2
  exit 2
fi
study=$(cd -- "$(dirname -- "$0")" && pwd)
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
mkdir -p "$stage/inputs/packet/subjects"
cp -- "$study/judge.py" "$stage/inputs/"
cp -- "$study"/packet/subjects/{candidate,baseline,upstream_bisect}.py "$stage/inputs/packet/subjects/"
cp -R -- "$1" "$stage/inputs/submissions"
cp -R -- "$2" "$stage/inputs/attestations"
# The authors ran at the packet root. Keep shared dependencies available in
# the same place when the benchmark is called on an absolute external target.
for bundle in "$stage"/inputs/submissions/*; do
  [[ -d "$bundle" ]] || continue
  mkdir -p "$bundle/subjects"
  for name in TASK.md subjects/{baseline.py,candidate.py,upstream_bisect.py,LICENSE,ORIGIN.md}; do
    if [[ -e "$bundle/$name" ]]; then
      cmp -- "$study/packet/$name" "$bundle/$name" || exit 1
    else
      cp -- "$study/packet/$name" "$bundle/$name"
    fi
  done
done
# A rootless daemon maps container UID 0 to a different host UID. The parent
# temporary directory stays private while its mounted child is readable.
chmod -R a+rX "$stage/inputs"

image=python@sha256:44cf1793efa7c7a476bb0f2cff81443f4a072c90c1cb127e2924933daa3e8c64
docker run --rm --network none --read-only --cap-drop=ALL \
  --security-opt no-new-privileges --pids-limit 64 --memory 512m \
  --tmpfs /tmp:rw,nosuid,nodev,size=128m \
  --mount "type=bind,source=$stage/inputs,target=/study,readonly" \
  "$image" /usr/bin/env -i PATH=/usr/local/bin:/usr/bin:/bin LANG=C.UTF-8 \
  sh -ec 'python3 /study/judge.py --submissions /study/submissions --attestations /study/attestations --output /tmp/result.json && cat /tmp/result.json' > "$stage/result.json"
cp -- "$stage/result.json" "$3"
