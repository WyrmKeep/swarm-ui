import SwarmTape.Fold
import SwarmTape.Swarm

namespace Tape

theorem Swarm.Wf.step {s : Swarm} (hw : s.Wf) (line : Line) : (s.step line).Wf := by
  cases h : s.apply line with
  | error why =>
    rw [Swarm.step_of_error h]
    exact hw
  | ok s' =>
    rw [Swarm.step_of_ok h]
    exact (Swarm.apply_ok hw h).1

theorem Swarm.Wf.foldFrom {s : Swarm} (hw : s.Wf) (lines : List Line) : (s.foldFrom lines).Wf := by
  induction lines generalizing s with
  | nil => exact hw
  | cons line rest ih => exact ih (hw.step line)

theorem homes (tape : List Line) : (fold tape).Wf :=
  Swarm.Wf.foldFrom (s := Swarm.empty) trivial tape

theorem eq_of_nodup_map {α β : Type} (f : α → β) {l : List α} (hn : (l.map f).Nodup) {a b : α}
    (ha : a ∈ l) (hb : b ∈ l) (h : f a = f b) : a = b := by
  induction l with
  | nil => cases ha
  | cons x rest ih =>
    simp only [List.map_cons, List.nodup_cons] at hn
    rcases List.mem_cons.mp ha with ha' | ha' <;> rcases List.mem_cons.mp hb with hb' | hb'
    · rw [ha', hb']
    · subst ha'
      exact absurd (List.mem_map.mpr ⟨b, hb', h.symm⟩) hn.1
    · subst hb'
      exact absurd (List.mem_map.mpr ⟨a, ha', h⟩) hn.1
    · exact ih hn.2 ha' hb'

theorem Swarm.entries_unique {s : Swarm} (hw : s.Wf) {n : String} {l₁ l₂ : Life}
    (h₁ : (n, l₁) ∈ s.entries) (h₂ : (n, l₂) ∈ s.entries) : l₁ = l₂ := by
  cases s with
  | empty => cases h₁
  | opened o =>
    obtain ⟨q₁, hq₁, hn₁, rfl⟩ := Open.mem_entries.mp h₁
    obtain ⟨q₂, hq₂, hn₂, rfl⟩ := Open.mem_entries.mp h₂
    rw [eq_of_nodup_map (·.name) hw.1 hq₁ hq₂ (hn₁.trans hn₂.symm)]
  | closed c =>
    obtain ⟨q₁, hq₁, hn₁, rfl⟩ := Closed.mem_entries.mp h₁
    obtain ⟨q₂, hq₂, hn₂, rfl⟩ := Closed.mem_entries.mp h₂
    rw [eq_of_nodup_map (·.name) hw.1 hq₁ hq₂ (hn₁.trans hn₂.symm)]

end Tape
