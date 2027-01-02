# Group only exact evidence matches reached by following the native cause tree.
# Preserve all intermediate effects and details. Never use grouping for gate logic.
def annotation: "\(.scorecard) · \(.entity): \(.message)";
def lines: annotation, ((.detail // [])[] | "  " + .);
def leaves($effects):
  if (.causes // [] | length) == 0 then {cause: ., effects: $effects}
  else ($effects + [[lines] | join("\n")]) as $path | .causes[] | leaves($path)
  end;
def escape: gsub("%"; "%25") | gsub("\r"; "%0D") | gsub("\n"; "%0A");
[.regressions[] | leaves([])]
| group_by(.cause)[]
| (.[0].cause) as $cause
| ([.[] | .effects[]] | unique) as $effects
| "::error title=Ratchet: " + ($cause.scorecard | escape | gsub(":"; "%3A") | gsub(","; "%2C"))
  + "::" + ([$cause | lines] + [$effects[] | "Affects " + .] | join("\n") | escape)
