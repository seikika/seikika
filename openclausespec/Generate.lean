import Lean
import Decisions

open Decisions Verdict Lean

-- The generated clause asks for x = true and y ≥ 2. Omission and the
-- wrong type both contribute unknown. The verdict fold is the proved join.
inductive Input where
  | absent
  | flag (b : Bool)
  | count (n : Nat)
  deriving Repr

def xTest : Input → Verdict
  | .flag true => pass
  | .flag false => fail
  | _ => unknown

def yTest : Input → Verdict
  | .count n => if n ≥ 2 then pass else fail
  | _ => unknown

def field (key : String) : Input → List (String × Json)
  | .absent => []
  | .flag b => [(key,toJson b)]
  | .count n => [(key,toJson n)]

def label : Verdict → String
  | pass => "pass"
  | fail => "fail"
  | unknown => "unknown"

def inputs : List Input := [.absent, .flag false, .flag true, .count 0, .count 1,
  .count 2, .count 3, .count 18446744073709551615]

def main : IO Unit := do
  for x in inputs do
    for y in inputs do
      let facts := Json.mkObj (field "x" x ++ field "y" y)
      IO.println (Json.arr #[facts,toJson (label (join (xTest x) (yTest y)))]).compress
