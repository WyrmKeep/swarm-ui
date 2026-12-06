import SwarmTape.Homes
import SwarmTape.Stage
import SwarmTape.Consent

namespace Tape

theorem Life.Follows.trans {a b c : Life} (h₁ : a.Follows b) (h₂ : b.Follows c) : a.Follows c :=
  ⟨fun ha =>
    let ⟨hb, hp⟩ := h₁.1 ha
    let ⟨hc, hq⟩ := h₂.1 hb
    ⟨hc, hq.trans hp⟩,
  fun how ha => h₂.2 how (h₁.2 how ha)⟩

theorem Swarm.Keeps.refl (s : Swarm) : Swarm.Keeps s s :=
  fun _ life hmem _ => ⟨life, hmem, Life.Follows.refl life⟩

theorem Swarm.Keeps.trans {s t u : Swarm} (h₁ : Swarm.Keeps s t) (h₂ : Swarm.Keeps t u) :
    Swarm.Keeps s u := by
  intro n life hmem hs
  obtain ⟨life', hmem', hf⟩ := h₁ n life hmem hs
  obtain ⟨life'', hmem'', hf'⟩ := h₂ n life' hmem' (hf.1 hs).1
  exact ⟨life'', hmem'', hf.trans hf'⟩

theorem Swarm.keeps_step {s : Swarm} (hw : s.Wf) (line : Line) : Swarm.Keeps s (s.step line) := by
  cases h : s.apply line with
  | error why =>
    rw [Swarm.step_of_error h]
    exact Swarm.Keeps.refl s
  | ok s' =>
    rw [Swarm.step_of_ok h]
    exact (Swarm.apply_ok hw h).2.1

theorem Swarm.keeps_foldFrom {s : Swarm} (hw : s.Wf) (lines : List Line) :
    Swarm.Keeps s (s.foldFrom lines) := by
  induction lines generalizing s with
  | nil => exact Swarm.Keeps.refl s
  | cons line rest ih => exact (Swarm.keeps_step hw line).trans (ih (hw.step line))

theorem keeps_fold_append (xs ys : List Line) : Swarm.Keeps (fold xs) (fold (xs ++ ys)) := by
  rw [fold_append]
  exact Swarm.keeps_foldFrom (homes xs) ys

theorem Life.profile?_of_run? {life : Life} {run : Run} (h : life.run? = some run) :
    life.profile? = some run.profile := by
  cases life <;> simp_all [Life.run?, Life.profile?, Ended.run?]

theorem Swarm.closed_final (c : Closed) (line : Line) :
    (Swarm.closed c).apply line = .error .closed := by
  simp [Swarm.apply]

theorem Swarm.closed_step (c : Closed) (line : Line) :
    (Swarm.closed c).step line = .closed c := by
  rw [Swarm.step_of_error (Swarm.closed_final c line)]

theorem Swarm.closed_foldFrom (c : Closed) (lines : List Line) :
    (Swarm.closed c).foldFrom lines = .closed c := by
  induction lines with
  | nil => rfl
  | cons line rest ih => rw [Swarm.foldFrom_cons, Swarm.closed_step, ih]

theorem Swarm.ended_final {s s' : Swarm} {line : Line} (hw : s.Wf) (h : s.apply line = .ok s')
    {n : String} {how : Ended} (hmem : (n, Life.ended how) ∈ s.entries) :
    (n, Life.ended how) ∈ s'.entries := by
  obtain ⟨_, hkeep, _⟩ := Swarm.apply_ok hw h
  obtain ⟨life', hmem', hf⟩ := hkeep n _ hmem rfl
  rw [hf.2 how rfl] at hmem'
  exact hmem'

theorem Swarm.started_never_moved_back {s s' : Swarm} {line : Line} (hw : s.Wf)
    (h : s.apply line = .ok s') {n : String} {life : Life} (hmem : (n, life) ∈ s.entries)
    (hlive : life.live = true) :
    ∃ life', (n, life') ∈ s'.entries ∧ (life'.live = true ∨ life'.isEnded = true) ∧
      life'.run?.map Run.profile = life.run?.map Run.profile := by
  obtain ⟨_, hkeep, _⟩ := Swarm.apply_ok hw h
  have hs : life.started = true := by
    cases life <;> simp_all [Life.live, Life.started]
  obtain ⟨life', hmem', hf⟩ := hkeep n life hmem hs
  obtain ⟨hs', hp⟩ := hf.1 hs
  refine ⟨life', hmem', ?_, ?_⟩
  · cases life' <;> simp_all [Life.live, Life.isEnded, Life.started]
  · have e₁ : ∀ l : Life, l.started = true → l.profile? = l.run?.map Run.profile := by
      intro l hl
      cases l <;> simp_all [Life.started, Life.profile?, Life.run?]
    rw [← e₁ _ hs', ← e₁ _ hs, hp]

theorem ended_final_fold (xs ys : List Line) {n : String} {how : Ended}
    (hmem : (n, Life.ended how) ∈ (fold xs).entries) :
    (n, Life.ended how) ∈ (fold (xs ++ ys)).entries := by
  obtain ⟨life', hmem', hf⟩ := keeps_fold_append xs ys n _ hmem rfl
  rw [hf.2 how rfl] at hmem'
  exact hmem'

theorem started_kept_fold (xs ys : List Line) {n : String} {life : Life}
    (hmem : (n, life) ∈ (fold xs).entries) (hs : life.started = true) :
    ∃ life', (n, life') ∈ (fold (xs ++ ys)).entries ∧ life'.started = true ∧
      life'.profile? = life.profile? := by
  obtain ⟨life', hmem', hf⟩ := keeps_fold_append xs ys n life hmem hs
  exact ⟨life', hmem', (hf.1 hs).1, (hf.1 hs).2⟩

theorem consent_entries (tape : List Line) {n : String} {life : Life}
    (hmem : (n, life) ∈ (fold tape).entries) {p : String} (hp : life.profile? = some p) :
    Confirmed tape n p :=
  (latest_confirm_entries tape n life hmem p hp).confirmed

theorem consent (tape : List Line) {n : String} {life : Life} {run : Run}
    (hmem : (n, life) ∈ (fold tape).entries) (hrun : life.run? = some run) :
    Confirmed tape n run.profile :=
  consent_entries tape hmem (Life.profile?_of_run? hrun)

theorem consent_latest (tape : List Line) {n : String} {life : Life} {run : Run}
    (hmem : (n, life) ∈ (fold tape).entries) (hrun : life.run? = some run) :
    LatestConfirm tape n run.profile :=
  latest_confirm_entries tape n life hmem run.profile (Life.profile?_of_run? hrun)

theorem consent_cast (tape : List Line) {n profile : String}
    (hmem : (n, Life.cast profile) ∈ (fold tape).entries) : LatestConfirm tape n profile :=
  latest_confirm_entries tape n _ hmem profile rfl

end Tape
