import SwarmTape.Model

namespace Tape

theorem Swarm.step_of_error {s : Swarm} {line : Line} {why : Why}
    (h : s.apply line = .error why) : s.step line = s := by
  simp [Swarm.step, h]

theorem Swarm.step_of_ok {s s' : Swarm} {line : Line}
    (h : s.apply line = .ok s') : s.step line = s' := by
  simp [Swarm.step, h]

theorem Swarm.foldFrom_nil (s : Swarm) : s.foldFrom [] = s := rfl

theorem Swarm.foldFrom_cons (s : Swarm) (line : Line) (lines : List Line) :
    s.foldFrom (line :: lines) = (s.step line).foldFrom lines := rfl

theorem Swarm.foldFrom_append (s : Swarm) (xs ys : List Line) :
    s.foldFrom (xs ++ ys) = (s.foldFrom xs).foldFrom ys := by
  simp [Swarm.foldFrom, List.foldl_append]

theorem fold_nil : fold [] = Swarm.empty := rfl

theorem fold_append (xs ys : List Line) : fold (xs ++ ys) = (fold xs).foldFrom ys :=
  Swarm.foldFrom_append _ _ _

theorem fold_snoc (xs : List Line) (line : Line) : fold (xs ++ [line]) = (fold xs).step line := by
  rw [fold_append]
  rfl

theorem fold_take_succ (tape : List Line) (n : Nat) (h : n < tape.length) :
    fold (tape.take (n + 1)) = (fold (tape.take n)).step tape[n] := by
  rw [List.take_add_one, List.getElem?_eq_getElem h]
  exact fold_snoc _ _

theorem tape_induction {P : List Line → Prop} (nil : P [])
    (snoc : ∀ xs line, P xs → P (xs ++ [line])) (tape : List Line) : P tape := by
  have key : ∀ (ys pre : List Line), P pre → P (pre ++ ys) := by
    intro ys
    induction ys with
    | nil =>
      intro pre h
      simpa using h
    | cons y ys ih =>
      intro pre h
      simpa using ih (pre ++ [y]) (snoc pre y h)
  simpa using key tape [] nil

theorem fold_prefix (xs ys : List Line) (n : Nat) (h : n = xs.length) :
    fold ((xs ++ ys).take n) = fold xs := by
  subst h
  simp

end Tape
