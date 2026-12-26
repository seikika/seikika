import Lean

/- Inspect kernel terms, including constructors and indirect definitions.
   Ignore proof bodies. The pinned toolchain supplies the trusted Std boundary. -/
open Lean

private partial def visit (std env : Environment) (n : Name) : StateT NameSet IO Unit := do
  if std.contains n || (← get).contains n then return
  modify (·.insert n)
  let some c := env.find? n | throw <| IO.userError s!"missing declaration {n}"
  let deps := match c with
    | .thmInfo _ => c.type.getUsedConstantsAsSet
    | _ => c.getUsedConstantsAsSet
  for dep in deps.toList do visit std env dep

-- Bound variables use de Bruijn indices. Discard source annotations and
-- generated binder names so a proof edit cannot renumber later binders.
private partial def normalize : Expr → Expr
  | .mdata _ e => normalize e
  | .lam _ t b i => .lam .anonymous (normalize t) (normalize b) i
  | .forallE _ t b i => .forallE .anonymous (normalize t) (normalize b) i
  | .letE _ t v b d => .letE .anonymous (normalize t) (normalize v) (normalize b) d
  | .app f a => .app (normalize f) (normalize a)
  | .proj n i e => .proj n i (normalize e)
  | e => e

private def describe (c : ConstantInfo) : String :=
  let body := match c with
    | .defnInfo d => reprStr (normalize d.value)
    | .opaqueInfo d => reprStr (normalize d.value)
    | .inductInfo d => reprStr d.ctors
    | .thmInfo _ => "theorem"
    | .recInfo _ => "recursor"
    | .ctorInfo _ => "constructor"
    | .axiomInfo _ => "axiom"
    | .quotInfo _ => "quotient"
  Json.compress <| toJson [reprStr c.name, reprStr c.levelParams, reprStr (normalize c.type), body]

def main (roots : List String) : IO Unit := do
  initSearchPath (← findSysroot)
  let std ← importModules #[{ module := `Std }] {}
  let env ← importModules #[{ module := `Statements }] {}
  let (_, names) ← (roots.forM fun root => visit std env root.toName).run {}
  for n in names.toList.mergeSort Name.quickLt do
    let some c := env.find? n | throw <| IO.userError s!"unknown declaration {n}"
    IO.println (describe c)
