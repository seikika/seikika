import Intervals
import Decisions
import Oracle
import Rollup
import Ratchet
import Policy
import History

-- Consumer obligations. Change these only after reviewing the policy change.
-- Each proof must inhabit its independently stated proposition.

namespace Clause

def reviewed_disjoint : Prop :=
  ∀ (a b : Interval),
    (a.boolean ≠ b.boolean ∨ a.hi < b.lo ∨ b.hi < a.lo) ↔
    ¬ ∃ t x, accepts a t x ∧ accepts b t x

def reviewed_containment : Prop :=
  ∀ (a b : Interval),
    (∀ t x, accepts a t x → accepts b t x) ↔
    a.boolean = b.boolean ∧ b.lo ≤ a.lo ∧ a.hi ≤ b.hi

def reviewed_collective : Prop :=
  ∀ (lower upper target : Interval)
    (_tag : lower.boolean = target.boolean)
    (_lo : target.lo ≤ lower.lo) (_hi : upper.hi ≤ target.hi)
    {t : Bool} {x : Nat} (_l : accepts lower t x) (_u : accepts upper t x),
    accepts target t x

end Clause

namespace Decisions
open Verdict

def reviewed_precedence : Prop :=
  ∀ (a b : Verdict),
    (join a b = fail ↔ a = fail ∨ b = fail) ∧
    (join a b = pass ↔ a = pass ∧ b = pass)

def reviewed_associative : Prop :=
  ∀ (a b c : Verdict),
    join (join a b) c = join a (join b c)

def reviewed_representative : Prop :=
  ∀ (a b c d n : Nat),
    ∃ k ∈ [0,a,b+1,c,d+1], k ≤ n ∧
      (a ≤ k ∧ k ≤ b ↔ a ≤ n ∧ n ≤ b) ∧ (c ≤ k ∧ k ≤ d ↔ c ≤ n ∧ n ≤ d)

def reviewed_retained : Prop :=
  ∀ (xs : List Path) (x : Path),
    x ∈ prune xs ↔ x ∈ xs ∧ ∀ y ∈ xs, y.result = x.result → x.size ≤ y.size

def reviewed_cheapest : Prop :=
  ∀ (xs : List Path) (x : Path) (_hx : x ∈ xs),
    ∃ p ∈ prune xs, dominates p x

def reviewed_sound : Prop :=
  ∀ (ls : Layers) (x : Path) (_hx : x ∈ paths prune ls),
    x ∈ paths id ls

def reviewed_complete : Prop :=
  ∀ (ls : Layers) (x : Path) (_hx : x ∈ paths id ls),
    ∃ y ∈ paths prune ls, dominates y x

def reviewed_minimal : Prop :=
  ∀ (ls : Layers) (x y : Path) (_hx : x ∈ paths prune ls)
    (_hy : y ∈ paths id ls) (_same : y.result = x.result),
    x.size ≤ y.size

end Decisions

namespace Rollup
open Decisions Verdict

def reviewed_exemption_bound : Prop :=
  ∀ (a b : String),
    exempt a b = none ↔ a = b

def reviewed_stale : Prop :=
  ∀ (a b : String) (_h : a ≠ b),
    exempt a b = some unknown

def reviewed_assoc : Prop :=
  ∀ (a b c : Summary),
    combine (combine a b) c = combine a (combine b c)

def reviewed_comm : Prop :=
  ∀ (a b : Summary),
    combine a b = combine b a

def reviewed_append : Prop :=
  ∀ (xs ys : List Summary),
    summarize (xs ++ ys) = combine (summarize xs) (summarize ys)

def reviewed_order : Prop :=
  ∀ {xs ys : List Summary} (_h : xs.Perm ys),
    summarize xs = summarize ys

def reviewed_fails : Prop :=
  ∀ (xs : List Summary),
    finish (summarize xs) = fail ↔ some fail ∈ xs

def reviewed_passes : Prop :=
  ∀ (xs : List Summary),
    finish (summarize xs) = pass ↔
      some pass ∈ xs ∧ some fail ∉ xs ∧ some unknown ∉ xs

def reviewed_allExempt : Prop :=
  ∀ (n : Nat),
    finish (summarize (List.replicate n none)) = unknown

end Rollup

namespace Ratchet
open Sample

def reviewed_detected : Prop :=
  ∀ (a b : Sample),
    worse a b ↔ ∃ m n, a = known m ∧ b = known n ∧ m < n

def reviewed_chain : Prop :=
  ∀ (a b c : Nat) (_h : !worse (known a) (known b))
    (_k : !worse (known b) (known c)),
    c ≤ a

def reviewed_floor_exact : Prop :=
  ∀ (s : Sample),
    floor s = false ↔ s = known 0 ∨ s = skipped

def reviewed_no_replacement : Prop :=
  ∀ (a b : List String),
    introduced a b = false ↔ ∀ k ∈ b, k ∈ a

def reviewed_retained : Prop :=
  ∀ (a b c : List String) (_h : introduced a b = false)
    (_k : introduced b c = false),
    introduced a c = false

end Ratchet

namespace Policy
open Clause

def reviewed_applicable : Prop :=
  ∀ (e : Binding) (r : Receipt) (f : Bool × Nat),
    disclose e r = some f ↔
      r.trusted ∧ r.valid ∧ r.observed = e ∧ r.facts = f

def reviewed_rejected : Prop :=
  ∀ (e : Binding) (r : Receipt)
    (_h : ¬ (r.trusted ∧ r.valid ∧ r.observed = e)),
    disclose e r = none

def reviewed_cannot_rebind : Prop :=
  ∀ (a b : Binding) (r : Receipt) (f : Bool × Nat)
    (_prior : disclose a r = some f) (_changed : a ≠ b),
    disclose b r = none

def reviewed_reusable : Prop :=
  ∀ (e : Binding) (old next : Interval),
    (∀ r, passes e old r → passes e next r) ↔
    old.boolean = next.boolean ∧ next.lo ≤ old.lo ∧ old.hi ≤ next.hi

end Policy

namespace History
open Actor Phase

def reviewed_duplicate : Prop :=
  ∀ (g : Grants) (a : Actor),
    grant (grant g a) a = grant g a

def reviewed_approval : Prop :=
  ∀ (actors : List Actor),
    ready actors ↔ bob ∈ actors ∧ carol ∈ actors

def reviewed_verified : Prop :=
  ∀ (t : String) (p c : Facts),
    finish t p c = succeeded ↔ c = (t,t) ∧ p ≠ (t,t)

def reviewed_recovery : Prop :=
  ∀ (p : Phase),
    recover (recover p) = recover p ∧
    (recover p = succeeded ↔ p = succeeded)

def reviewed_authorized : Prop :=
  ∀ {t p state xs s} (_r : Run t p state xs s) (_sent : dispatched state),
    bob ∈ xs ∧ carol ∈ xs ∧ s = t

def reviewed_success_changed : Prop :=
  ∀ {t p state xs s} (_r : Run t p state xs s)
    (_ok : state = succeeded),
    p ≠ (t,t)

def reviewed_newer : Prop :=
  ∀ (m : Member) (n : Nat),
    (receive m n).heartbeat = max m.heartbeat n

def reviewed_tombstone : Prop :=
  ∀ (h : Nat) (ns : List Nat) (_old : ∀ n ∈ ns, n ≤ h),
    ns.foldl receive ⟨h,false⟩ = ⟨h,false⟩

def reviewed_compose : Prop :=
  ∀ {l a b c} (_p : Path l a b) (_q : Path l b c),
    Path l a c

def reviewed_reversePath : Prop :=
  ∀ {l a b} (_p : Path l a b),
    Path l b a

def reviewed_isolated : Prop :=
  ∀ {l a b} (_p : Path l a b) (_h : ∀ x, ¬ l x b),
    a = b

end History

namespace Oracle
open Decisions Verdict

def reviewed_coverage : Prop :=
  ∀ (key : Key) (m : Pair × Bool),
    m ∈ choices key ↔ ∃ v, valid v ∧ move key v = m

def reviewed_correspondence : Prop :=
  ∀ (keys : List Key) (x : Path),
    x ∈ run keys ↔ x ∈ paths prune (keys.map choices)

def reviewed_exactChanges : Prop :=
  ∀ (keys : List Key) (x : Path),
    x ∈ changes keys ↔ x.result.1 ≠ x.result.2 ∧
      x ∈ paths id (keys.map choices) ∧
      ∀ y ∈ paths id (keys.map choices), y.result = x.result → x.size ≤ y.size

def reviewed_direction : Prop :=
  ∀ (keys : List Key) (old : Bool),
    ((changes keys).any (separates old) = true) ↔
      ∃ p ∈ paths id (keys.map choices), separates old p = true

def reviewed_incompatible : Prop :=
  ∀ (key : Key),
    conflict key = true ↔ ¬ ∃ v, valid v ∧ (move key v).1 = (pass,pass)

end Oracle
