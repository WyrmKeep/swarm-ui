import SwarmTape.Lists

namespace Tape

theorem Seat.moved_name (seat : Seat) (spec : SeatSpec) (profiles : List Profile) :
    (seat.moved spec profiles).name = seat.name := by
  unfold Seat.moved
  split <;> rfl

theorem Seat.moved_thread (seat : Seat) (spec : SeatSpec) (profiles : List Profile) :
    (seat.moved spec profiles).thread = spec.thread := by
  unfold Seat.moved
  split <;> rfl

theorem Seat.moved_life_of_started (seat : Seat) (spec : SeatSpec) (profiles : List Profile)
    (h : seat.life.started = true) : (seat.moved spec profiles).life = seat.life := by
  unfold Seat.moved
  simp [h]

theorem Seat.moved_profile (seat : Seat) (spec : SeatSpec) (profiles : List Profile) :
    (seat.moved spec profiles).life.profile? = none ∨
      (seat.moved spec profiles).life.profile? = seat.life.profile? := by
  by_cases hs : seat.life.started = true
  · right
    rw [Seat.moved_life_of_started seat spec profiles hs]
  · unfold Seat.moved
    simp only [hs, Bool.false_eq_true, ite_false]
    cases hl : seat.life with
    | planned => left; rfl
    | cast profile =>
      simp only []
      split
      · right; rfl
      · left; rfl
    | spawning run => simp [hl, Life.started] at hs
    | active run => simp [hl, Life.started] at hs
    | ended how => simp [hl, Life.started] at hs

theorem Seat.planned_name (spec : SeatSpec) : (Seat.planned spec).name = spec.name := rfl

theorem Seat.planned_thread (spec : SeatSpec) : (Seat.planned spec).thread = spec.thread := rfl

theorem Seat.planned_life (spec : SeatSpec) : (Seat.planned spec).life = .planned := rfl

theorem reseat_names (profiles : List Profile) (specs : List SeatSpec) (old : List Seat) :
    ((reseat profiles specs old).1.map (·.name)) = specs.map (·.name) := by
  induction specs generalizing old with
  | nil => simp [reseat]
  | cons spec specs ih =>
    unfold reseat
    cases hT : takeNamed spec.name old with
    | mk was old' =>
      simp only []
      cases was with
      | none => simp [ih, Seat.planned_name]
      | some seat => simp [ih, Seat.moved_name, (takeNamed_some hT).2.1]

theorem reseat_left_sublist (profiles : List Profile) (specs : List SeatSpec) (old : List Seat) :
    (reseat profiles specs old).2.Sublist old := by
  induction specs generalizing old with
  | nil => simp [reseat]
  | cons spec specs ih =>
    unfold reseat
    cases hT : takeNamed spec.name old with
    | mk was old' =>
      simp only []
      have hsub : old'.Sublist old := by
        have := takeNamed_sublist spec.name old
        rw [hT] at this
        exact this
      exact (ih old').trans hsub

theorem reseat_left_names (profiles : List Profile) (specs : List SeatSpec) (old : List Seat)
    (hnodup : (old.map (·.name)).Nodup) :
    ∀ q ∈ (reseat profiles specs old).2, q.name ∉ specs.map (·.name) := by
  induction specs generalizing old with
  | nil => simp [reseat]
  | cons spec specs ih =>
    unfold reseat
    cases hT : takeNamed spec.name old with
    | mk was old' =>
      simp only []
      have hsub : old'.Sublist old := by
        have := takeNamed_sublist spec.name old
        rw [hT] at this
        exact this
      have hnodup' : (old'.map (·.name)).Nodup := (hsub.map _).nodup hnodup
      have hrest := takeNamed_rest_names hT hnodup
      intro q hq hmem
      rcases List.mem_cons.mp hmem with h | h
      · have hqold' : q ∈ old' := (reseat_left_sublist profiles specs old').subset hq
        exact hrest q hqold' h
      · exact ih old' hnodup' q hq h

theorem reseat_new_mem (profiles : List Profile) (specs : List SeatSpec) (old : List Seat)
    (q' : Seat) (h : q' ∈ (reseat profiles specs old).1) :
    (∃ spec ∈ specs, q' = Seat.planned spec) ∨
      ∃ q ∈ old, ∃ spec ∈ specs, q' = q.moved spec profiles ∧ q.name = spec.name := by
  induction specs generalizing old with
  | nil => simp [reseat] at h
  | cons spec specs ih =>
    unfold reseat at h
    cases hT : takeNamed spec.name old with
    | mk was old' =>
      rw [hT] at h
      simp only [List.mem_cons] at h
      rcases h with h | h
      · cases was with
        | none =>
          left
          exact ⟨spec, List.mem_cons_self .., h⟩
        | some seat =>
          right
          obtain ⟨h1, h2, _, _⟩ := takeNamed_some hT
          exact ⟨seat, h1, spec, List.mem_cons_self .., h, h2⟩
      · rcases ih old' h with ⟨spec', hspec', rfl⟩ | ⟨q, hq, spec', hspec', rfl, hname⟩
        · left
          exact ⟨spec', List.mem_cons_of_mem _ hspec', rfl⟩
        · right
          have hsub : old'.Sublist old := by
            have := takeNamed_sublist spec.name old
            rw [hT] at this
            exact this
          exact ⟨q, hsub.subset hq, spec', List.mem_cons_of_mem _ hspec', rfl, hname⟩

theorem reseat_old_mem (profiles : List Profile) (specs : List SeatSpec) (old : List Seat)
    (q : Seat) (h : q ∈ old) :
    q ∈ (reseat profiles specs old).2 ∨
      ∃ spec ∈ specs, q.name = spec.name ∧ q.moved spec profiles ∈ (reseat profiles specs old).1 := by
  induction specs generalizing old with
  | nil => simp [reseat, h]
  | cons spec specs ih =>
    unfold reseat
    cases hT : takeNamed spec.name old with
    | mk was old' =>
      simp only []
      have hq : q ∈ old' ∨ (∃ seat, was = some seat ∧ seat = q) := by
        cases was with
        | none => left; rw [(takeNamed_none hT).1]; exact h
        | some seat =>
          rcases (takeNamed_some hT).2.2.2 q h with h' | h'
          · right; exact ⟨seat, rfl, h'.symm⟩
          · left; exact h'
      rcases hq with hq | ⟨seat, hs, rfl⟩
      · rcases ih old' hq with h' | ⟨spec', hspec', hname, hmem⟩
        · exact Or.inl h'
        · exact Or.inr ⟨spec', List.mem_cons_of_mem _ hspec', hname, List.mem_cons_of_mem _ hmem⟩
      · subst hs
        right
        obtain ⟨_, h2, _, _⟩ := takeNamed_some hT
        refine ⟨spec, List.mem_cons_self .., h2, ?_⟩
        simp

end Tape
