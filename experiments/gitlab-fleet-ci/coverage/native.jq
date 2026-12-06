# jq -s -f native.jq --slurpfile roster roster.json --arg today YYYY-MM-DD
# and --argjson skipped false, on the GitLab project's NDJSON observations.
def iso_date:
  . as $value
  | type == "string" and test("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
    and ((strptime("%Y-%m-%d") | mktime | strftime("%Y-%m-%d")) == $value);
def commit: type == "string" and test("^[a-f0-9]{40}$");

$roster[0] as $policy
| if ($roster | length) != 1 or ($policy.portal | type != "string" or length == 0)
     or ($policy.projects | type != "object" or length == 0)
     or any($policy.projects | to_entries[]; (.key | test("^project:[1-9][0-9]*$") | not)
            or (.value != null and (.value | commit | not)))
  then error("invalid fleet roster") else . end
| if any(($policy.allowInvalidUntil // {}) | to_entries[];
         .key as $pid | .value as $e | ($e.revision | commit | not)
         or $policy.projects[$pid] != $e.revision or ($e.until | iso_date | not)
         or ($e.decision | type != "string" or (test("\\S") | not)))
  then error("invalid scoped exception") else . end
| map({key: ("project:" + (.data.id | tostring)), value: .data.ciLint}) as $records
| if ($records|map(.key)|unique|length) != ($records|length) then error("duplicate project") else . end
| ($records | from_entries) as $lint
| [($policy.projects + $lint | keys[]) as $id
   | $policy.projects[$id] as $ref
   | $lint[$id] as $seen
   | $policy.allowInvalidUntil[$id] as $exception
   | {key: $id, value: (
       if ($policy.projects | has($id) | not) then "unexpected"
       elif $skipped then "skipped"
       elif ($lint | has($id) | not) then "missing"
       elif $seen.valid == null then "unknown"
       elif $ref == null then "unpinned"
       elif $seen.revision != $ref then "stale"
       elif $seen.valid == true then "pass"
       elif $seen.valid == false and $exception.revision == $ref and $today <= $exception.until then "excepted"
       elif $seen.valid == false then "fail"
       else error("invalid CI Lint verdict") end)}]
| from_entries
