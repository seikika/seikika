import Lean
import Rollup
import History

open Lean Decisions Verdict

private def sequences {α : Type} (values : List α) : Nat → List (List α)
  | 0 => [[]]
  | n + 1 => (sequences values n).flatMap fun xs => values.map (xs ++ [·])

private def verdict : Verdict → String
  | .pass => "pass"
  | .fail => "fail"
  | .unknown => "unknown"

private def rosters : List Json :=
  let states : List Rollup.Summary := [none, some pass, some unknown, some fail]
  (List.range 4).flatMap fun n =>
    (sequences states n).map fun xs =>
      toJson (xs.map (fun x => states.idxOf x), verdict (Rollup.finish (Rollup.summarize xs)))

open History Actor Phase

-- A reader dropped a heartbeat of 2. Replay each remote publication in order.
private def peers : List Json :=
  (sequences [1, 2, 3] 2).map fun ns =>
    let m := ns.foldl receive ⟨2, false⟩
    toJson (ns, m.heartbeat, m.visible)

-- All directed graphs on three visible peers, without self links.
private abbrev Links := List (String × String)
private def nodes := ["a", "b", "c"]
private def graphs : List Links :=
  let edges := nodes.flatMap fun x => (nodes.erase x).map fun y => (x, y)
  edges.foldr (fun edge rest => rest ++ rest.map (edge :: ·)) [[]]

private def linked (es : Links) (x y : String) :=
  es.contains (x,y) && es.contains (y,x)

private def reached (es : Links) (x : String) :=
  x == "a" || linked es "a" x || nodes.any (fun y => linked es "a" y && linked es y x)

-- Two hops suffice if the result is closed under every mutual step.
private def closed (es : Links) :=
  es.all fun (x,y) => !(reached es x && es.contains (y,x)) || reached es y

private theorem graphsClosed : graphs.all closed = true := by decide

private theorem federation (es : Links) (included : es ∈ graphs) (x : String) :
    reached es x ↔ History.Path (fun a b => (a,b) ∈ es) "a" x := by
  constructor
  · simp only [reached, linked, Bool.or_eq_true, Bool.and_eq_true, beq_iff_eq,
      List.contains_iff_mem, List.any_eq_true]
    rintro ((rfl | ⟨f,g⟩) | ⟨y,_,⟨f,g⟩,⟨u,v⟩⟩)
    · exact .here _
    · exact .step (.here _) f g
    · exact .step (.step (.here _) f g) u v
  · intro path
    induction path with
    | here => simp [reached]
    | step _ f g ih =>
      have step := List.all_eq_true.mp (List.all_eq_true.mp graphsClosed es included) _ f
      simpa [ih, g] using step

private def federationCases : List Json :=
  graphs.map fun es => toJson (es, nodes.filter (reached es))

private def vote : Actor → String
  | bob => "approve"
  | carol => "carol"
  | other => "self"

private def label : Phase → String
  | .pending => "pending"
  | .stale => "stale"
  | .running => "running"
  | .verifying => "verifying"
  | .unknown => "unknown"
  | .unverified => "unverified"
  | .succeeded => "succeeded"

private def rollback : List Json :=
  let start := ["preview","submit"]
  let sent := start ++ ["approve","carol"]
  let approvals := (sequences [bob, carol, other] 2).map fun xs =>
    toJson (start ++ xs.map vote, label (if ready xs then running else pending))
  let observations := [false, true].flatMap fun deployed =>
    [false, true].map fun healthy =>
      let current := (if deployed then "v41" else "v42", if healthy then "v41" else "v42")
      let changes := (if deployed then ["first"] else []) ++ (if healthy then ["second"] else [])
      toJson (sent ++ ["finish"] ++ changes ++ ["refresh"],
        label (finish "v41" ("v42","v42") current))
  let target := ("v41","v41")
  approvals ++ observations ++ [
    toJson (["first","second"] ++ sent ++ ["finish"], label (finish "v41" target target)),
    toJson (sent ++ ["crash"], label (recover running)),
    toJson (sent ++ ["finish","crash"], label (recover verifying))]

def main : IO Unit :=
  IO.println (Json.mkObj [("rollup", toJson rosters), ("peers", toJson peers),
    ("federation", toJson federationCases), ("rollback", toJson rollback)]).compress
