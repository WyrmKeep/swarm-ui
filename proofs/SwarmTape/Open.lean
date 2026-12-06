import SwarmTape.Seats

namespace Tape

def Open.Wf (o : Open) : Prop :=
  (o.seats.map (·.name)).Nodup ∧ o.threads.Nodup ∧ ∀ seat ∈ o.seats, seat.thread ∈ o.threads

structure Open.Evolves (o o' : Open) (grant : String → String → Prop) : Prop where
  keeps : ∀ q ∈ o.seats, q.life.started = true →
    ∃ q' ∈ o'.seats, q'.name = q.name ∧ q.life.Follows q'.life
  grants : ∀ q' ∈ o'.seats, ∀ p, q'.life.profile? = some p →
    (∃ q ∈ o.seats, q.name = q'.name ∧ q.life.profile? = some p) ∨ grant q'.name p

theorem Open.Evolves.weaken {o o' : Open} {g g' : String → String → Prop}
    (h : o.Evolves o' g) (hg : ∀ n p, g n p → g' n p) : o.Evolves o' g' :=
  ⟨h.keeps, fun q' hq' p hp =>
    match h.grants q' hq' p hp with
    | .inl hl => .inl hl
    | .inr hr => .inr (hg _ _ hr)⟩

theorem find_of_mem_nodup {seats : List Seat} (hn : (seats.map (·.name)).Nodup) {q : Seat}
    (hq : q ∈ seats) : seats.find? (·.name == q.name) = some q := by
  induction seats with
  | nil => cases hq
  | cons a rest ih =>
    simp only [List.map_cons, List.nodup_cons] at hn
    rcases List.mem_cons.mp hq with rfl | hq
    · simp
    · have hne : a.name ≠ q.name := fun heq =>
        hn.1 (List.mem_map.mpr ⟨q, hq, heq.symm⟩)
      have hbeq : (a.name == q.name) = false := by simpa using hne
      simp [hbeq, ih hn.2 hq]

theorem Open.touch_ok {o o' : Open} {name : String} {f : Seat → Except Why Seat}
    (h : o.touch name f = .ok o') :
    ∃ pre seat seat' post, o.seats = pre ++ seat :: post ∧ o'.seats = pre ++ seat' :: post ∧
      o'.threads = o.threads ∧ o'.posts = o.posts ∧ o'.budget = o.budget ∧ seat.name = name ∧
        f seat = .ok seat' := by
  unfold Open.touch at h
  cases hu : updateFirst name f o.seats with
  | error why => simp [hu] at h
  | ok seats =>
    simp only [hu, Except.ok.injEq] at h
    obtain ⟨pre, seat, seat', post, h1, h2, _, h4, h5⟩ := updateFirst_ok hu
    subst h
    exact ⟨pre, seat, seat', post, h1, h2, rfl, rfl, rfl, h4, h5⟩

theorem Open.touch_evolves {o o' : Open} {name : String} {ready : Row → Prop}
    {f : Seat → Except Why Seat} (ht : Seat.Tame ready f) (h : o.touch name f = .ok o') :
    o.Evolves o' (fun _ _ => False) := by
  obtain ⟨pre, seat, seat', post, h1, h2, _, _, _, _, h5⟩ := Open.touch_ok h
  obtain ⟨n1, n2, n3, n4, _⟩ := ht seat seat' h5
  constructor
  · intro q hq hs
    rw [h1] at hq
    rcases List.mem_append.mp hq with hq | hq
    · exact ⟨q, by rw [h2]; exact List.mem_append_left _ hq, rfl, Life.Follows.refl _⟩
    · rcases List.mem_cons.mp hq with rfl | hq
      · exact ⟨seat', by rw [h2]; simp, n1, n3⟩
      · exact ⟨q, by rw [h2]; exact List.mem_append_right _ (List.mem_cons_of_mem _ hq), rfl,
          Life.Follows.refl _⟩
  · intro q' hq' p hp
    rw [h2] at hq'
    rcases List.mem_append.mp hq' with hq | hq
    · exact Or.inl ⟨q', by rw [h1]; exact List.mem_append_left _ hq, rfl, hp⟩
    · rcases List.mem_cons.mp hq with rfl | hq
      · rcases n4 with h4 | h4
        · rw [h4] at hp
          cases hp
        · exact Or.inl ⟨seat, by rw [h1]; simp, n1.symm, by rw [← h4]; exact hp⟩
      · exact Or.inl ⟨q', by rw [h1]; exact List.mem_append_right _ (List.mem_cons_of_mem _ hq),
          rfl, hp⟩

theorem Open.touch_wf {o o' : Open} {name : String} {ready : Row → Prop}
    {f : Seat → Except Why Seat} (ht : Seat.Tame ready f) (hw : o.Wf)
    (h : o.touch name f = .ok o') : o'.Wf := by
  obtain ⟨pre, seat, seat', post, h1, h2, h3, _, _, _, h5⟩ := Open.touch_ok h
  obtain ⟨n1, n2, _, _, _⟩ := ht seat seat' h5
  obtain ⟨w1, w2, w3⟩ := hw
  refine ⟨?_, by rw [h3]; exact w2, ?_⟩
  · have : o'.seats.map (·.name) = o.seats.map (·.name) := by
      rw [h1, h2]
      simp [n1]
    rw [this]
    exact w1
  · intro q hq
    rw [h3]
    rw [h2] at hq
    rcases List.mem_append.mp hq with hq | hq
    · exact w3 q (by rw [h1]; exact List.mem_append_left _ hq)
    · rcases List.mem_cons.mp hq with rfl | hq
      · rw [n2]
        exact w3 seat (by rw [h1]; simp)
      · exact w3 q (by rw [h1]; exact List.mem_append_right _ (List.mem_cons_of_mem _ hq))

theorem Open.map_wf {o o' : Open} (g : Seat → Seat)
    (hg : ∀ seat, (g seat).name = seat.name ∧ (g seat).thread = seat.thread)
    (hs : o'.seats = o.seats.map g) (ht : o'.threads = o.threads) (hw : o.Wf) : o'.Wf := by
  obtain ⟨w1, w2, w3⟩ := hw
  refine ⟨?_, by rw [ht]; exact w2, ?_⟩
  · have : o'.seats.map (·.name) = o.seats.map (·.name) := by
      rw [hs, List.map_map]
      congr 1
      funext seat
      exact (hg seat).1
    rw [this]
    exact w1
  · intro q hq
    rw [hs] at hq
    obtain ⟨r, hr, rfl⟩ := List.mem_map.mp hq
    rw [ht, (hg r).2]
    exact w3 r hr

theorem Open.map_evolves {o o' : Open} (g : Seat → Seat)
    (hg : ∀ seat, (g seat).name = seat.name ∧ (g seat).life = seat.life)
    (hs : o'.seats = o.seats.map g) : o.Evolves o' (fun _ _ => False) := by
  constructor
  · intro q hq _
    refine ⟨g q, by rw [hs]; exact List.mem_map_of_mem hq, (hg q).1, ?_⟩
    rw [(hg q).2]
    exact Life.Follows.refl _
  · intro q' hq' p hp
    rw [hs] at hq'
    obtain ⟨r, hr, rfl⟩ := List.mem_map.mp hq'
    exact Or.inl ⟨r, hr, (hg r).1.symm, by rw [← (hg r).2]; exact hp⟩

theorem Open.offer_ok {o o' : Open} {offer : Offer} (h : o.offer offer = .ok o') :
    ∃ g : Seat → Seat, (∀ seat, (g seat).name = seat.name ∧ (g seat).thread = seat.thread ∧
      (g seat).life = seat.life ∧ (g seat).row = seat.row) ∧ o'.seats = o.seats.map g ∧
        o'.threads = o.threads ∧ o'.budget = o.budget := by
  unfold Open.offer at h
  by_cases hd : duplicateProfile offer.profiles = true
  · simp [hd] at h
  · simp only [hd, Bool.false_eq_true, ite_false] at h
    cases hf : offer.picks.findSome? (o.pickFault offer) with
    | some why => simp [hf] at h
    | none =>
      simp only [hf, Except.ok.injEq] at h
      subst h
      refine ⟨fun seat =>
        match offer.picks.lookup seat.name with
        | some pick => { seat with pick := some pick }
        | none => seat, ?_, rfl, rfl, rfl⟩
      intro seat
      cases hl : offer.picks.lookup seat.name <;> simp [hl, Seat.row]

theorem Open.offer_wf {o o' : Open} {offer : Offer} (hw : o.Wf) (h : o.offer offer = .ok o') :
    o'.Wf := by
  obtain ⟨g, hg, hs, ht, _⟩ := Open.offer_ok h
  exact Open.map_wf g (fun seat => ⟨(hg seat).1, (hg seat).2.1⟩) hs ht hw

theorem Open.offer_evolves {o o' : Open} {offer : Offer} (h : o.offer offer = .ok o') :
    o.Evolves o' (fun _ _ => False) := by
  obtain ⟨g, hg, hs, _⟩ := Open.offer_ok h
  exact Open.map_evolves g (fun seat => ⟨(hg seat).1, (hg seat).2.2.1⟩) hs

theorem lookup_mem {cast : List (String × String)} {name profile : String}
    (h : cast.lookup name = some profile) : (name, profile) ∈ cast := by
  obtain ⟨l₁, l₂, rfl, _⟩ := List.lookup_eq_some_iff.mp h
  simp

theorem Open.confirm_ok {o o' : Open} {cast : List (String × String)} {budget : Option Nat}
    (hw : (o.seats.map (·.name)).Nodup) (h : o.confirm cast budget = .ok o') :
    o'.threads = o.threads ∧
      o'.seats = o.seats.map (fun seat =>
        match cast.lookup seat.name with
        | some profile => { seat with life := .cast profile }
        | none => seat) ∧
      (∀ q ∈ o.seats, q.life.started = true → cast.lookup q.name = none) ∧
      o'.budget = budget.getD o.budget := by
  unfold Open.confirm at h
  by_cases hc : (cast.isEmpty && budget.isNone) = true
  · rw [ite_eq_left hc] at h
    cases h
  · rw [ite_eq_right hc] at h
    cases hf : cast.findSome? o.castFault with
    | some why => simp [hf] at h
    | none =>
      simp only [hf, Except.ok.injEq] at h
      subst h
      refine ⟨rfl, rfl, ?_, rfl⟩
      intro q hq hs
      cases hl : cast.lookup q.name with
      | none => rfl
      | some profile =>
        exfalso
        have hmem := lookup_mem hl
        have hfault := List.findSome?_eq_none_iff.mp hf _ hmem
        simp only [Open.castFault, Open.find, find_of_mem_nodup hw hq, hs] at hfault
        cases hfault

theorem Open.confirm_wf {o o' : Open} {cast : List (String × String)} {budget : Option Nat}
    (hw : o.Wf) (h : o.confirm cast budget = .ok o') : o'.Wf := by
  obtain ⟨ht, hs, _⟩ := Open.confirm_ok hw.1 h
  refine Open.map_wf _ ?_ hs ht hw
  intro seat
  cases cast.lookup seat.name <;> simp

theorem Open.confirm_evolves {o o' : Open} {cast : List (String × String)}
    {budget : Option Nat} (hw : o.Wf) (h : o.confirm cast budget = .ok o') :
    o.Evolves o' (fun name profile => cast.lookup name = some profile) := by
  obtain ⟨_, hs, hstarted, _⟩ := Open.confirm_ok hw.1 h
  constructor
  · intro q hq hq'
    refine ⟨q, ?_, rfl, Life.Follows.refl _⟩
    rw [hs]
    have : (match cast.lookup q.name with
        | some profile => { q with life := Life.cast profile }
        | none => q) = q := by
      rw [hstarted q hq hq']
    rw [← this]
    exact List.mem_map_of_mem hq
  · intro q' hq' p hp
    rw [hs] at hq'
    obtain ⟨r, hr, rfl⟩ := List.mem_map.mp hq'
    cases hl : cast.lookup r.name with
    | none =>
      refine Or.inl ⟨r, hr, rfl, ?_⟩
      simpa [hl] using hp
    | some profile =>
      right
      simp only [hl, Life.profile?, Option.some.injEq] at hp
      rw [hp] at hl
      simpa using hl

end Tape
