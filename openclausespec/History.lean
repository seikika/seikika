import Std

namespace History

-- One submitted attempt in the payments fixture. A fresh preview starts a
-- new trace. An unrelated actor (including the requester) cannot grant.
inductive Actor where
  | bob | carol | other
  deriving DecidableEq
open Actor

structure Grants where
  first : Bool
  second : Bool
  deriving DecidableEq

def grant (g : Grants) : Actor → Grants
  | bob => {g with first := true}
  | carol => {g with second := true}
  | other => g

def ready (actors : List Actor) :=
  let g := actors.foldr (fun a g => grant g a) ⟨false,false⟩
  g.first && g.second

theorem duplicate (g : Grants) (a : Actor) : grant (grant g a) a = grant g a := by
  cases a <;> rfl

theorem approval (actors : List Actor) :
    ready actors ↔ bob ∈ actors ∧ carol ∈ actors := by
  have both : actors.foldr (fun a g => grant g a) ⟨false,false⟩ =
      ⟨decide (bob ∈ actors), decide (carol ∈ actors)⟩ := by
    induction actors with
    | nil => rfl
    | cons a as ih =>
      simp only [List.foldr_cons, ih]
      cases a <;> simp [grant]
  simp [ready,both]

-- Acknowledgments are durable. Only the final grant can dispatch. The
-- selected value here is the one checked at dispatch, not a later edit.
inductive Phase where
  | pending | stale | running | verifying | unknown | unverified | succeeded
  deriving DecidableEq
open Phase

abbrev Facts := String × String

def finish (target : String) (prior current : Facts) : Phase :=
  if current = (target,target) then
    if prior = (target,target) then unverified else succeeded
  else verifying

theorem verified (t : String) (p c : Facts) :
    finish t p c = succeeded ↔ c = (t,t) ∧ p ≠ (t,t) := by
  unfold finish
  split <;> simp_all

-- A run is saved when its command returns, so a restart continues the check.
def recover : Phase → Phase
  | running => unknown
  | phase => phase

theorem recovery (p : Phase) : recover (recover p) = recover p ∧
    (recover p = succeeded ↔ p = succeeded) := by cases p <;> decide

inductive Run (target : String) (prior : Facts) : Phase → List Actor → String → Prop
  | start : Run target prior pending [] target
  | edit {xs old} (s : String) : Run target prior pending xs old → Run target prior pending xs s
  | vote {xs s} (a : Actor) : Run target prior pending xs s →
      Run target prior (if ready (a::xs) then if s = target then running else stale
                        else pending) (a::xs) s
  | observe {state xs s} (facts : Facts) : Run target prior state xs s →
      state = running ∨ state = verifying → Run target prior (finish target prior facts) xs s
  | crash {state xs s} : Run target prior state xs s →
      state = running ∨ state = verifying → Run target prior (recover state) xs s
  | retry {state xs s} : Run target prior state xs s → Run target prior state xs s

def dispatched (p : Phase) := p ≠ pending ∧ p ≠ stale

theorem authorized {t p state xs s} (r : Run t p state xs s) (sent : dispatched state) :
    bob ∈ xs ∧ carol ∈ xs ∧ s = t := by
  induction r with
  | start | edit => simp [dispatched] at sent
  | vote a _ _ =>
    split at sent
    · rename_i ok
      split at sent
      · rename_i same
        exact ⟨((approval _).mp ok).1, ((approval _).mp ok).2, same⟩
      · simp [dispatched] at sent
    · simp [dispatched] at sent
  | observe _ _ live ih | crash _ live ih =>
    apply ih
    rcases live with h | h <;> simp [h,dispatched]
  | retry _ ih => exact ih sent

theorem success_changed {t p state xs s} (r : Run t p state xs s)
    (ok : state = succeeded) : p ≠ (t,t) := by
  induction r with
  | start | edit => contradiction
  | vote =>
    split at ok
    · split at ok <;> contradiction
    · contradiction
  | observe facts _ _ _ => exact ((verified _ _ facts).mp ok).2
  | crash _ live _ =>
    rcases live with h | h <;> simp [h,recover] at ok
  | retry _ ih => exact ih ok

-- Exhibit a real path through the rules so the safety implications cannot
-- hold simply because no attempt is ever authorized.
example : Run "v41" ("v42","v42") succeeded [carol,bob] "v41" := by
  have sent : Run "v41" ("v42","v42") running [carol,bob] "v41" :=
    .vote carol (.vote bob .start)
  exact Run.observe ("v41","v41") sent (.inl rfl)

-- A peer retains the high-water mark even after dropping a remote member.
structure Member where
  heartbeat : Nat
  visible : Bool
  deriving DecidableEq

def receive (m : Member) (n : Nat) : Member :=
  if n > m.heartbeat then ⟨n,true⟩ else m

theorem newer (m : Member) (n : Nat) :
    (receive m n).heartbeat = max m.heartbeat n := by
  unfold receive
  split
  · change n = max m.heartbeat n
    omega
  · omega

theorem tombstone (h : Nat) (ns : List Nat) (old : ∀ n ∈ ns, n ≤ h) :
    ns.foldl receive ⟨h,false⟩ = ⟨h,false⟩ := by
  induction ns with
  | nil => rfl
  | cons a as ih =>
    have bound := old a (by simp)
    simp only [List.foldl_cons, receive, if_neg (Nat.not_lt.mpr bound)]
    exact ih (fun n hn => old n (by simp [hn]))

-- Reachability in a single reader's current roster of visible members.
inductive Path (link : String → String → Prop) : String → String → Prop
  | here (a) : Path link a a
  | step {a b c} : Path link a b → link b c → link c b → Path link a c

theorem compose {l a b c} (p : Path l a b) (q : Path l b c) : Path l a c := by
  induction q with
  | here => exact p
  | step _ f g ih => exact .step ih f g

theorem reversePath {l a b} (p : Path l a b) : Path l b a := by
  induction p with
  | here => exact .here _
  | step _ f g ih => exact compose (.step (.here _) g f) ih

theorem isolated {l a b} (p : Path l a b) (h : ∀ x, ¬ l x b) : a = b := by
  cases p with
  | here => rfl
  | step _ f _ => exact False.elim (h _ f)

end History
