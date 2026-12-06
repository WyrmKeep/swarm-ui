import SwarmTape.Model

namespace Tape

theorem threadFault_none {ts before : List String} (h : threadFault before ts = none) :
    ts.Nodup ∧ ∀ x ∈ ts, x ∉ before := by
  induction ts generalizing before with
  | nil => simp
  | cons id rest ih =>
    unfold threadFault at h
    by_cases h1 : (!named id) = true
    · rw [ite_eq_left h1] at h
      cases h
    · rw [ite_eq_right h1] at h
      by_cases h2 : before.contains id = true
      · rw [ite_eq_left h2] at h
        cases h
      · rw [ite_eq_right h2] at h
        obtain ⟨n1, n2⟩ := ih h
        have hid : id ∉ before := by simpa using h2
        refine ⟨?_, ?_⟩
        · rw [List.nodup_cons]
          exact ⟨fun hm => n2 id hm (List.mem_cons_self ..), n1⟩
        · intro x hx hb
          rcases List.mem_cons.mp hx with rfl | hx
          · exact hid hb
          · exact n2 x hx (List.mem_cons_of_mem _ hb)

theorem seatFault_none {threads before : List String} {specs : List SeatSpec}
    (h : seatFault threads before specs = none) :
    (specs.map (·.name)).Nodup ∧ (∀ spec ∈ specs, spec.name ∉ before) ∧
      ∀ spec ∈ specs, spec.thread ∈ threads := by
  induction specs generalizing before with
  | nil => simp
  | cons spec rest ih =>
    unfold seatFault at h
    by_cases h1 : (!named spec.name) = true
    · rw [ite_eq_left h1] at h
      cases h
    · rw [ite_eq_right h1] at h
      by_cases h2 : (spec.name == "user" || spec.name == "coordinator") = true
      · rw [ite_eq_left h2] at h
        cases h
      · rw [ite_eq_right h2] at h
        by_cases h3 : before.contains spec.name = true
        · rw [ite_eq_left h3] at h
          cases h
        · rw [ite_eq_right h3] at h
          by_cases h4 : (!threads.contains spec.thread) = true
          · rw [ite_eq_left h4] at h
            cases h
          · rw [ite_eq_right h4] at h
            by_cases h5 : (!spec.owns.all plain) = true
            · rw [ite_eq_left h5] at h
              cases h
            · rw [ite_eq_right h5] at h
              obtain ⟨n1, n2, n3⟩ := ih h
              have hname : spec.name ∉ before := by simpa using h3
              have hthread : spec.thread ∈ threads := by simpa using h4
              refine ⟨?_, ?_, ?_⟩
              · rw [List.map_cons, List.nodup_cons]
                refine ⟨fun hm => ?_, n1⟩
                obtain ⟨r, hr, hrn⟩ := List.mem_map.mp hm
                exact n2 r hr (by rw [hrn]; exact List.mem_cons_self ..)
              · intro x hx hb
                rcases List.mem_cons.mp hx with rfl | hx
                · exact hname hb
                · exact n2 x hx (List.mem_cons_of_mem _ hb)
              · intro x hx
                rcases List.mem_cons.mp hx with rfl | hx
                · exact hthread
                · exact n3 x hx

theorem Plan.fault_none {plan : Plan} (h : plan.fault = none) :
    plan.threads.Nodup ∧ (plan.seats.map (·.name)).Nodup ∧
      ∀ spec ∈ plan.seats, spec.thread ∈ plan.threads := by
  unfold Plan.fault at h
  by_cases h1 : (!plan.titled) = true
  · simp [h1] at h
  · simp only [h1, Bool.false_eq_true, ite_false] at h
    cases ht : threadFault [] plan.threads with
    | some fault => simp [ht] at h
    | none =>
      simp only [ht] at h
      obtain ⟨n1, n2⟩ := threadFault_none ht
      obtain ⟨m1, m2, m3⟩ := seatFault_none h
      exact ⟨n1, m1, m3⟩

end Tape
