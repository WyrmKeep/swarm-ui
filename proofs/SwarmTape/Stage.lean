import SwarmTape.Step

namespace Tape

inductive Stage where
  | planned
  | cast
  | spawning
  | active
  | done
  | failed
  | cancelled
  deriving DecidableEq, Repr

def Stage.all : List Stage :=
  [.planned, .cast, .spawning, .active, .done, .failed, .cancelled]

def Ended.stage : Ended → Stage
  | .done _ _ => .done
  | .failed _ => .failed
  | .cancelled _ => .cancelled

def Life.stage : Life → Stage
  | .planned => .planned
  | .cast _ => .cast
  | .spawning _ => .spawning
  | .active _ => .active
  | .ended how => how.stage

def Swarm.lives (s : Swarm) : List Life :=
  s.entries.map Prod.snd

def Swarm.seatCount : Swarm → Nat
  | .empty => 0
  | .opened o => o.seats.length
  | .closed c => c.seats.length

def Swarm.count (s : Swarm) (stage : Stage) : Nat :=
  s.lives.countP fun life => life.stage = stage

theorem Swarm.lives_length (s : Swarm) : s.lives.length = s.seatCount := by
  cases s <;> simp [Swarm.lives, Swarm.entries, Swarm.seatCount]

theorem conservation_lives (lives : List Life) :
    (lives.countP fun life => life.stage = .planned) +
      (lives.countP fun life => life.stage = .cast) +
      (lives.countP fun life => life.stage = .spawning) +
      (lives.countP fun life => life.stage = .active) +
      (lives.countP fun life => life.stage = .done) +
      (lives.countP fun life => life.stage = .failed) +
      (lives.countP fun life => life.stage = .cancelled) = lives.length := by
  induction lives with
  | nil => simp
  | cons life rest ih =>
    simp only [List.countP_cons, List.length_cons]
    cases life.stage <;> simp <;> omega

theorem conservation (s : Swarm) :
    s.count .planned + s.count .cast + s.count .spawning + s.count .active +
      s.count .done + s.count .failed + s.count .cancelled = s.seatCount := by
  rw [← Swarm.lives_length]
  exact conservation_lives s.lives

theorem closed_stage (c : Closed) (life : Life) (n : String)
    (h : (n, life) ∈ (Swarm.closed c).entries) :
    life.stage = .done ∨ life.stage = .failed ∨ life.stage = .cancelled := by
  obtain ⟨q, _, _, rfl⟩ := Closed.mem_entries.mp h
  cases q.how <;> simp [Life.stage, Ended.stage]

theorem closed_no_live (c : Closed) :
    (Swarm.closed c).count .planned = 0 ∧ (Swarm.closed c).count .cast = 0 ∧
      (Swarm.closed c).count .spawning = 0 ∧ (Swarm.closed c).count .active = 0 := by
  have key : ∀ stage, stage = .planned ∨ stage = .cast ∨ stage = .spawning ∨ stage = .active →
      (Swarm.closed c).count stage = 0 := by
    intro stage hstage
    unfold Swarm.count
    rw [List.countP_eq_zero]
    intro life hlife
    obtain ⟨⟨n, life'⟩, hmem, rfl⟩ := List.mem_map.mp hlife
    rcases closed_stage c life' n hmem with h | h | h <;>
      rcases hstage with rfl | rfl | rfl | rfl <;> simp [h]
  exact ⟨key _ (Or.inl rfl), key _ (Or.inr (Or.inl rfl)),
    key _ (Or.inr (Or.inr (Or.inl rfl))), key _ (Or.inr (Or.inr (Or.inr rfl)))⟩

theorem conservation_fold (tape : List Line) :
    (fold tape).count .planned + (fold tape).count .cast + (fold tape).count .spawning +
      (fold tape).count .active + (fold tape).count .done + (fold tape).count .failed +
      (fold tape).count .cancelled = (fold tape).seatCount :=
  conservation _

theorem closed_fold_no_live (tape : List Line) (c : Closed) (h : fold tape = .closed c) :
    (fold tape).count .planned = 0 ∧ (fold tape).count .cast = 0 ∧
      (fold tape).count .spawning = 0 ∧ (fold tape).count .active = 0 := by
  rw [h]
  exact closed_no_live c

end Tape
