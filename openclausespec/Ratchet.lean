import Lean

namespace Ratchet

-- A fixed rule on a continuing entity, without finding identities.
-- The counts are positive exact integers when failing, zero when clean.
inductive Sample where
  | known (count : Nat)
  | unknown
  | skipped
open Sample

def worse : Sample → Sample → Bool
  | known m, known n => decide (m < n)
  | _, _ => false

theorem detected (a b : Sample) :
    worse a b ↔ ∃ m n, a = known m ∧ b = known n ∧ m < n := by
  cases a <;> cases b <;> simp [worse]

-- A sequence of accepted known snapshots cannot end above its start.
-- This deliberately excludes gaps. A missing reading breaks that chain.
theorem chain (a b c : Nat) (h : !worse (known a) (known b))
    (k : !worse (known b) (known c)) : c ≤ a := by
  simp [worse] at h k
  exact Nat.le_trans k h

example : !worse (known 0) unknown ∧ !worse unknown (known 2) ∧
    worse (known 0) (known 2) := by decide

-- The compact floor also blocks missing coverage on a new or omitted entity.
def floor : Sample → Bool
  | unknown => true
  | s => worse (known 0) s

theorem floor_exact (s : Sample) : floor s = false ↔ s = known 0 ∨ s = skipped := by
  cases s <;> simp [floor, worse]

-- On the identity path, replacements count even when the total is unchanged.
def introduced (prior next : List String) := next.any (fun key => !(prior.contains key))

theorem no_replacement (a b : List String) :
    introduced a b = false ↔ ∀ k ∈ b, k ∈ a := by
  simp [introduced]

theorem retained (a b c : List String) (h : introduced a b = false)
    (k : introduced b c = false) : introduced a c = false := by
  rw [no_replacement] at *
  exact fun id hi => h id (k id hi)

def samples := [known 0, known 1, known 2, unknown, skipped]

end Ratchet

open Ratchet Lean

-- Each row gives the label, regressions against the five current states,
-- and the result against an absent compact baseline.
def main : IO Unit := do
  let names := ["clean", "one", "two", "unknown", "skipped"]
  IO.println (toJson ((names.zip samples).map fun (name, s) =>
    Json.arr #[toJson name, toJson (samples.map (worse s)), toJson (floor s)])).compress
