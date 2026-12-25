import Decisions

/- A key has at most one validated test in each edition. Only a present
   value costs a fact. One layer per distinct key makes the choices independent. -/
namespace Oracle
open Decisions Verdict

inductive Test where
  | flag (value : Bool)
  | range (lo hi : Nat)

abbrev Key := Option Test × Option Test
abbrev Value := Option (Bool ⊕ Nat)
def top := 18446744073709551615

def evaluate : Option Test → Value → Verdict
  | none, _ => pass
  | some (.flag b), some (.inl v) => if b = v then pass else fail
  | some (.range a b), some (.inr n) => if a ≤ n ∧ n ≤ b then pass else fail
  | _, _ => unknown

def bounds : Option Test → Nat × Nat
  | some (.range a b) => (a,b)
  | _ => (0,0)

def move (key : Key) (v : Value) : Pair × Bool :=
  ((evaluate key.1 v, evaluate key.2 v), v.isSome)

def cuts (key : Key) : List Nat :=
  let (a,b) := bounds key.1
  let (c,d) := bounds key.2
  [0,a,b+1,c,d+1].filter (· ≤ top)

def choices (key : Key) :=
  ([none, some (.inl false), some (.inl true)] ++
    (cuts key).map fun n => some (.inr n) : List Value).map (move key)

def valid : Value → Prop
  | some (.inr n) => n ≤ top
  | _ => True

private theorem same (t : Option Test) (k n : Nat)
    (h : ((bounds t).1 ≤ k ∧ k ≤ (bounds t).2) ↔
         ((bounds t).1 ≤ n ∧ n ≤ (bounds t).2)) :
    evaluate t (some (.inr k)) = evaluate t (some (.inr n)) := by
  cases t with
  | none => rfl
  | some t =>
    cases t with
    | flag => rfl
    | range => simp only [bounds] at h; simp only [evaluate, h]

theorem coverage (key : Key) (m : Pair × Bool) :
    m ∈ choices key ↔ ∃ v, valid v ∧ move key v = m := by
  simp only [choices, List.mem_map, List.mem_append, List.mem_cons, List.not_mem_nil, or_false]
  constructor
  · rintro ⟨v, hv, rfl⟩
    refine ⟨v, ?_, rfl⟩
    rcases hv with (rfl | rfl | rfl) | ⟨k,hk,rfl⟩
    · trivial
    · trivial
    · trivial
    · change k ≤ top
      exact of_decide_eq_true (List.mem_filter.mp hk).2
  · rintro ⟨_ | (b | n), h, rfl⟩
    · exact ⟨_, .inl (.inl rfl), rfl⟩
    · cases b
      · exact ⟨_, .inl (.inr (.inl rfl)), rfl⟩
      · exact ⟨_, .inl (.inr (.inr rfl)), rfl⟩
    · obtain ⟨k,hk,le,l,r⟩ := representative (bounds key.1).1 (bounds key.1).2
        (bounds key.2).1 (bounds key.2).2 n
      have mem : k ∈ cuts key :=
        List.mem_filter.mpr ⟨hk, decide_eq_true (Nat.le_trans le h)⟩
      refine ⟨_, .inr ⟨k, mem, rfl⟩, ?_⟩
      simp only [move, same _ _ _ l, same _ _ _ r, Option.isSome_some]

-- Equal-cost ties denote the same Path. Keep at most nine between layers.
def unique : List Path → List Path
  | [] => []
  | x :: xs =>
    let rest := unique xs
    if x ∈ rest then rest else x :: rest

private theorem member (xs : List Path) (x : Path) : x ∈ unique xs ↔ x ∈ xs := by
  induction xs with
  | nil => rfl
  | cons y ys ih =>
    rw [unique]
    split
    · rename_i h
      rw [List.mem_cons, ← ih]
      exact ⟨Or.inr, fun h' => h'.elim (fun e => e.symm ▸ h) id⟩
    · simp only [List.mem_cons, ih]

def run (keys : List Key) := paths (fun xs => unique (prune xs)) (keys.map choices)

theorem correspondence (keys : List Key) (x : Path) :
    x ∈ run keys ↔ x ∈ paths prune (keys.map choices) := by
  induction keys generalizing x with
  | nil => rfl
  | cons k ks ih =>
    have expansion (p : Path) :
        p ∈ expand (run ks) (choices k) ↔
        p ∈ expand (paths prune (ks.map choices)) (choices k) := by
      simp only [expand, List.mem_flatMap, ih]
    simp only [run, List.map_cons, paths, member, retained]
    unfold run at expansion
    simp only [expansion]

def changes (keys : List Key) := (run keys).filter fun x => x.result.1 != x.result.2

theorem exactChanges (keys : List Key) (x : Path) :
    x ∈ changes keys ↔ x.result.1 ≠ x.result.2 ∧
      x ∈ paths id (keys.map choices) ∧
      ∀ y ∈ paths id (keys.map choices), y.result = x.result → x.size ≤ y.size := by
  simp only [changes, List.mem_filter, correspondence, bne_iff_ne]
  constructor
  · exact fun ⟨hx,ne⟩ => ⟨ne, sound _ _ hx, fun y => minimal _ _ y hx⟩
  · rintro ⟨ne,hx,best⟩
    obtain ⟨p,hp,e,le⟩ := complete _ _ hx
    have eq : p.size = x.size := Nat.le_antisymm le (best p (sound _ _ hp) e)
    have ident : p = x := by cases p; cases x; simp_all
    exact ⟨ident ▸ hp, ne⟩

def separates (old : Bool) (p : Path) :=
  (if old then p.result.1 else p.result.2) == pass && p.result.1 != p.result.2

theorem direction (keys : List Key) (old : Bool) :
    ((changes keys).any (separates old) = true) ↔
      ∃ p ∈ paths id (keys.map choices), separates old p = true := by
  simp only [List.any_eq_true]
  constructor
  · rintro ⟨p,hp,h⟩
    exact ⟨p, ((exactChanges keys p).mp hp).2.1, h⟩
  · rintro ⟨p,hp,h⟩
    obtain ⟨q,hq,e,_⟩ := complete _ _ hp
    have ne : q.result.1 ≠ q.result.2 := by
      simp only [separates, Bool.and_eq_true, bne_iff_ne] at h
      exact e.symm ▸ h.2
    exact ⟨q, List.mem_filter.mpr ⟨(correspondence _ _).mpr hq, bne_iff_ne.mpr ne⟩,
      by simpa only [separates,e] using h⟩

def conflict (key : Key) := !(choices key).any (fun m => m.1 == (pass,pass))

theorem incompatible (key : Key) :
    conflict key = true ↔ ¬ ∃ v, valid v ∧ (move key v).1 = (pass,pass) := by
  rw [conflict, Bool.not_eq_true', ← Bool.not_eq_true, List.any_eq_true]
  simp only [coverage, beq_iff_eq]
  apply not_congr
  constructor
  · rintro ⟨_, ⟨v,h,rfl⟩,e⟩; exact ⟨v,h,e⟩
  · rintro ⟨v,h,e⟩; exact ⟨_, ⟨v,h,rfl⟩,e⟩

end Oracle
