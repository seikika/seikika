import Decisions

namespace Rollup
open Decisions Verdict

-- None means there has been no in-scope observation yet.
abbrev Summary := Option Verdict
def combine : Summary → Summary → Summary
  | none, s | s, none => s
  | some a, some b => some (join a b)

def summarize (xs : List Summary) := xs.foldr combine none
def finish (s : Summary) := s.getD unknown
def exempt (reviewed current : String) : Summary :=
  if reviewed = current then none else some unknown

theorem exemption_bound (a b : String) : exempt a b = none ↔ a = b := by
  simp [exempt]

theorem stale (a b : String) (h : a ≠ b) : exempt a b = some unknown := by
  simp [exempt,h]

theorem assoc (a b c : Summary) :
    combine (combine a b) c = combine a (combine b c) := by
  cases a <;> cases b <;> cases c <;> simp [combine, associative]

theorem comm (a b : Summary) : combine a b = combine b a := by
  cases a with
  | none => cases b <;> rfl
  | some x =>
    cases b with
    | none => rfl
    | some y => cases x <;> cases y <;> rfl

theorem append (xs ys : List Summary) :
    summarize (xs ++ ys) = combine (summarize xs) (summarize ys) := by
  induction xs with
  | nil => simp [summarize, combine]
  | cons a xs ih => exact (congrArg (combine a) ih).trans (assoc _ _ _).symm

theorem order {xs ys : List Summary} (h : xs.Perm ys) :
    summarize xs = summarize ys := by
  induction h with
  | nil => rfl
  | cons a _ ih => exact congrArg (combine a) ih
  | swap a b xs =>
    change combine b (combine a _) = combine a (combine b _)
    rw [← assoc, comm b a, assoc]
  | trans _ _ ih jh => exact ih.trans jh

theorem fails (xs : List Summary) :
    finish (summarize xs) = fail ↔ some fail ∈ xs := by
  induction xs with
  | nil => decide
  | cons a xs ih =>
    rw [List.mem_cons, ← ih]
    change finish (combine a (summarize xs)) = fail ↔ _
    generalize summarize xs = s
    cases a <;> cases s <;> simp [combine,finish,precedence] <;> simp [eq_comm]

theorem passes (xs : List Summary) :
    finish (summarize xs) = pass ↔
      some pass ∈ xs ∧ some fail ∉ xs ∧ some unknown ∉ xs := by
  have summary : ∀ ys : List Summary,
      (summarize ys = none ↔ some pass ∉ ys ∧ some fail ∉ ys ∧ some unknown ∉ ys) ∧
      (summarize ys = some pass ↔ some pass ∈ ys ∧ some fail ∉ ys ∧ some unknown ∉ ys) := by
    intro ys
    induction ys with
    | nil => simp [summarize]
    | cons a ys ih =>
      have step : summarize (a :: ys) = combine a (summarize ys) := rfl
      rw [step]
      cases a with
      | none => simpa [combine] using ih
      | some v =>
        have ok : combine (some v) (summarize ys) = some pass ↔
            v = pass ∧ (summarize ys = none ∨ summarize ys = some pass) := by
          cases summarize ys <;> simp [combine,precedence]
        have present : combine (some v) (summarize ys) ≠ none := by
          cases summarize ys <;> simp [combine]
        rw [ok, ih.1, ih.2]
        cases v <;> by_cases h : some pass ∈ ys <;> simp [present,h]
  rw [← (summary xs).2]
  cases summarize xs <;> simp [finish]

theorem allExempt (n : Nat) : finish (summarize (List.replicate n none)) = unknown := by
  induction n with
  | zero => rfl
  | succ n ih => simpa [List.replicate_succ, summarize, combine] using ih

-- Finalize once, after combining the raw summaries.
example : finish (combine none (some pass)) ≠
    finish (combine (some (finish none)) (some pass)) := by decide

end Rollup
