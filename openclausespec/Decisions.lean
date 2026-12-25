import Std

/- Each layer corresponds to one distinct key. A move records the decisions of
   the two tests and whether that key is present. No parsing or trust policy. -/
namespace Decisions

inductive Verdict where
  | pass | unknown | fail
  deriving DecidableEq, Repr
open Verdict

def join : Verdict → Verdict → Verdict
  | fail, _ | _, fail => fail
  | unknown, _ | _, unknown => unknown
  | _, _ => pass

theorem precedence (a b : Verdict) :
    (join a b = fail ↔ a = fail ∨ b = fail) ∧
    (join a b = pass ↔ a = pass ∧ b = pass) := by
  cases a <;> cases b <;> decide

theorem associative (a b c : Verdict) : join (join a b) c = join a (join b c) := by
  cases a <;> cases b <;> cases c <;> decide

-- For two integer intervals, every value has a representative at zero or
-- one of the four cuts. A selected cut never exceeds the input (even at u64 max).
def cut (lo hi n : Nat) := if n < lo then 0 else if hi < n then hi+1 else lo

theorem representative (a b c d n : Nat) :
    ∃ k ∈ [0,a,b+1,c,d+1], k ≤ n ∧
      (a ≤ k ∧ k ≤ b ↔ a ≤ n ∧ n ≤ b) ∧ (c ≤ k ∧ k ≤ d ↔ c ≤ n ∧ n ≤ d) := by
  refine ⟨max (cut a b n) (cut c d n), ?_⟩
  simp only [List.mem_cons, List.not_mem_nil, or_false, cut]
  split <;> split <;> repeat' first | split | omega

abbrev Pair := Verdict × Verdict
structure Path where
  result : Pair
  size : Nat
  deriving DecidableEq

def extend (p : Path) (m : Pair × Bool) : Path :=
  ⟨(join p.result.1 m.1.1, join p.result.2 m.1.2), p.size + if m.2 then 1 else 0⟩

def expand (xs : List Path) (ms : List (Pair × Bool)) :=
  xs.flatMap fun p => ms.map (extend p)

def dominates (x y : Path) := x.result = y.result ∧ x.size ≤ y.size

-- Drop all strictly more expensive paths (ties represent the same state).
def prune (xs : List Path) :=
  (xs.filter fun x => xs.all fun y => y.result != x.result || x.size ≤ y.size)

theorem retained (xs : List Path) (x : Path) :
    x ∈ prune xs ↔ x ∈ xs ∧ ∀ y ∈ xs, y.result = x.result → x.size ≤ y.size := by
  simp [prune, List.all_eq_true]
  intro _
  constructor
  · exact fun h y hy eq => (h y hy).resolve_left (fun ne => ne eq)
  · intro h y hy
    by_cases eq : y.result = x.result
    · exact Or.inr (h y hy eq)
    · exact Or.inl eq

theorem cheapest (xs : List Path) (x : Path) (hx : x ∈ xs) :
    ∃ p ∈ prune xs, dominates p x := by
  by_cases h : ∀ y ∈ xs, y.result = x.result → x.size ≤ y.size
  · exact ⟨x, (retained _ _).mpr ⟨hx,h⟩, rfl, Nat.le_refl _⟩
  have smaller : ∃ y ∈ xs, y.result = x.result ∧ y.size < x.size := by
    apply Classical.byContradiction
    intro no
    apply h
    intro y hy eq
    exact Nat.le_of_not_lt fun lt => no ⟨y,hy,eq,lt⟩
  obtain ⟨y, hy, eq, lt⟩ := smaller
  obtain ⟨z, hz, e, le⟩ := cheapest xs y hy
  exact ⟨z, hz, e.trans eq, by omega⟩
termination_by x.size

abbrev Layers := List (List (Pair × Bool))
def paths (reduce : List Path → List Path) : Layers → List Path
  | [] => [⟨(pass,pass),0⟩]
  | ms :: rest => reduce (expand (paths reduce rest) ms)

theorem sound (ls : Layers) (x : Path) (hx : x ∈ paths prune ls) :
    x ∈ paths id ls := by
  induction ls generalizing x with
  | nil => exact hx
  | cons ms rest ih =>
    rw [paths, retained] at hx
    simp only [paths, id_eq, expand, List.mem_flatMap, List.mem_map] at hx ⊢
    obtain ⟨⟨p,hp,m,hm,rfl⟩,_⟩ := hx
    exact ⟨p,ih p hp,m,hm,rfl⟩

theorem complete (ls : Layers) (x : Path) (hx : x ∈ paths id ls) :
    ∃ y ∈ paths prune ls, dominates y x := by
  induction ls generalizing x with
  | nil => exact ⟨x,hx,rfl,Nat.le_refl _⟩
  | cons ms rest ih =>
    simp only [paths, id_eq, expand, List.mem_flatMap, List.mem_map] at hx
    obtain ⟨p,hp,m,hm,rfl⟩ := hx
    obtain ⟨q,hq,eq,le⟩ := ih p hp
    have he : extend q m ∈ expand (paths prune rest) ms :=
      List.mem_flatMap.mpr ⟨q,hq,List.mem_map.mpr ⟨m,hm,rfl⟩⟩
    obtain ⟨z,hz,e,l⟩ := cheapest _ _ he
    exact ⟨z,hz,e.trans (by simp [extend,eq]), Nat.le_trans l (Nat.add_le_add_right le _)⟩

theorem minimal (ls : Layers) (x y : Path) (hx : x ∈ paths prune ls)
    (hy : y ∈ paths id ls) (same : y.result = x.result) : x.size ≤ y.size := by
  obtain ⟨z,hz,e,l⟩ := complete _ _ hy
  cases ls with
  | nil => simp [paths] at hx hy; simp [hx,hy]
  | cons ms rest =>
    rw [paths, retained] at hx hz
    exact Nat.le_trans (hx.2 z hz.1 (e.trans same)) l

end Decisions
