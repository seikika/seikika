#!/bin/sh
# A connector for the live-read tests. Its full read reports one workload. It answers `read` with
# the command it was sent, so a test sees what the portal asks for, unless the pod's name asks for
# another ending. Written for sh, sed and nothing else: a connector inherits only process basics.
kind=kubernetes-workload
say() { printf '%s\n' "$1"; }
say '{"type":"register","connector":"kubernetes","version":"1","instance":"i","capabilities":{"resync":["'$kind'"],"reads":{"'$kind'":["activity","logs"]}}}'
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"command_id":"\([^"]*\)".*/\1/p')
  end() { say '{"type":"complete","command_id":"'"$id"'","status":'"$1"'}'; }
  case $line in
    *'"command":"resync"'*)
      say '{"type":"record","kind":"'$kind'","externalId":"kubernetes:prod/shop/deployment/quiet-otter","command_id":"'"$id"'","data":{"cluster":"prod","namespace":"shop","kind":"Deployment","name":"quiet-otter","status":"healthy","labels":{"team":"a"}}}'
      say '{"type":"snapshot_complete","kind":"'$kind'","command_id":"'"$id"'"}'
      end '"succeeded"'
      ;;
    *'"pod":"gone"'*)
      say '{"type":"not_found","kind":"'$kind'","externalId":"x:y","command_id":"'"$id"'"}'
      end '"succeeded"'
      ;;
    *'"pod":"refused"'*) end '"failed","errors":[{"code":"source","message":"the token may not"}]' ;;
    *'"pod":"broken"'*) say '{"type":"canary-of-a-log"}' ;;
    *'"pod":"exits"'*) exit 1 ;;
    *'"command":"read"'*) end '"succeeded","outputs":{"asked":'"$line"'}' ;;
  esac
done
