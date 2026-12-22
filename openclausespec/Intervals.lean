import Std

/- One present fact. Boolean singletons use their own tag and values 0 or 1.
   The integer results hold for all natural endpoints, including UInt64 bounds. -/
namespace Clause

structure Interval where
  boolean : Bool
  lo : Nat
  hi : Nat
  valid : lo ≤ hi

def accepts (r : Interval) (tag : Bool) (x : Nat) : Prop :=
  tag = r.boolean ∧ r.lo ≤ x ∧ x ≤ r.hi

theorem disjoint (a b : Interval) :
    (a.boolean ≠ b.boolean ∨ a.hi < b.lo ∨ b.hi < a.lo) ↔
    ¬ ∃ t x, accepts a t x ∧ accepts b t x := by
  constructor
  · rintro h ⟨_, _, ⟨ta, al, ah⟩, ⟨tb, bl, bh⟩⟩
    rcases h with h | h | h
    · exact h (ta.symm.trans tb)
    · omega
    · omega
  · intro empty
    by_cases tag : a.boolean = b.boolean
    · by_cases h : a.hi < b.lo ∨ b.hi < a.lo
      · exact Or.inr h
      · have := a.valid
        have := b.valid
        exact False.elim (empty ⟨a.boolean, max a.lo b.lo,
          ⟨rfl, by omega, by omega⟩, ⟨tag, by omega, by omega⟩⟩)
    · exact Or.inl tag

theorem containment (a b : Interval) :
    (∀ t x, accepts a t x → accepts b t x) ↔
    a.boolean = b.boolean ∧ b.lo ≤ a.lo ∧ a.hi ≤ b.hi := by
  constructor
  · intro h
    have low := h _ _ ⟨rfl, Nat.le_refl _, a.valid⟩
    have high := h _ _ ⟨rfl, a.valid, Nat.le_refl _⟩
    exact ⟨low.1, low.2.1, high.2.2⟩
  · rintro ⟨tag, lo, hi⟩ _ _ ⟨t, l, u⟩
    exact ⟨t.trans tag, Nat.le_trans lo l, Nat.le_trans u hi⟩

-- Different sources can supply the two required bounds.
theorem collective (lower upper target : Interval)
    (tag : lower.boolean = target.boolean)
    (lo : target.lo ≤ lower.lo) (hi : upper.hi ≤ target.hi)
    {t : Bool} {x : Nat} (l : accepts lower t x) (u : accepts upper t x) :
    accepts target t x :=
  ⟨l.1.trans tag, Nat.le_trans lo l.2.1, Nat.le_trans u.2.2 hi⟩

end Clause
