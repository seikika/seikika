#!/usr/bin/env bash
# GitLab acceptance (docs/design/forges.md §6): federated actions on a real GitLab started on this
# machine (scripts/gitlab/harness.sh: GitLab CE and a GitLab Runner in Docker). An org portal
# lists private GitLab projects and a plain git repository; changes become merge requests; a
# child that runs in its own CI gets a pipeline, whose job runs `seikika run` with the parent's
# signed grant and keeps the run record as an artifact. No Postgres.
# Usage: scripts/gitlab-acceptance.sh   (starts the harness if it isn't running; KEEP=1 keeps $WORK)
set -euo pipefail
# Refusal checks suspend errexit so they can assert the command's exit code themselves.
unexpected_failure() {
  if [[ $- == *e* ]]; then
    echo "FAIL: line $2 exited $1; last output: ${OUT:-}" >&2
  fi
}
trap 'unexpected_failure "$?" "$LINENO"' ERR
cd "$(dirname "$0")/.."
BIN=$(cd "${SEIKIKA_BIN_DIR:-target/debug}" && pwd)
EX=$PWD/examples/federated-actions
WORK=$(mktemp -d)
export SEIKIKA_BIN_DIR=$BIN
ENVFILE=$(scripts/gitlab/harness.sh up) # also checks that jobs run the binaries in $BIN
# The harness returns the owner-only environment file it generated.
# shellcheck source=/dev/null
. "$ENVFILE"
HOST=${GITLAB_URL#http://}
export SEIKIKA_STATE_DIR=$WORK/state SEIKIKA_CONNECTORS_DIR=$BIN HOME=$WORK/home
mkdir -p "$HOME"
# Git reads its config from that HOME only: no system config either (#490).
export GIT_CONFIG_NOSYSTEM=1
git config --global user.name acceptance && git config --global user.email acceptance@example.com
git config --global credential.helper store && git config --global init.defaultBranch main
cleanup() { [ -n "${KEEP:-}" ] && echo "kept $WORK" || rm -rf "$WORK"; }
trap cleanup EXIT
fail() {
  echo "FAIL: $*" >&2
  exit 1
}
field() { python3 -c "import json,sys; d=json.load(sys.stdin); print(eval('d'+sys.argv[1]))" "$1"; }
run() { (cd "$1" && shift && "$BIN/seikika" run "$@" -o json); }
# gl METHOD PATH [curl args]: the GitLab API as root; prints the JSON body, fails on an HTTP error.
gl() {
  local m=$1 p=$2
  shift 2
  curl -sf -X "$m" -H "PRIVATE-TOKEN: $GITLAB_ROOT_TOKEN" "$GITLAB_URL/api/v4$p" "$@"
}
enc() { python3 -c "import sys, urllib.parse; print(urllib.parse.quote(sys.argv[1], safe=''))" "$1"; }
user() { # user NAME: create (or find) a GitLab user and print its id
  gl GET "/users?username=$1" | field "[0]['id']" 2>/dev/null ||
    gl POST /users --data "username=$1" --data "name=$1" --data "email=$1@acme.test" \
      --data "password=Pw-$(openssl rand -hex 12)" --data skip_confirmation=true | field "['id']"
}
merge() { # merge PROJECT_ID IID [curl args]: once GitLab has worked out that it can
  for _ in $(seq 1 30); do
    [ "$(gl GET "/projects/$1/merge_requests/$2" | field "['detailed_merge_status']")" = mergeable ] && break
    sleep 1
  done
  gl PUT "/projects/$1/merge_requests/$2/merge" "${@:3}" >/dev/null
}
refuse_pushes() { # refuse_pushes PROJECT_ID: nobody can push to main, once GitLab applies the rule
  # GitLab caches whether a branch is protected. Something that reads the branch between these two
  # calls can store "not protected" after the new rule clears the cache, and GitLab then accepts
  # pushes that the rule forbids. Saving the rule again clears the cache.
  gl DELETE "/projects/$1/protected_branches/main" >/dev/null
  gl POST "/projects/$1/protected_branches" --data name=main --data push_access_level=0 --data merge_access_level=40 >/dev/null
  for _ in $(seq 1 10); do
    sleep 1
    [ "$(gl GET "/projects/$1/repository/branches/main" | field "['protected']")" = True ] && return 0
    echo "   GitLab reports main as unprotected although the rule exists; saving the rule again" >&2
    gl PATCH "/projects/$1/protected_branches/main" --data allow_force_push=false >/dev/null
  done
  fail "GitLab still reports main of project $1 as unprotected"
}
publish() { # publish DIR PROJECT: push DIR's files as PROJECT's main (a new project's repository can lag)
  git -C "$1" init -q && git -C "$1" add -A && git -C "$1" commit -qm init
  local out
  for _ in $(seq 1 10); do
    out=$(git -C "$1" push -q "$GITLAB_URL/$2.git" HEAD:main 2>&1) && return 0
    sleep 3
  done
  fail "push to $2: $out"
}

ORG=acme-$(date +%s)
echo "0. a GitLab org ($ORG): users, a group and a subgroup, private projects with repo portals; a plain git repository"
for u in ann bob carol dave erin; do user $u >/dev/null; done
BOT=$(user seikika)
BOT_TOKEN=$(gl POST "/users/$BOT/personal_access_tokens" --data name=acceptance --data "scopes[]=api" \
  --data "scopes[]=write_repository" --data "expires_at=$(date -d '+2 days' +%F)" | field "['token']")
printf 'http://seikika:%s@%s\n' "$BOT_TOKEN" "$HOST" >"$HOME/.git-credentials"
G=$(gl POST /groups --data "name=$ORG" --data "path=$ORG" --data visibility=private | field "['id']")
PLATFORM=$(gl POST /groups --data name=platform --data path=platform --data "parent_id=$G" --data visibility=private | field "['id']")
gl POST "/groups/$G/members" --data "user_id=$BOT" --data access_level=40 >/dev/null
project() { # project NAMESPACE_ID NAME: a private project the bot can push to with its job token
  local id
  id=$(gl POST /projects --data "name=$2" --data "namespace_id=$1" --data visibility=private | field "['id']")
  gl PUT "/projects/$id" --data ci_push_repository_for_job_token_allowed=true >/dev/null
  echo "$id"
}
ALPHA=$(project "$G" alpha)
GAMMA=$(project "$PLATFORM" gamma)
mkdir -p "$WORK/src"
cp -r "$EX/gitlab-repo" "$WORK/src/alpha" && cp -r "$EX/gitlab-repo" "$WORK/src/gamma"
rm "$WORK/src/alpha/.gitlab-ci.yml"
sed -i 's/name: gitlab-repo/name: alpha/; s/runner: {type: ci}/runner: {type: local}/' "$WORK/src/alpha/.seikika/seikika.yaml"
sed -i 's/name: gitlab-repo/name: gamma/' "$WORK/src/gamma/.seikika/seikika.yaml"
for r in alpha gamma; do echo "# $r" >"$WORK/src/$r/README.md"; done
publish "$WORK/src/alpha" "$ORG/alpha"
publish "$WORK/src/gamma" "$ORG/platform/gamma"
git init -q --bare -b main "$WORK/hosts/delta.git" && cp -r "$EX/minimal-repo" "$WORK/src/delta"
sed -i 's/name: minimal-repo/name: delta/' "$WORK/src/delta/.seikika/seikika.yaml"
git -C "$WORK/src/delta" init -q && git -C "$WORK/src/delta" add -A && git -C "$WORK/src/delta" commit -qm init
git -C "$WORK/src/delta" push -q "$WORK/hosts/delta.git" HEAD:main
cp -r "$EX/gitlab-org" "$WORK/org"
sed "s#https://gitlab.acme.dev#$GITLAB_URL#; s#acme/#$ORG/#g; s#group: acme\$#group: $ORG#" "$EX/gitlab-org/seikika.yaml" >"$WORK/org/seikika.yaml"
echo "    - git: ../hosts/delta.git" >>"$WORK/org/seikika.yaml"
export GITLAB_TOKEN=$BOT_TOKEN
"$BIN/seikika" validate "$WORK/org" | tail -1

echo "1. the org portal lists every child's actions: two private GitLab projects and a plain git repository"
OUT=$(run "$WORK/org") || fail "listing the org's actions: $OUT"
N=$(echo "$OUT" | field "['actions'].__len__()")
[ "$N" = 5 ] || fail "the org should offer 5 actions (alpha 2, gamma 2, delta 1), got $N: $OUT"
KEY=$(echo "$OUT" | field "['approval_key']")
echo "   5 actions from 3 children; the org signs with $KEY"

echo "2. a change on a GitLab child is a merge request; merged, the run succeeds"
OUT=$(run "$WORK/org" add-license --entity portal:alpha -i spdx=MIT --as ann --yes)
[ "$(echo "$OUT" | field "['state']")" = proposed ] || fail "add-license on alpha: $OUT"
RID=$(echo "$OUT" | field "['id']")
MR=$(echo "$OUT" | field "['outputs']['review']['url']") || fail "no merge request in the record: $OUT"
IID=${MR##*/}
[ "$(gl GET "/projects/$ALPHA/merge_requests/$IID" | field "['state']")" = opened ] || fail "the merge request is not open: $MR"
[ "$(run "$WORK/org" --verify "$RID" --as ann | field "['state']")" = proposed ] || fail "an open merge request should stay proposed"
merge "$ALPHA" "$IID"
[ "$(run "$WORK/org" --verify "$RID" --as ann | field "['state']")" = succeeded ] || fail "the merged merge request was not observed"
echo "   $MR: opened by the org portal, proposed while open, succeeded once merged"
OUT=$(run "$WORK/org" add-license --entity portal:alpha -i spdx=Apache-2.0 --as ann --yes)
RID=$(echo "$OUT" | field "['id']")
MR=$(echo "$OUT" | field "['outputs']['review']['url']")
IID=${MR##*/}
merge "$ALPHA" "$IID" --data squash=true
OUT=$(run "$WORK/org" --verify "$RID" --as ann)
[ "$(echo "$OUT" | field "['state']")" = succeeded ] || fail "a squash-merged merge request was not observed: $OUT"
echo "   $MR, squash-merged: succeeded"

echo "3. a child with runner {type: ci} runs in its own pipeline, with the org's signed approval"
git clone -q "$GITLAB_URL/$ORG/platform/gamma.git" "$WORK/review/gamma"
sed -i "s/ed25519:0\{64\}/$KEY/" "$WORK/review/gamma/.seikika/seikika.yaml"
git -C "$WORK/review/gamma" commit -qam "accept the org portal's approvals" && git -C "$WORK/review/gamma" push -q 2>/dev/null
set +e
OUT=$(run "$WORK/org" add-code-of-conduct --entity portal:gamma -i contact=conduct@acme.dev --as ann --yes)
CODE=$?
set -e
[ $CODE = 3 ] || fail "add-code-of-conduct on gamma should await approval ($CODE): $OUT"
RID=$(echo "$OUT" | field "['id']")
set +e
OUT=$(run "$WORK/org" --approve "$RID" --as bob --wait)
CODE=$?
set -e
[ $CODE = 0 ] && [ "$(echo "$OUT" | field "['state']")" = succeeded ] || fail "approved add-code-of-conduct on gamma ($CODE): $OUT"
PIPE=$(echo "$OUT" | field "['outputs']['pipeline']")
gl GET "/projects/$GAMMA/repository/files/CODE_OF_CONDUCT.md/raw?ref=main" | grep -q conduct@acme.dev || fail "CODE_OF_CONDUCT.md is not on gamma's main"
echo "$OUT" | field "['verification']['by']" | grep -qx "child pipeline" || fail "the verification should be the child pipeline's: $OUT"
echo "   $PIPE: ann requested, bob approved, gamma's own job ran it and pushed to main; the org read the record from the job's artifact"

echo "4. inputs reach the child's job as data: quotes, \$VARS, \$(commands), newlines and GitLab's own \$[[ ]]"
cat >"$WORK/review/gamma/.seikika/actions/fingerprint.yaml" <<'YAML'
actions:
  - name: fingerprint
    kind: Portal
    description: Print the SHA-256 of the text it was given.
    unverified: true
    inputs: {type: object, required: [text], properties: {text: {type: string}}}
    executor:
      type: command
      run: >-
        printf '{"sha256": "%s"}\n'
        "$(printf '%s' "$SEIKIKA_INPUT_TEXT" | sha256sum | cut -c1-64)"
YAML
git -C "$WORK/review/gamma" pull -q --rebase && git -C "$WORK/review/gamma" add -A
git -C "$WORK/review/gamma" commit -qm fingerprint && git -C "$WORK/review/gamma" push -q 2>/dev/null
TEXT=$(printf '%s\n%s' "it's \"quoted\" \$HOME \$(id) \`id\` \$[[ inputs.grant ]] %s {a: [b]}" 'second line: # not a comment')
set +e
OUT=$(run "$WORK/org" fingerprint --entity portal:gamma -i "text=$TEXT" --as ann --yes --wait)
CODE=$?
set -e
[ $CODE = 4 ] && [ "$(echo "$OUT" | field "['state']")" = unverified ] || fail "fingerprint on gamma should end unverified ($CODE): $OUT"
WANT=$(printf '%s' "$TEXT" | sha256sum | cut -c1-64)
[ "$(echo "$OUT" | field "['child']['outputs']['sha256']")" = "$WANT" ] || fail "the job saw other text than was sent: $OUT"
PID=$(echo "$OUT" | field "['outputs']['pipeline_id']")
[ "$(gl GET "/projects/$GAMMA/pipelines/$PID" | field "['status']")" = success ] || fail "an unverified run should not fail its pipeline"
echo "   the job hashed exactly the text sent; unverified (exit 4: the job is a warning, the pipeline passed)"

echo "5. what a child can't choose, a project the forge entry doesn't admit, and a protected main"
sed -i 's/runner: {type: ci}/runner: {type: ci, project: someone\/else}/' "$WORK/review/gamma/.seikika/seikika.yaml"
git -C "$WORK/review/gamma" commit -qam "point the runner elsewhere" && git -C "$WORK/review/gamma" push -q 2>/dev/null
COC=(add-code-of-conduct --entity portal:gamma -i contact=other@acme.dev --as ann)
set +e
OUT=$(run "$WORK/org" "${COC[@]}" --yes 2>&1)
CODE=$?
set -e
[ $CODE = 2 ] && echo "$OUT" | grep -q "portal:gamma offers no actions: .*project" || fail "a child naming its own project should be refused ($CODE): $OUT"
git -C "$WORK/review/gamma" revert --no-edit HEAD >/dev/null && git -C "$WORK/review/gamma" push -q 2>/dev/null
sed -i "s#projects: \[$ORG/\*, $ORG/\*/\*\]#projects: [$ORG/*]#" "$WORK/org/seikika.yaml"
set +e
OUT=$(run "$WORK/org" "${COC[@]}" --yes 2>&1)
CODE=$?
set -e
[ $CODE = 1 ] && echo "$OUT" | grep -q "does not list" || fail "a project outside forges[].projects should be refused ($CODE): $OUT"
sed -i "s#projects: \[$ORG/\*\]#projects: [$ORG/*, $ORG/*/*]#" "$WORK/org/seikika.yaml"
refuse_pushes "$GAMMA"
set +e
OUT=$(run "$WORK/org" "${COC[@]}" --yes)
CODE=$?
set -e
RID=$(echo "$OUT" | field "['id']")
set +e
OUT=$(run "$WORK/org" --approve "$RID" --as bob --wait 2>&1)
CODE=$?
set -e
[ $CODE = 1 ] && echo "$OUT" | grep -qi "protected branch" || fail "a push GitLab refuses should fail the run with GitLab's message ($CODE): $OUT"
gl GET "/projects/$GAMMA/repository/files/CODE_OF_CONDUCT.md/raw?ref=main" | grep -q other@acme.dev && fail "the refused push landed"
echo "   refused: a child naming its project (its manifest is invalid, exit 2), a project outside projects: (exit 1),"
echo "   and a push to a protected main failed the run with GitLab's words: $(echo "$OUT" | grep -o "GitLab: [^\\]*" | head -1)"

echo "6. one org, two kinds of host: the plain git child runs in the org's clone"
git clone -q "$WORK/hosts/delta.git" "$WORK/review/delta"
sed -i "s/ed25519:0\{64\}/$KEY/" "$WORK/review/delta/.seikika/actions/add-code-of-conduct.yaml"
git -C "$WORK/review/delta" commit -qam "accept the org portal's approvals" && git -C "$WORK/review/delta" push -q
set +e
OUT=$(run "$WORK/org" add-code-of-conduct --entity portal:delta -i contact=conduct@acme.dev --as ann --yes)
set -e
RID=$(echo "$OUT" | field "['id']")
OUT=$(run "$WORK/org" --approve "$RID" --as bob --wait) || fail "approve on delta: $OUT"
[ "$(echo "$OUT" | field "['state']")" = succeeded ] || fail "add-code-of-conduct on delta: $OUT"
git --git-dir "$WORK/hosts/delta.git" show main:CODE_OF_CONDUCT.md | grep -q conduct@acme.dev || fail "CODE_OF_CONDUCT.md is not on delta's main"
echo "   delta (a bare repository, no forge): approved by bob, pushed and verified from the same org portal"

echo "7. the org portal's own action starts a pipeline: the gitlab-pipeline executor"
DEPLOY=$(project "$G" deploy)
mkdir -p "$WORK/src/deploy"
cat >"$WORK/src/deploy/.gitlab-ci.yml" <<'YAML'
spec:
  inputs:
    environment: {options: [staging, production]}
    seikika_run: {default: ""}
---
deploy:
  variables:
    ENVIRONMENT: $[[ inputs.environment ]]
    RUN: $[[ inputs.seikika_run ]]
  script:
    - echo "deploying to $ENVIRONMENT for $RUN"
YAML
publish "$WORK/src/deploy" "$ORG/deploy"
cat >>"$WORK/org/seikika.yaml" <<YAML
actions:
  - name: deploy
    kind: Portal
    description: Deploy a project, in the deploy project's pipeline.
    unverified: true
    inputs: {type: object, required: [environment], properties: {environment: {type: string}}}
    executor: {type: gitlab-pipeline, forge: "$GITLAB_URL", project: $ORG/deploy}
YAML
"$BIN/seikika" validate "$WORK/org" | tail -1
set +e
OUT=$(run "$WORK/org" deploy --entity portal:gamma -i environment=staging --as ann --yes --wait)
CODE=$?
set -e
[ $CODE = 4 ] && [ "$(echo "$OUT" | field "['state']")" = unverified ] || fail "deploy to staging ($CODE): $OUT"
JOB=$(gl GET "/projects/$DEPLOY/pipelines/$(echo "$OUT" | field "['outputs']['pipeline_id']")/jobs" | field "[0]['id']")
gl GET "/projects/$DEPLOY/jobs/$JOB/trace" | grep -q "deploying to staging for $(echo "$OUT" | field "['id']")" || fail "the job did not get the inputs"
set +e
OUT=$(run "$WORK/org" deploy --entity portal:gamma -i environment=moon --as ann --yes 2>&1)
CODE=$?
set -e
[ $CODE = 1 ] && echo "$OUT" | grep -q "moon" || fail "an input the pipeline refuses should fail with GitLab's reason ($CODE): $OUT"
echo "   deploy: a pipeline with typed inputs, its job saw them; an option GitLab refuses failed the run with its reason"
echo "8. approvers are a GitLab group: the org portal reads it with its gitlab connector"
RELEASE=$(gl POST /groups --data name=release --data path=release --data "parent_id=$G" --data visibility=private | field "['id']")
for u in dave erin; do gl POST "/groups/$RELEASE/members" --data "user_id=$(user $u)" --data access_level=30 >/dev/null; done
gl POST "/groups/$RELEASE/members" --data "user_id=$(user carol)" --data access_level=10 >/dev/null
"$BIN/seikika" connector test --name gitlab --portal "$WORK/org" -- "$BIN/seikika-connector-gitlab" | tail -1
git -C "$WORK/review/delta" pull -q
sed -i "s#approval: .*#approval: \"['group:$ORG/release']\"#" "$WORK/review/delta/.seikika/actions/add-code-of-conduct.yaml"
git -C "$WORK/review/delta" commit -qam "the release group approves" && git -C "$WORK/review/delta" push -q
set +e
OUT=$(run "$WORK/org" add-code-of-conduct --entity portal:delta -i contact=release@acme.dev --as dave --yes)
CODE=$?
set -e
RID=$(echo "$OUT" | field "['id']")
[ $CODE = 3 ] || fail "a group-approved request should await approval ($CODE): $OUT"
for who in dave carol; do
  set +e
  run "$WORK/org" --approve "$RID" --as $who >/dev/null 2>&1
  CODE=$?
  set -e
  [ $CODE = 2 ] || fail "$who should not approve for $ORG/release ($CODE)"
done
gl DELETE "/groups/$RELEASE/members/$(user erin)" >/dev/null
set +e
run "$WORK/org" --approve "$RID" --as erin >/dev/null 2>&1
CODE=$?
set -e
[ $CODE = 2 ] || fail "erin, removed from $ORG/release in GitLab, should not approve ($CODE)"
gl POST "/groups/$RELEASE/members" --data "user_id=$(user erin)" --data access_level=30 >/dev/null
OUT=$(run "$WORK/org" --approve "$RID" --as erin --wait) || fail "erin, back in $ORG/release: $OUT"
[ "$(echo "$OUT" | field "['state']")" = succeeded ] || fail "approved by a GitLab group member: $OUT"
git --git-dir "$WORK/hosts/delta.git" log -1 --format=%B main | grep -q "Approved-By: user:erin" || fail "no Approved-By trailer for erin"
echo "   group:$ORG/release from GitLab: dave (the requester) and carol (a Guest) refused; erin refused once removed in GitLab, then approved once re-added, and it landed"
echo "9. identity: true on the forge: who asks and who approves is whoever GitLab says owns their token"
sed -i '/^    type: gitlab$/a\    identity: true' "$WORK/org/seikika.yaml"
"$BIN/seikika" validate "$WORK/org" | tail -1
pat() { # pat NAME: a read_user token for NAME, in a file
  gl POST "/users/$(user "$1")/personal_access_tokens" --data name=identity --data "scopes[]=read_user" \
    --data "expires_at=$(date -d '+2 days' +%F)" | field "['token']" >"$WORK/$1.token"
}
pat dave
pat erin
NOTICE=(add-code-of-conduct --entity portal:delta -i contact=identity@acme.dev)
set +e
OUT=$(run "$WORK/org" "${NOTICE[@]}" --as dave --yes 2>&1)
CODE=$?
set -e
[ $CODE = 2 ] && echo "$OUT" | grep -q "identity: true" || fail "--as alone should be refused ($CODE): $OUT"
set +e
OUT=$(run "$WORK/org" "${NOTICE[@]}" --as erin --identity-token-file "$WORK/dave.token" --yes 2>&1)
CODE=$?
set -e
[ $CODE = 2 ] && echo "$OUT" | grep -q "user:dave" || fail "--as erin with dave's token should be refused ($CODE): $OUT"
set +e
OUT=$(run "$WORK/org" "${NOTICE[@]}" --identity-token-file "$WORK/dave.token" --yes)
CODE=$?
set -e
[ $CODE = 3 ] && [ "$(echo "$OUT" | field "['requested_by']")" = user:dave ] || fail "dave's token should request as user:dave ($CODE): $OUT"
echo "$OUT" | grep -q -- "--identity-token-file <approver" || fail "the waiting run should say to approve with a token, not --as: $OUT"
RID=$(echo "$OUT" | field "['id']")
set +e
run "$WORK/org" --approve "$RID" --as erin >/dev/null 2>&1
CODE=$?
set -e
[ $CODE = 2 ] || fail "an approval with --as erin alone should be refused ($CODE)"
set +e
SEIKIKA_IDENTITY_TOKEN=glpat-not-a-token run "$WORK/org" --approve "$RID" >/dev/null 2>&1
CODE=$?
set -e
[ $CODE = 2 ] || fail "a token GitLab refuses should be refused ($CODE)"
# The forge lists approvers' account ids: a login GitLab gave to another account cannot approve.
listed() { # listed 'LOGIN: ID, …': set the identity forge's users
  sed -i '/^    users: /d' "$WORK/org/seikika.yaml"
  sed -i "/^    identity: true\$/a\\    users: {$1}" "$WORK/org/seikika.yaml"
}
refused() { # refused PATTERN: erin's token cannot approve, saying PATTERN
  set +e
  OUT=$(SEIKIKA_IDENTITY_TOKEN=$(cat "$WORK/erin.token") run "$WORK/org" --approve "$RID" 2>&1)
  CODE=$?
  set -e
  [ $CODE = 2 ] && echo "$OUT" | grep -q "$1" || fail "erin's token should be refused with '$1' ($CODE): $OUT"
}
listed "dave: $(user dave)"
refused "not among"
listed "dave: $(user dave), erin: $(user dave)"
refused "may have passed to someone else"
listed "dave: $(user dave), erin: $(user erin)"
"$BIN/seikika" validate "$WORK/org" 2>&1 | grep -q "approvers-by-login" && fail "users are listed, yet validate warns"
OUT=$(SEIKIKA_IDENTITY_TOKEN=$(cat "$WORK/erin.token") run "$WORK/org" --approve "$RID" --wait) || fail "erin's token: $OUT"
[ "$(echo "$OUT" | field "['state']")" = succeeded ] || fail "approved with erin's token: $OUT"
grep -rqs "$(cat "$WORK/erin.token")" "$SEIKIKA_STATE_DIR" && fail "a run record holds an identity token"
echo "   --as alone refused, --as against another's token refused, a bad token refused; dave's token requested; erin's refused while unlisted and while listed with dave's account id, then approved once listed with her own; no record holds a token"
echo "10. portal identity: a report built in a pipeline names its project by id, from a verified ID token"
pipeline() { # pipeline PROJECT_ID PIPELINE_ID: wait for it to finish; print its status
  local s=created
  for _ in $(seq 1 120); do
    s=$(gl GET "/projects/$1/pipelines/$2" | field "['status']")
    case $s in success | failed | canceled | skipped) break ;; esac
    sleep 2
  done
  echo "$s"
}
newest() { # newest PROJECT_ID: the id of its newest pipeline, once there is one
  for _ in $(seq 1 30); do
    gl GET "/projects/$1/pipelines?per_page=1" | field "[0]['id']" 2>/dev/null && return 0
    sleep 2
  done
  fail "project $1 started no pipeline"
}
publisher() { # publisher PROJECT_ID PIPELINE_ID OUT: the report job's report.json, and its publisher
  local job
  job=$(gl GET "/projects/$1/pipelines/$2/jobs" |
    python3 -c "import json,sys; print([j['id'] for j in json.load(sys.stdin) if j['name'] == 'report'][0])")
  gl GET "/projects/$1/jobs/$job/artifacts/public/report.json" >"$3"
  python3 -c "import json,sys; print(json.dumps(json.load(open(sys.argv[1]))['publication']['publisher'], sort_keys=True))" "$3"
}
IDP=$(project "$G" identity)
cp -r "$EX/minimal-repo" "$WORK/src/identity"
sed -i 's/name: minimal-repo/name: identity/; s/seikika: "0.1"}/seikika: "0.1", identity: {provider: gitlab}}/' \
  "$WORK/src/identity/.seikika/seikika.yaml"
cat >"$WORK/src/identity/.gitlab-ci.yml" <<'EOF'
workflow:
  rules:
    - if: $CI_PIPELINE_SOURCE == "merge_request_event"
    - if: $CI_COMMIT_BRANCH
report:
  id_tokens:
    SEIKIKA_ID_TOKEN: {aud: seikika}
  script:
    - seikika report .seikika -o web --out public
  artifacts:
    paths: [public/report.json]
wrong-audience:
  id_tokens:
    SEIKIKA_ID_TOKEN: {aud: someone-else}
  script:
    - if seikika identity .seikika 2>refused.txt; then exit 1; fi
    - grep "audience is not seikika" refused.txt
EOF
publish "$WORK/src/identity" "$ORG/identity"
PL=$(newest "$IDP")
[ "$(pipeline "$IDP" "$PL")" = success ] || fail "the identity project's pipeline on main failed (a token for another audience must be refused)"
OUT=$(publisher "$IDP" "$PL" "$WORK/identity-main.json")
WANT="gitlab:$HOST/$IDP"
echo "$OUT" | grep -q "\"id\": \"$WANT\"" && echo "$OUT" | grep -q '"via": "gitlab-oidc"' &&
  echo "$OUT" | grep -q '"ref": "refs/heads/main"' && echo "$OUT" | grep -q '"protected": "true"' ||
  fail "a report on main should be $WANT from a verified token, on protected refs/heads/main: $OUT"
echo "   main: $WANT, via gitlab-oidc, ref refs/heads/main, protected; a token for another audience refused"
FRANK=$(user frank)
gl POST "/projects/$IDP/members" --data "user_id=$FRANK" --data access_level=20 >/dev/null
FORK=$(gl POST "/projects/$IDP/fork" -H "Sudo: frank" --data "path=identity-fork-$IDP" --data "name=identity-fork-$IDP" | field "['id']")
for _ in $(seq 1 30); do
  [ "$(gl GET "/projects/$FORK" | field "['import_status']")" = finished ] && break
  sleep 2
done
gl POST "/projects/$FORK/repository/commits" -H "Sudo: frank" -H "Content-Type: application/json" --data \
  '{"branch": "main", "commit_message": "A fork change", "actions": [{"action": "create", "file_path": "NOTES.md", "content": "hi"}]}' >/dev/null
IID=$(gl POST "/projects/$FORK/merge_requests" -H "Sudo: frank" --data source_branch=main --data target_branch=main \
  --data "target_project_id=$IDP" --data "title=From the fork's main" | field "['iid']")
# A merge request just opened is still being prepared, and GitLab refuses its pipeline until then.
PL=
for _ in $(seq 1 30); do
  PL=$(gl POST "/projects/$IDP/merge_requests/$IID/pipelines" 2>/dev/null | field "['id']") && break
  sleep 2
done
[ -n "$PL" ] || fail "GitLab created no pipeline in the parent for merge request !$IID"
[ "$(gl GET "/projects/$IDP/pipelines/$PL" | field "['project_id']")" = "$IDP" ] || fail "the merge request's pipeline should run in the parent"
[ "$(pipeline "$IDP" "$PL")" = success ] || fail "the fork's merge request pipeline in the parent failed"
OUT=$(publisher "$IDP" "$PL" "$WORK/identity-fork.json")
echo "$OUT" | grep -q "\"id\": \"$WANT\"" && echo "$OUT" | grep -q "\"source\": \"gitlab:$HOST/$FORK\"" &&
  ! echo "$OUT" | grep -q '"ref"' && ! echo "$OUT" | grep -q '"workflow"' ||
  fail "a fork's merge request run in the parent should name its source and no ref or workflow: $OUT"
echo "   a fork's merge request from its own main, run in the parent: $WANT with source gitlab:$HOST/$FORK, no ref"
mkdir -p "$WORK/identity-org"
cat >"$WORK/identity-org/seikika.yaml" <<EOF
apiVersion: seikika.com/v1alpha1
portal: {name: identity-org, owner: group:platform, seikika: "0.5"}
federation:
  reportSources:
    main:
      title: Main
      audience: public
      command: [cat, ../identity-main.json]
      publisher: {id: "$WANT", attributes: {ref: refs/heads/main}}
    fork:
      title: Fork
      audience: public
      command: [cat, ../identity-fork.json]
      publisher: {id: "$WANT", attributes: {ref: refs/heads/main}}
EOF
"$BIN/seikika" report "$WORK/identity-org" -o web --out "$WORK/identity-org/out" >/dev/null
OUT=$(python3 -c "
import json, sys
r = json.load(open(sys.argv[1]))
print(' '.join(c['key'] + '=' + c['source']['status'] for c in sorted(r['children'], key=lambda c: c['key'])))
" "$WORK/identity-org/out/report.json")
[ "$OUT" = "fork=unavailable main=fresh" ] || fail "a parent pinned to $WANT on refs/heads/main should take main and refuse the fork: $OUT"
echo "   a parent pinned to $WANT on refs/heads/main takes main's report and refuses the fork's"
echo "GitLab acceptance: all checks passed"
