import SwarmTape.Step

namespace Tape

theorem Life.settle_follows (life : Life) : life.Follows (.ended life.settle) := by
  cases life <;> simp [Life.Follows, Life.settle, Life.started, Life.profile?, Ended.run?]

theorem Life.settle_profile (life : Life) :
    (Life.ended life.settle).profile? = none ∨ (Life.ended life.settle).profile? = life.profile? := by
  cases life <;> simp [Life.settle, Life.profile?, Ended.run?]

theorem Open.begin_ok {plan : Plan} {o : Open} (h : Open.begin plan = .ok o) :
    o.seats = plan.seats.map Seat.planned ∧ o.threads = plan.threads ∧ fits o.seats = none ∧
      o.budget = 0 := by
  unfold Open.begin at h
  cases hf : fits (plan.seats.map Seat.planned) with
  | some fault => simp [hf] at h
  | none =>
    simp only [hf, Except.ok.injEq] at h
    subst h
    exact ⟨rfl, rfl, hf, rfl⟩

theorem Open.begin_wf {plan : Plan} {o : Open} (hf : plan.fault = none)
    (h : Open.begin plan = .ok o) : o.Wf := by
  obtain ⟨hs, ht, _⟩ := Open.begin_ok h
  obtain ⟨p1, p2, p3⟩ := Plan.fault_none hf
  refine ⟨?_, by rw [ht]; exact p1, ?_⟩
  · rw [hs]
    simpa [List.map_map, Function.comp_def, Seat.planned_name] using p2
  · intro seat hseat
    rw [hs] at hseat
    obtain ⟨spec, hspec, rfl⟩ := List.mem_map.mp hseat
    rw [ht]
    exact p3 spec hspec

theorem Open.close_wf {o : Open} (hw : o.Wf) : o.close.Wf := by
  obtain ⟨w1, w2, w3⟩ := hw
  refine ⟨?_, w2, ?_⟩
  · simpa [Open.close, List.map_map, Function.comp_def, Seat.settled] using w1
  · intro seat hseat
    obtain ⟨q, hq, rfl⟩ := List.mem_map.mp hseat
    exact w3 q hq

theorem Open.close_keeps (o : Open) : Swarm.Keeps (.opened o) (.closed o.close) := by
  intro n life hmem hs
  obtain ⟨q, hq, rfl, rfl⟩ := Open.mem_entries.mp hmem
  refine ⟨Life.ended q.life.settle, Closed.mem_entries.mpr ⟨q.settled, ?_, rfl, rfl⟩,
    Life.settle_follows _⟩
  exact List.mem_map.mpr ⟨q, hq, rfl⟩

theorem Open.close_grants (o : Open) : Swarm.Grants (fun _ _ => False) (.opened o) (.closed o.close) := by
  intro n life' p hmem hp
  obtain ⟨q', hq', rfl, rfl⟩ := Closed.mem_entries.mp hmem
  obtain ⟨q, hq, rfl⟩ := List.mem_map.mp hq'
  simp only [Seat.settled] at hp ⊢
  rcases Life.settle_profile q.life with h | h
  · rw [h] at hp
    cases hp
  · exact Or.inl ⟨q.life, Open.mem_entries.mpr ⟨q, hq, rfl, rfl⟩, by rw [← h]; exact hp⟩

theorem Swarm.apply_ok {s s' : Swarm} {line : Line} (hw : s.Wf) (h : s.apply line = .ok s') :
    s'.Wf ∧ Swarm.Keeps s s' ∧ Swarm.Grants (lineGrant line) s s' := by
  cases s with
  | closed c => simp [Swarm.apply] at h
  | empty =>
    obtain ⟨actor, event⟩ := line
    unfold Swarm.apply at h
    simp only [] at h
    cases event <;> try (simp at h; done)
    rename_i plan
    by_cases ha : actor = .coordinator
    · simp only [ha, ite_true] at h
      cases hf : plan.fault with
      | some fault => simp [hf] at h
      | none =>
        simp only [hf] at h
        cases hb : Open.begin plan with
        | error why => simp [hb] at h
        | ok o =>
          simp only [hb, Except.ok.injEq] at h
          subst h
          refine ⟨Open.begin_wf hf hb, ?_, ?_⟩
          · intro n life hmem _
            simp [Swarm.entries] at hmem
          · intro n life' p hmem hp
            obtain ⟨q, hq, rfl, rfl⟩ := Open.mem_entries.mp hmem
            rw [(Open.begin_ok hb).1] at hq
            obtain ⟨spec, _, rfl⟩ := List.mem_map.mp hq
            simp [Seat.planned, Life.profile?] at hp
    · simp [ha] at h
  | opened o =>
    obtain ⟨actor, event⟩ := line
    by_cases hc : event = .close
    · subst hc
      unfold Swarm.apply at h
      by_cases ha : actor.leads = true
      · simp only [ha, ite_true, Except.ok.injEq] at h
        subst h
        exact ⟨Open.close_wf hw, Open.close_keeps o,
          (Open.close_grants o).weaken (fun _ _ hf => hf.elim)⟩
      · simp [ha] at h
    · have key : (Swarm.opened o).apply ⟨actor, event⟩ =
          (match o.apply ⟨actor, event⟩ with
            | .ok o' => .ok (.opened o')
            | .error why => .error why) := by
        cases event <;> first | rfl | exact absurd rfl hc
      rw [key] at h
      cases hl : o.apply ⟨actor, event⟩ with
      | error why => simp [hl] at h
      | ok o' =>
        simp only [hl, Except.ok.injEq] at h
        subst h
        obtain ⟨hw', hev⟩ := Open.apply_ok hw hl
        exact ⟨hw', Open.evolves_keeps hev, Open.evolves_grants hev⟩

end Tape
