import SwarmTape.Reseat
import SwarmTape.Plan
import SwarmTape.Rows

namespace Tape

def Life.Follows (before after : Life) : Prop :=
  (before.started = true → after.started = true ∧ after.profile? = before.profile?) ∧
    ∀ how, before = .ended how → after = .ended how

theorem Life.Follows.refl (life : Life) : life.Follows life :=
  ⟨fun h => ⟨h, rfl⟩, fun _ h => h⟩

def Seat.Tame (ready : Row → Prop) (f : Seat → Except Why Seat) : Prop :=
  ∀ seat seat', f seat = .ok seat' →
    seat'.name = seat.name ∧ seat'.thread = seat.thread ∧ seat.life.Follows seat'.life ∧
      (seat'.life.profile? = none ∨ seat'.life.profile? = seat.life.profile?) ∧
      Row.Kin ready seat.row seat'.row

theorem Seat.woke_tame (ready : Row → Prop) : Seat.Tame ready Seat.woke := by
  intro seat seat' h
  unfold Seat.woke at h
  cases hl : seat.life <;> simp only [hl] at h <;> try cases h
  all_goals
    refine ⟨rfl, rfl, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
      simp [Life.Follows, Life.started, Life.profile?, Seat.row, Life.run?, hl]

theorem Seat.spoke_tame (ready : Row → Prop) : Seat.Tame ready Seat.spoke := by
  intro seat seat' h
  unfold Seat.spoke at h
  cases hw : seat.woke with
  | error why => simp [hw] at h
  | ok woke =>
    simp only [hw, Except.ok.injEq] at h
    obtain ⟨h1, h2, h3, h4, h5⟩ := Seat.woke_tame ready seat woke hw
    subst h
    exact ⟨h1, h2, h3, h4, h5⟩

theorem Seat.noted_tame (ready : Row → Prop) (usage : Option Nat) :
    Seat.Tame ready (Seat.noted usage) := by
  intro seat seat' h
  unfold Seat.noted at h
  cases hw : seat.woke with
  | error why => simp [hw] at h
  | ok woke =>
    simp only [hw, Except.ok.injEq] at h
    obtain ⟨h1, h2, h3, h4, h5⟩ := Seat.woke_tame ready seat woke hw
    subst h
    exact ⟨h1, h2, h3, h4, h5⟩

theorem Seat.spawned_tame (profile : String) (finished : String → Bool) (broke : Bool) :
    Seat.Tame (fun row => row.after.all finished = true) (Seat.spawned profile finished broke) := by
  intro seat seat' h
  unfold Seat.spawned at h
  cases hl : seat.life <;> simp only [hl] at h <;> try cases h
  rename_i cast
  by_cases hc : cast = profile
  · by_cases hw : seat.after.all finished = true
    · by_cases hb : broke = true
      · simp [hc, hw, hb] at h
      · simp only [hc, hw, hb, bne_self_eq_false, Bool.false_eq_true, ite_false, Bool.not_true,
          Except.ok.injEq] at h
        subst h
        subst hc
        refine ⟨rfl, rfl, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
          simp [Life.Follows, Life.started, Life.profile?, Seat.row, Life.run?, hl, hw]
    · simp [hc, hw] at h
  · simp [hc] at h

theorem Seat.failed_tame (ready : Row → Prop) (usage : Option Nat) :
    Seat.Tame ready (Seat.finished .failed usage) := by
  intro seat seat' h
  unfold Seat.finished at h
  cases hl : seat.life <;> simp only [hl] at h <;> try cases h
  all_goals
    refine ⟨rfl, rfl, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
      simp [Life.Follows, Life.started, Life.profile?, Seat.row, Life.run?, Ended.run?, hl]

theorem Seat.concluded_tame (ready : Row → Prop) (check : Option Bool) (usage : Option Nat) :
    Seat.Tame ready (Seat.concluded check usage) := by
  intro seat seat' h
  unfold Seat.concluded at h
  by_cases hg : (seat.life.live && seat.check && check != some true) = true
  · rw [ite_eq_left hg] at h
    cases h
  · rw [ite_eq_right hg] at h
    unfold Seat.finished at h
    cases hl : seat.life <;> simp only [hl] at h <;> try cases h
    all_goals
      simp only [hl, Life.live, Bool.true_and, Bool.not_eq_true] at hg
    all_goals
      have hc : seat.check = true → check = some true := by
        intro hs
        simpa [hs] using hg
    all_goals
      refine ⟨rfl, rfl, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
        simp [Life.Follows, Life.started, Life.profile?, Seat.row, Life.run?, Ended.run?, hl]
    all_goals exact hc

theorem Seat.cancelled_tame (ready : Row → Prop) : Seat.Tame ready Seat.cancelled := by
  intro seat seat' h
  unfold Seat.cancelled at h
  cases hl : seat.life <;> simp only [hl] at h <;> try cases h
  all_goals
    refine ⟨rfl, rfl, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
      simp [Life.Follows, Life.started, Life.profile?, Seat.row, Life.settle, Ended.run?,
        Life.run?, hl]

end Tape
