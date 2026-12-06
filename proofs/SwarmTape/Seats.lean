import SwarmTape.Reseat
import SwarmTape.Plan

namespace Tape

def Life.Follows (before after : Life) : Prop :=
  (before.started = true → after.started = true ∧ after.profile? = before.profile?) ∧
    ∀ how, before = .ended how → after = .ended how

theorem Life.Follows.refl (life : Life) : life.Follows life :=
  ⟨fun h => ⟨h, rfl⟩, fun _ h => h⟩

def Seat.Tame (f : Seat → Except Why Seat) : Prop :=
  ∀ seat seat', f seat = .ok seat' →
    seat'.name = seat.name ∧ seat'.thread = seat.thread ∧ seat.life.Follows seat'.life ∧
      (seat'.life.profile? = none ∨ seat'.life.profile? = seat.life.profile?)

theorem Seat.woke_tame : Seat.Tame Seat.woke := by
  intro seat seat' h
  unfold Seat.woke at h
  cases hl : seat.life <;> simp only [hl] at h <;> try cases h
  all_goals
    simp [Life.Follows, Life.started, Life.profile?]

theorem Seat.spoke_tame : Seat.Tame Seat.spoke := by
  intro seat seat' h
  unfold Seat.spoke at h
  cases hw : seat.woke with
  | error why => simp [hw] at h
  | ok woke =>
    simp only [hw, Except.ok.injEq] at h
    obtain ⟨h1, h2, h3, h4⟩ := Seat.woke_tame seat woke hw
    subst h
    exact ⟨h1, h2, h3, h4⟩

theorem Seat.spawned_tame (profile : String) : Seat.Tame (Seat.spawned profile) := by
  intro seat seat' h
  unfold Seat.spawned at h
  cases hl : seat.life <;> simp only [hl] at h <;> try cases h
  rename_i cast
  by_cases hc : cast = profile
  · simp [hc] at h
    subst h
    subst hc
    simp [Life.Follows, Life.started, Life.profile?]
  · simp [hc] at h

theorem Seat.finished_tame (how : Run → Ended) (hhow : ∀ run, (how run).run? = some run) :
    Seat.Tame (Seat.finished how) := by
  intro seat seat' h
  unfold Seat.finished at h
  cases hl : seat.life <;> simp only [hl] at h <;> try cases h
  all_goals
    simp [Life.Follows, Life.started, Life.profile?, hhow]

theorem Seat.cancelled_tame : Seat.Tame Seat.cancelled := by
  intro seat seat' h
  unfold Seat.cancelled at h
  cases hl : seat.life <;> simp only [hl] at h <;> try cases h
  all_goals
    simp [Life.Follows, Life.started, Life.profile?, Life.settle, Ended.run?]

end Tape
