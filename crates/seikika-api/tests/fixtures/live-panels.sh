#!/bin/sh
# A connector for the panel tests. It answers the read `items` with one record that holds the key
# it was asked about and how often it was asked. Written for sh, sed and nothing else: a connector
# inherits only process basics.
kind=tool-build
asked=0
say() { printf '%s\n' "$1"; }
say '{"type":"register","connector":"tool","version":"1","instance":"i","capabilities":{"resync":[],"reads":{"'$kind'":["items"]}}}'
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"command_id":"\([^"]*\)".*/\1/p')
  key=$(printf '%s' "$line" | sed -n 's/.*"key:\([^"]*\)".*/\1/p')
  end() { say '{"type":"complete","command_id":"'"$id"'","status":'"$1"'}'; }
  case $line in *'"command":"read"'*) asked=$((asked + 1)) ;; esac
  case $line in
    *'"key:gone"'*)
      say '{"type":"not_found","kind":"'$kind'","externalId":"key:gone","command_id":"'"$id"'"}'
      end '"succeeded"'
      ;;
    *'"key:refused"'*) end '"failed","errors":[{"code":"source","message":"the tool may not"}]' ;;
    *'"command":"read"'*) end '"succeeded","outputs":{"items":[{"key":"'"$key"'","asked":'"$asked"'}]}' ;;
  esac
done
