import SwarmTape.Replan

namespace Tape

def Closed.Wf (c : Closed) : Prop :=
  (c.seats.map (·.name)).Nodup ∧ c.threads.Nodup ∧ ∀ seat ∈ c.seats, seat.thread ∈ c.threads

def Swarm.Wf : Swarm → Prop
  | .empty => True
  | .opened o => o.Wf
  | .closed c => c.Wf

def Swarm.entries : Swarm → List (String × Life)
  | .empty => []
  | .opened o => o.seats.map fun seat => (seat.name, seat.life)
  | .closed c => c.seats.map fun seat => (seat.name, Life.ended seat.how)

def Swarm.Keeps (s s' : Swarm) : Prop :=
  ∀ n life, (n, life) ∈ s.entries → life.started = true →
    ∃ life', (n, life') ∈ s'.entries ∧ life.Follows life'

def Swarm.Grants (grant : String → String → Prop) (s s' : Swarm) : Prop :=
  ∀ n life' p, (n, life') ∈ s'.entries → life'.profile? = some p →
    (∃ life, (n, life) ∈ s.entries ∧ life.profile? = some p) ∨ grant n p

def lineGrant (line : Line) (name profile : String) : Prop :=
  line.actor = .user ∧ ∃ cast, line.event = .confirm cast ∧ cast.lookup name = some profile

theorem Open.mem_entries {o : Open} {n : String} {life : Life} :
    (n, life) ∈ (Swarm.opened o).entries ↔ ∃ q ∈ o.seats, q.name = n ∧ q.life = life := by
  simp only [Swarm.entries, List.mem_map, Prod.mk.injEq]

theorem Closed.mem_entries {c : Closed} {n : String} {life : Life} :
    (n, life) ∈ (Swarm.closed c).entries ↔ ∃ q ∈ c.seats, q.name = n ∧ Life.ended q.how = life := by
  simp only [Swarm.entries, List.mem_map, Prod.mk.injEq]

theorem Open.evolves_keeps {o o' : Open} {g : String → String → Prop} (h : o.Evolves o' g) :
    Swarm.Keeps (.opened o) (.opened o') := by
  intro n life hmem hs
  obtain ⟨q, hq, rfl, rfl⟩ := Open.mem_entries.mp hmem
  obtain ⟨q', hq', hn, hf⟩ := h.keeps q hq hs
  exact ⟨q'.life, Open.mem_entries.mpr ⟨q', hq', hn, rfl⟩, hf⟩

theorem Open.evolves_grants {o o' : Open} {g : String → String → Prop} (h : o.Evolves o' g) :
    Swarm.Grants g (.opened o) (.opened o') := by
  intro n life' p hmem hp
  obtain ⟨q', hq', rfl, rfl⟩ := Open.mem_entries.mp hmem
  rcases h.grants q' hq' p hp with ⟨q, hq, hn, hp'⟩ | hg
  · exact Or.inl ⟨q.life, Open.mem_entries.mpr ⟨q, hq, hn, rfl⟩, hp'⟩
  · exact Or.inr hg

theorem Open.Evolves.of_seats_eq {o o' o'' : Open} {g : String → String → Prop}
    (h : o.Evolves o'' g) (hs : o'.seats = o''.seats) : o.Evolves o' g :=
  ⟨fun q hq hq' => by rw [hs]; exact h.keeps q hq hq',
    fun q' hq' p hp => h.grants q' (by rw [← hs]; exact hq') p hp⟩

theorem Swarm.Grants.weaken {g g' : String → String → Prop} {s s' : Swarm}
    (h : Swarm.Grants g s s') (hg : ∀ n p, g n p → g' n p) : Swarm.Grants g' s s' :=
  fun n life' p hmem hp =>
    match h n life' p hmem hp with
    | .inl hl => .inl hl
    | .inr hr => .inr (hg _ _ hr)

theorem Open.evolves_of_seats {o o' : Open} (g : String → String → Prop) (h : o'.seats = o.seats) :
    o.Evolves o' g := by
  constructor
  · intro q hq _
    exact ⟨q, by rw [h]; exact hq, rfl, Life.Follows.refl _⟩
  · intro q' hq' p hp
    exact Or.inl ⟨q', by rw [h] at hq'; exact hq', rfl, hp⟩

theorem Open.wf_of_seats {o o' : Open} (hs : o'.seats = o.seats) (ht : o'.threads = o.threads)
    (hw : o.Wf) : o'.Wf := by
  obtain ⟨w1, w2, w3⟩ := hw
  exact ⟨by rw [hs]; exact w1, by rw [ht]; exact w2, by rw [hs, ht]; exact w3⟩

theorem Open.post_ok {o o' : Open} {sender receiver : Actor} (hw : o.Wf)
    (h : o.post sender receiver = .ok o') :
    o'.Wf ∧ o.Evolves o' (fun _ _ => False) := by
  unfold Open.post at h
  by_cases hr : o.reaches receiver = true
  · simp only [hr, ite_true] at h
    cases sender with
    | user =>
      cases h
      exact ⟨Open.wf_of_seats rfl rfl hw, Open.evolves_of_seats _ rfl⟩
    | coordinator =>
      cases h
      exact ⟨Open.wf_of_seats rfl rfl hw, Open.evolves_of_seats _ rfl⟩
    | seat name =>
      cases ht : o.touch name Seat.spoke with
      | error why => simp [ht] at h
      | ok o'' =>
        simp only [ht, Except.ok.injEq] at h
        subst h
        have hwf := Open.touch_wf Seat.spoke_tame hw ht
        exact ⟨Open.wf_of_seats rfl rfl hwf,
          (Open.touch_evolves Seat.spoke_tame ht).of_seats_eq rfl⟩
  · simp only [hr] at h
    cases h

theorem Open.apply_ok {o o' : Open} {line : Line} (hw : o.Wf) (h : o.apply line = .ok o') :
    o'.Wf ∧ o.Evolves o' (lineGrant line) := by
  obtain ⟨actor, event⟩ := line
  unfold Open.apply at h
  simp only [] at h
  split at h
  · exact ⟨Open.replan_wf hw h, (Open.replan_evolves h).weaken (fun _ _ hf => hf.elim)⟩
  · exact ⟨Open.offer_wf hw h, (Open.offer_evolves h).weaken (fun _ _ hf => hf.elim)⟩
  · exact ⟨Open.confirm_wf hw h, (Open.confirm_evolves hw h).weaken
      (fun _ _ hg => ⟨rfl, _, rfl, hg⟩)⟩
  · exact ⟨Open.touch_wf (Seat.spawned_tame _) hw h,
      (Open.touch_evolves (Seat.spawned_tame _) h).weaken (fun _ _ hf => hf.elim)⟩
  · exact ⟨Open.touch_wf Seat.woke_tame hw h,
      (Open.touch_evolves Seat.woke_tame h).weaken (fun _ _ hf => hf.elim)⟩
  · exact ⟨(Open.post_ok hw h).1, (Open.post_ok hw h).2.weaken (fun _ _ hf => hf.elim)⟩
  · exact ⟨Open.touch_wf (Seat.finished_tame _ fun _ => rfl) hw h,
      (Open.touch_evolves (Seat.finished_tame _ fun _ => rfl) h).weaken
        (fun _ _ hf => hf.elim)⟩
  · exact ⟨Open.touch_wf (Seat.finished_tame _ fun _ => rfl) hw h,
      (Open.touch_evolves (Seat.finished_tame _ fun _ => rfl) h).weaken
        (fun _ _ hf => hf.elim)⟩
  · exact ⟨Open.touch_wf Seat.cancelled_tame hw h,
      (Open.touch_evolves Seat.cancelled_tame h).weaken (fun _ _ hf => hf.elim)⟩
  · exact ⟨Open.touch_wf Seat.cancelled_tame hw h,
      (Open.touch_evolves Seat.cancelled_tame h).weaken (fun _ _ hf => hf.elim)⟩
  · cases h

end Tape
