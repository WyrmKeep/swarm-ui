import SwarmTape.Homes

namespace Tape

def Accepted (tape : List Line) (line : Line) : Prop :=
  ∃ s, (fold tape).apply line = .ok s

def Names (line : Line) (name : String) : Prop :=
  line.actor = .user ∧ ∃ cast budget, line.event = .confirm cast budget ∧
    ∃ profile, cast.lookup name = some profile

def Confirmed (tape : List Line) (name profile : String) : Prop :=
  ∃ xs line ys, tape = xs ++ line :: ys ∧ line.actor = .user ∧
    (∃ cast budget, line.event = .confirm cast budget ∧ cast.lookup name = some profile) ∧
      Accepted xs line

def NoLaterConfirm (name : String) : List Line → List Line → Prop
  | _, [] => True
  | before, line :: rest =>
    (Accepted before line → ¬ Names line name) ∧ NoLaterConfirm name (before ++ [line]) rest

def LatestConfirm (tape : List Line) (name profile : String) : Prop :=
  ∃ xs line ys, tape = xs ++ line :: ys ∧ line.actor = .user ∧
    (∃ cast budget, line.event = .confirm cast budget ∧ cast.lookup name = some profile) ∧
      Accepted xs line ∧
      NoLaterConfirm name (xs ++ [line]) ys

theorem NoLaterConfirm.snoc {name : String} {line : Line} :
    ∀ (rest before : List Line), NoLaterConfirm name before rest →
      (Accepted (before ++ rest) line → ¬ Names line name) →
        NoLaterConfirm name before (rest ++ [line])
  | [], before, _, h => by
    refine ⟨?_, trivial⟩
    simpa using h
  | next :: rest, before, ⟨h₁, h₂⟩, h => by
    refine ⟨h₁, NoLaterConfirm.snoc rest (before ++ [next]) h₂ ?_⟩
    simpa using h

theorem LatestConfirm.snoc {tape : List Line} {name profile : String}
    (h : LatestConfirm tape name profile) (line : Line)
    (hline : Accepted tape line → ¬ Names line name) :
    LatestConfirm (tape ++ [line]) name profile := by
  obtain ⟨xs, c, ys, rfl, hu, hc, ha, hn⟩ := h
  refine ⟨xs, c, ys ++ [line], by simp, hu, hc, ha, ?_⟩
  refine NoLaterConfirm.snoc ys (xs ++ [c]) hn ?_
  simpa using hline

theorem LatestConfirm.confirmed {tape : List Line} {name profile : String}
    (h : LatestConfirm tape name profile) : Confirmed tape name profile := by
  obtain ⟨xs, c, ys, h₁, h₂, h₃, h₄, _⟩ := h
  exact ⟨xs, c, ys, h₁, h₂, h₃, h₄⟩

theorem Swarm.confirm_pins {s s' : Swarm} {cast : List (String × String)} {budget : Option Nat}
    (hw : s.Wf) (h : s.apply ⟨.user, .confirm cast budget⟩ = .ok s') {name profile : String}
    (hl : cast.lookup name = some profile) {life : Life} (hmem : (name, life) ∈ s'.entries) :
    life = .cast profile := by
  cases s with
  | closed c => simp [Swarm.apply] at h
  | empty => simp [Swarm.apply] at h
  | opened o =>
    have key : (Swarm.opened o).apply ⟨.user, .confirm cast budget⟩ =
        (match o.confirm cast budget with
          | .ok o' => .ok (.opened o')
          | .error why => .error why) := rfl
    rw [key] at h
    cases hc : o.confirm cast budget with
    | error why => simp [hc] at h
    | ok o' =>
      simp only [hc, Except.ok.injEq] at h
      subst h
      obtain ⟨_, hs, _, _⟩ := Open.confirm_ok hw.1 hc
      obtain ⟨q', hq', hn, hlife⟩ := Open.mem_entries.mp hmem
      rw [hs] at hq'
      obtain ⟨r, _, hr⟩ := List.mem_map.mp hq'
      subst hr
      cases hlk : cast.lookup r.name with
      | none =>
        simp only [hlk] at hn
        rw [hn, hl] at hlk
        cases hlk
      | some profile' =>
        simp only [hlk] at hn hlife
        rw [hn, hl] at hlk
        cases hlk
        exact hlife.symm

theorem latest_confirm_entries (tape : List Line) :
    ∀ n life, (n, life) ∈ (fold tape).entries → ∀ p, life.profile? = some p →
      LatestConfirm tape n p := by
  induction tape using tape_induction with
  | nil =>
    intro n life hmem
    cases hmem
  | snoc xs line ih =>
    intro n life hmem p hp
    rw [fold_snoc] at hmem
    cases hl : (fold xs).apply line with
    | error why =>
      rw [Swarm.step_of_error hl] at hmem
      refine (ih n life hmem p hp).snoc line ?_
      rintro ⟨s, hs⟩
      rw [hl] at hs
      cases hs
    | ok s' =>
      rw [Swarm.step_of_ok hl] at hmem
      obtain ⟨_, _, hg⟩ := Swarm.apply_ok (homes xs) hl
      by_cases hn : Names line n
      · obtain ⟨hu, cast, budget, he, q, hq⟩ := hn
        obtain ⟨actor, event⟩ := line
        simp only [] at hu he
        subst hu he
        have hlife := Swarm.confirm_pins (homes xs) hl hq hmem
        subst hlife
        simp only [Life.profile?, Option.some.injEq] at hp
        subst hp
        exact ⟨xs, _, [], by simp, rfl, ⟨cast, budget, rfl, hq⟩, ⟨s', hl⟩, trivial⟩
      · rcases hg n life p hmem hp with ⟨life₀, hmem₀, hp₀⟩ | ⟨hu, cast, budget, he, hlk⟩
        · exact (ih n life₀ hmem₀ p hp₀).snoc line fun _ => hn
        · exact absurd ⟨hu, cast, budget, he, p, hlk⟩ hn

end Tape
