import Intervals

namespace Policy
open Clause

-- Expected context after schema validation. Equality includes absent annotations.
structure Binding where
  subject : String
  digest : String
  scope : Option String
  profile : Option String
  challenge : Option String
  contract : String
  deriving DecidableEq

structure Receipt where
  trusted : Bool
  valid : Bool
  observed : Binding
  facts : Bool × Nat

def disclose (expected : Binding) (r : Receipt) :=
  if r.trusted && r.valid && decide (r.observed = expected) then some r.facts else none

theorem applicable (e : Binding) (r : Receipt) (f : Bool × Nat) :
    disclose e r = some f ↔
      r.trusted ∧ r.valid ∧ r.observed = e ∧ r.facts = f := by
  simp [disclose, and_assoc]

theorem rejected (e : Binding) (r : Receipt)
    (h : ¬ (r.trusted ∧ r.valid ∧ r.observed = e)) : disclose e r = none := by
  simp [disclose, and_assoc, h]

theorem cannot_rebind (a b : Binding) (r : Receipt) (f : Bool × Nat)
    (prior : disclose a r = some f) (changed : a ≠ b) : disclose b r = none := by
  apply rejected
  exact fun h => changed (((applicable a r f).mp prior).2.2.1.symm.trans h.2.2)

def passes (e : Binding) (rule : Interval) (r : Receipt) :=
  ∃ f, disclose e r = some f ∧ accepts rule f.1 f.2

-- Every typed natural is possible in this abstract producer. Real producers
-- may expose only a subset. This concerns pass sets for one present fact.
theorem reusable (e : Binding) (old next : Interval) :
    (∀ r, passes e old r → passes e next r) ↔
    old.boolean = next.boolean ∧ next.lo ≤ old.lo ∧ old.hi ≤ next.hi := by
  rw [← containment]
  constructor
  · intro carry t n sat
    let r : Receipt := ⟨true, true, e, (t,n)⟩
    have ok : disclose e r = some (t,n) := by simp [disclose,r]
    obtain ⟨f, obs, holds⟩ := carry r ⟨(t,n),ok,sat⟩
    have eq := Option.some.inj (obs.symm.trans ok)
    subst f
    exact holds
  · rintro incl r ⟨f,obs,sat⟩
    exact ⟨f,obs,incl _ _ sat⟩

end Policy
