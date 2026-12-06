import SwarmTape.Model

namespace Tape

theorem updateFirst_ok {name : String} {f : Seat → Except Why Seat} {seats seats' : List Seat}
    (h : updateFirst name f seats = .ok seats') :
    ∃ pre seat seat' post, seats = pre ++ seat :: post ∧ seats' = pre ++ seat' :: post ∧
      (∀ q ∈ pre, q.name ≠ name) ∧ seat.name = name ∧ f seat = .ok seat' := by
  induction seats generalizing seats' with
  | nil => simp [updateFirst] at h
  | cons head rest ih =>
    unfold updateFirst at h
    by_cases hname : head.name = name
    · simp only [hname, beq_self_eq_true, ite_true] at h
      cases hf : f head with
      | error why => simp [hf] at h
      | ok seat' =>
        simp only [hf, Except.ok.injEq] at h
        exact ⟨[], head, seat', rest, rfl, by simp [← h], by simp, hname, hf⟩
    · have hne : (head.name == name) = false := by simpa using hname
      simp only [hne, Bool.false_eq_true, ite_false] at h
      cases hr : updateFirst name f rest with
      | error why => simp [hr] at h
      | ok rest' =>
        simp only [hr, Except.ok.injEq] at h
        obtain ⟨pre, seat, seat', post, h1, h2, h3, h4, h5⟩ := ih hr
        refine ⟨head :: pre, seat, seat', post, by simp [h1], by simp [← h, h2], ?_, h4, h5⟩
        intro q hq
        rcases List.mem_cons.mp hq with rfl | hq
        · exact hname
        · exact h3 q hq

theorem takeNamed_some {name : String} {old old' : List Seat} {q : Seat}
    (h : takeNamed name old = (some q, old')) :
    q ∈ old ∧ q.name = name ∧ old'.Sublist old ∧ ∀ r ∈ old, r = q ∨ r ∈ old' := by
  induction old generalizing old' with
  | nil => simp [takeNamed] at h
  | cons head rest ih =>
    unfold takeNamed at h
    by_cases hname : head.name = name
    · simp only [hname, beq_self_eq_true, ite_true, Prod.mk.injEq, Option.some.injEq] at h
      obtain ⟨rfl, rfl⟩ := h
      refine ⟨by simp, hname, List.sublist_cons_self _ _, ?_⟩
      intro r hr
      rcases List.mem_cons.mp hr with rfl | hr
      · exact Or.inl rfl
      · exact Or.inr hr
    · have hne : (head.name == name) = false := by simpa using hname
      simp only [hne, Bool.false_eq_true, ite_false] at h
      cases hr : takeNamed name rest with
      | mk found rest' =>
        simp only [hr, Prod.mk.injEq] at h
        obtain ⟨hfound, rfl⟩ := h
        obtain ⟨h1, h2, h3, h4⟩ := ih (by rw [hr, hfound])
        refine ⟨List.mem_cons_of_mem _ h1, h2, h3.cons_cons _, ?_⟩
        intro r hr'
        rcases List.mem_cons.mp hr' with rfl | hr'
        · exact Or.inr (List.mem_cons_self ..)
        · rcases h4 r hr' with h | h
          · exact Or.inl h
          · exact Or.inr (List.mem_cons_of_mem _ h)

theorem takeNamed_none {name : String} {old old' : List Seat}
    (h : takeNamed name old = (none, old')) : old' = old ∧ ∀ r ∈ old, r.name ≠ name := by
  induction old generalizing old' with
  | nil => simp [takeNamed] at h; simp [h]
  | cons head rest ih =>
    unfold takeNamed at h
    by_cases hname : head.name = name
    · simp [hname] at h
    · have hne : (head.name == name) = false := by simpa using hname
      simp only [hne, Bool.false_eq_true, ite_false] at h
      cases hr : takeNamed name rest with
      | mk found rest' =>
        simp only [hr, Prod.mk.injEq] at h
        obtain ⟨hfound, rfl⟩ := h
        obtain ⟨h1, h2⟩ := ih (by rw [hr, hfound])
        refine ⟨by rw [h1], ?_⟩
        intro r hr'
        rcases List.mem_cons.mp hr' with rfl | hr'
        · exact hname
        · exact h2 r hr'

theorem takeNamed_sublist (name : String) (old : List Seat) :
    (takeNamed name old).2.Sublist old := by
  cases hT : takeNamed name old with
  | mk was old' =>
    show old'.Sublist old
    cases was with
    | none =>
      rw [(takeNamed_none hT).1]
      exact List.Sublist.refl _
    | some seat => exact (takeNamed_some hT).2.2.1

theorem takeNamed_rest_names {name : String} {old old' : List Seat} {found : Option Seat}
    (h : takeNamed name old = (found, old')) (hnodup : (old.map (·.name)).Nodup) :
    ∀ r ∈ old', r.name ≠ name := by
  cases found with
  | none =>
    obtain ⟨rfl, h2⟩ := takeNamed_none h
    exact h2
  | some q =>
    induction old generalizing old' with
    | nil => simp [takeNamed] at h
    | cons head rest ih =>
      unfold takeNamed at h
      by_cases hname : head.name = name
      · simp only [hname, beq_self_eq_true, ite_true, Prod.mk.injEq, Option.some.injEq] at h
        obtain ⟨rfl, rfl⟩ := h
        intro r hr hrn
        simp only [List.map_cons, List.nodup_cons] at hnodup
        exact hnodup.1 (List.mem_map.mpr ⟨r, hr, by rw [hrn, hname]⟩)
      · have hne : (head.name == name) = false := by simpa using hname
        simp only [hne, Bool.false_eq_true, ite_false] at h
        cases hr : takeNamed name rest with
        | mk found' rest' =>
          simp only [hr, Prod.mk.injEq] at h
          obtain ⟨hfound, rfl⟩ := h
          simp only [List.map_cons, List.nodup_cons] at hnodup
          have := ih (old' := rest') hnodup.2 (by rw [hr, hfound])
          intro r hr'
          rcases List.mem_cons.mp hr' with rfl | hr'
          · exact hname
          · exact this r hr'

end Tape
