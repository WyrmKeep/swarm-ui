import SwarmTape.Open

namespace Tape

theorem Open.replan_ok {o o' : Open} {plan : Plan} (h : o.replan plan = .ok o') :
    plan.fault = none ∧ o.stranded plan = false ∧
      ∃ seated left, reseat o.profiles plan.seats o.seats = (seated, left) ∧
        o'.threads = plan.threads ∧ o'.seats = seated ++ left.filter (·.life.started) ∧
          fits o'.seats = none ∧ o'.budget = o.budget := by
  unfold Open.replan at h
  cases hf : plan.fault with
  | some fault => simp [hf] at h
  | none =>
    simp only [hf] at h
    by_cases hs : o.stranded plan = true
    · simp [hs] at h
    · have hs' : o.stranded plan = false := by simpa using hs
      simp only [hs, Bool.false_eq_true, ite_false] at h
      cases hr : reseat o.profiles plan.seats o.seats with
      | mk seated left =>
        simp only [hr] at h
        cases hfit : fits (seated ++ left.filter (·.life.started)) with
        | some fault => simp [hfit] at h
        | none =>
          simp only [hfit, Except.ok.injEq] at h
          subst h
          exact ⟨rfl, hs', seated, left, rfl, rfl, rfl, hfit, rfl⟩

theorem Open.replan_evolves {o o' : Open} {plan : Plan} (h : o.replan plan = .ok o') :
    o.Evolves o' (fun _ _ => False) := by
  obtain ⟨_, _, seated, left, hr, _, hseats, _⟩ := Open.replan_ok h
  constructor
  · intro q hq hstarted
    rw [hseats]
    have := reseat_old_mem o.profiles plan.seats o.seats q hq
    rw [hr] at this
    rcases this with hleft | ⟨spec, _, hname, hmem⟩
    · exact ⟨q, List.mem_append_right _ (List.mem_filter.mpr ⟨hleft, hstarted⟩), rfl,
        Life.Follows.refl _⟩
    · refine ⟨q.moved spec o.profiles, List.mem_append_left _ hmem, Seat.moved_name .., ?_⟩
      rw [Seat.moved_life_of_started _ _ _ hstarted]
      exact Life.Follows.refl _
  · intro q' hq' p hp
    rw [hseats] at hq'
    rcases List.mem_append.mp hq' with hq | hq
    · have := reseat_new_mem o.profiles plan.seats o.seats q' (by rw [hr]; exact hq)
      rcases this with ⟨spec, _, rfl⟩ | ⟨q, hqold, spec, _, rfl, _⟩
      · simp [Seat.planned, Life.profile?] at hp
      · rcases Seat.moved_profile q spec o.profiles with h1 | h1
        · rw [h1] at hp
          cases hp
        · exact Or.inl ⟨q, hqold, (Seat.moved_name ..).symm, by rw [← h1]; exact hp⟩
    · obtain ⟨hl, _⟩ := List.mem_filter.mp hq
      have hsub := reseat_left_sublist o.profiles plan.seats o.seats
      rw [hr] at hsub
      exact Or.inl ⟨q', hsub.subset hl, rfl, hp⟩

theorem Open.replan_wf {o o' : Open} {plan : Plan} (hw : o.Wf) (h : o.replan plan = .ok o') :
    o'.Wf := by
  obtain ⟨hf, hs, seated, left, hr, ht, hseats, _⟩ := Open.replan_ok h
  obtain ⟨p1, p2, p3⟩ := Plan.fault_none hf
  obtain ⟨w1, _, _⟩ := hw
  have hnames : seated.map (·.name) = plan.seats.map (·.name) := by
    have := reseat_names o.profiles plan.seats o.seats
    rw [hr] at this
    exact this
  have hleft : ∀ q ∈ left, q.name ∉ plan.seats.map (·.name) := by
    have := reseat_left_names o.profiles plan.seats o.seats w1
    rw [hr] at this
    exact this
  have hsub : left.Sublist o.seats := by
    have := reseat_left_sublist o.profiles plan.seats o.seats
    rw [hr] at this
    exact this
  refine ⟨?_, by rw [ht]; exact p1, ?_⟩
  · rw [hseats, List.map_append, List.nodup_append]
    refine ⟨by rw [hnames]; exact p2, ?_, ?_⟩
    · exact (((List.filter_sublist).trans hsub).map _).nodup w1
    · intro a ha b hb
      obtain ⟨q, hq, rfl⟩ := List.mem_map.mp hb
      obtain ⟨hql, _⟩ := List.mem_filter.mp hq
      intro heq
      rw [← hnames] at *
      exact hleft q hql (by rw [← heq]; exact ha)
  · intro q hq
    rw [hseats] at hq
    rw [ht]
    rcases List.mem_append.mp hq with hq | hq
    · have := reseat_new_mem o.profiles plan.seats o.seats q (by rw [hr]; exact hq)
      rcases this with ⟨spec, hspec, rfl⟩ | ⟨_, _, spec, hspec, rfl, _⟩
      · exact p3 spec hspec
      · rw [Seat.moved_thread]
        exact p3 spec hspec
    · obtain ⟨hql, hqs⟩ := List.mem_filter.mp hq
      have hnone : plan.seats.find? (·.name == q.name) = none := by
        rw [List.find?_eq_none]
        intro x hx hxq
        exact hleft q hql (List.mem_map.mpr ⟨x, hx, by simpa using hxq⟩)
      have hany := List.any_eq_false.mp hs q (hsub.subset hql)
      simp only [hnone, hqs] at hany
      simpa using hany

end Tape
