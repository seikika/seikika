import Lean
import Oracle

/- JSON lines from the trusted, validated clause reader. No YAML or receipt
   processing here. Compare transition costs so tied witnesses may differ. -/
open Lean Oracle Decisions Verdict

def uint (j : Json) : Except String Nat := do
  let n ← j.getNat?
  if n > top then throw "outside uint64"
  return n

def test : Json → Except String Test
  | .bool b => return .flag b
  | .obj kvs => do
    match kvs.fold (fun xs k v => (k,v)::xs) [] with
    | [("min", v)] => return .range (← uint v) top
    | [("max", v)] => return .range 0 (← uint v)
    | _ => throw "expected one bound"
  | j => do
    let n ← uint j
    return .range n n

def label : Verdict → String
  | pass => "pass"
  | fail => "fail"
  | unknown => "unknown"

def row (p : Decisions.Path) := Json.mkObj [
  ("previous", toJson (label p.result.1)), ("proposed", toJson (label p.result.2)),
  ("size", toJson p.size)]

def comparePair (j : Json) : Except String Json := do
  let old ← j.getObjVal? "previous"
  let new ← j.getObjVal? "proposed"
  if (← (← old.getObjVal? "evidence").getStr?) != (← (← new.getObjVal? "evidence").getStr?) then
    return Json.mkObj [("relation", .str "different_contract"), ("recollect", .bool true)]
  let a ← (← old.getObjVal? "require").getObj?
  let b ← (← new.getObjVal? "require").getObj?
  let names := b.fold (fun xs k _ => if (a.find compare k).isSome then xs else k::xs)
    (a.fold (fun xs k _ => k::xs) [])
  let keys ← names.mapM fun k => do
    return (← (a.find compare k).mapM test, ← (b.find compare k).mapM test)
  let xs := changes keys
  let relation := match xs.any (separates true), xs.any (separates false) with
    | true, true => "incomparable"
    | true, false => "stronger"
    | false, true => "weaker"
    | false, false => "equivalent"
  let conflicts := (names.zip keys).filterMap fun (k,t) => if conflict t then some k else none
  return Json.mkObj [("relation", .str relation), ("conflicts", toJson conflicts.mergeSort),
                     ("counterexamples", toJson (xs.map row))]

def main : IO Unit := do
  let input ← IO.getStdin
  repeat
    let line ← input.getLine
    if line.isEmpty then break
    let result ← IO.ofExcept (Json.parse line >>= comparePair)
    IO.println result.compress
