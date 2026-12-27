#!/usr/bin/env bash
# Read a public repository of each hosted service without an account, and compare every file with
# its clone. The repositories belong to the services' own makers. Needs the network, git and cargo.
#
#   experiments/real-integrations/code-hosts/public.sh
set -euo pipefail
cd "$(dirname "$0")/../../.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
unset GITLAB_TOKEN AZURE_DEVOPS_TOKEN BITBUCKET_TOKEN

# compare CONFIG REPOSITORY CLONE_URL [BEFORE]: BEFORE is an earlier commit to read first, so that
# the read after it takes what did not change from memory.
compare() {
  local clone=$work/${2##*/}
  git clone -q "$3" "$clone"
  local before=${4:+,\"before\":\"$4\"}
  CODE_HOST="{\"config\":$1,\"repo\":\"$2\",\"clone\":\"$clone\"$before}" \
    cargo test --locked -q -p seikika-connector-git-files a_public_repository_equals_its_clone \
    -- --ignored --nocapture
}

compare '{"host":"gitlab","org":"gitlab-org/ci-cd/runner-tools"}' \
  pod-identity https://gitlab.com/gitlab-org/ci-cd/runner-tools/pod-identity.git HEAD~1
compare '{"host":"bitbucket-cloud","org":"atlassian","repos":["bash-maven-plugin"]}' \
  bash-maven-plugin https://bitbucket.org/atlassian/bash-maven-plugin.git HEAD~1
compare '{"host":"azure-devops","org":"dnceng-public","projects":["public"]}' \
  public/dnceng-public https://dev.azure.com/dnceng-public/public/_git/dnceng-public HEAD~1
echo PASS
