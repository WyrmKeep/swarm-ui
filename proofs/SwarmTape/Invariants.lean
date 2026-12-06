import SwarmTape.Homes
import SwarmTape.Stage
import SwarmTape.Rows

namespace Tape

def Open.rows (o : Open) : List Row :=
  o.seats.map Seat.row

def Closed.rows (c : Closed) : List Row :=
  c.seats.map Settled.row

def Swarm.rows : Swarm → List Row
  | .empty => []
  | .opened o => o.rows
  | .closed c => c.rows

theorem Rows.corr_of_kin {ready : Row → Prop} {rows rows' : List Row}
    (hk : ∀ q' ∈ rows', ∃ q ∈ rows, Row.Kin ready q q')
    (hk' : ∀ q ∈ rows, ∃ q' ∈ rows', Row.Kin ready q q') : Rows.Corr ready rows rows' := by
  refine ⟨fun q' hq' => Or.inl (hk q' hq'), ?_⟩
  intro d hd hdone
  obtain ⟨d', hd', k⟩ := hk' d hd
  obtain ⟨run, c, hl⟩ := Life.isDone_ended hdone
  exact ⟨d', hd', k.name, Life.isDone_of_eq (k.final _ hl)⟩

theorem Rows.sound_of_kin {ready : Row → Prop} {rows rows' : List Row} (hs : Rows.Sound rows)
    (hk : ∀ q' ∈ rows', ∃ q ∈ rows, Row.Kin ready q q')
    (hk' : ∀ q ∈ rows, ∃ q' ∈ rows', Row.Kin ready q q')
    (hr : ∀ q ∈ rows, ready q → ∀ n ∈ q.after, ∃ d ∈ rows, d.name = n ∧ d.life.isDone = true) :
    Rows.Sound rows' :=
  ⟨Rows.apart_of_kin hs.apart hk,
    Rows.waited_of_corr hs.waited (Rows.corr_of_kin hk hk') hr,
    Rows.proved_of_corr hs.proved (Rows.corr_of_kin hk hk')⟩

theorem Open.touch_kin {o o' : Open} {name : String} {ready : Row → Prop}
    {f : Seat → Except Why Seat} (ht : Seat.Tame ready f) (h : o.touch name f = .ok o') :
    (∀ q' ∈ o'.rows, ∃ q ∈ o.rows, Row.Kin ready q q') ∧
      (∀ q ∈ o.rows, ∃ q' ∈ o'.rows, Row.Kin ready q q') := by
  obtain ⟨pre, seat, seat', post, h1, h2, _, _, _, _, h5⟩ := Open.touch_ok h
  obtain ⟨_, _, _, _, kin⟩ := ht seat seat' h5
  have hrows : o.rows = pre.map Seat.row ++ seat.row :: post.map Seat.row := by
    simp [Open.rows, h1]
  have hrows' : o'.rows = pre.map Seat.row ++ seat'.row :: post.map Seat.row := by
    simp [Open.rows, h2]
  rw [hrows, hrows']
  refine ⟨?_, ?_⟩
  · intro q' hq'
    rcases List.mem_append.mp hq' with hq | hq
    · exact ⟨q', List.mem_append_left _ hq, Row.Kin.refl _ _⟩
    · rcases List.mem_cons.mp hq with rfl | hq
      · exact ⟨seat.row, by simp, kin⟩
      · exact ⟨q', List.mem_append_right _ (List.mem_cons_of_mem _ hq), Row.Kin.refl _ _⟩
  · intro q hq
    rcases List.mem_append.mp hq with hq | hq
    · exact ⟨q, List.mem_append_left _ hq, Row.Kin.refl _ _⟩
    · rcases List.mem_cons.mp hq with rfl | hq
      · exact ⟨seat'.row, by simp, kin⟩
      · exact ⟨q, List.mem_append_right _ (List.mem_cons_of_mem _ hq), Row.Kin.refl _ _⟩

theorem Open.finished_row {o : Open} {n : String} (h : o.finished n = true) :
    ∃ d ∈ o.rows, d.name = n ∧ d.life.isDone = true := by
  unfold Open.finished Open.find at h
  cases hf : o.seats.find? (·.name == n) with
  | none => simp [hf] at h
  | some seat =>
    simp only [hf] at h
    have hn := List.find?_some hf
    exact ⟨seat.row, List.mem_map_of_mem (List.mem_of_find?_eq_some hf),
      by simpa [Seat.row] using hn, h⟩

theorem Open.touch_sound {o o' : Open} {name : String} {ready : Row → Prop}
    {f : Seat → Except Why Seat} (hs : Rows.Sound o.rows) (ht : Seat.Tame ready f)
    (hr : ∀ q ∈ o.rows, ready q → ∀ n ∈ q.after, ∃ d ∈ o.rows, d.name = n ∧ d.life.isDone = true)
    (h : o.touch name f = .ok o') : Rows.Sound o'.rows :=
  Rows.sound_of_kin hs (Open.touch_kin ht h).1 (Open.touch_kin ht h).2 hr

theorem Seat.moved_started {seat : Seat} (spec : SeatSpec) (profiles : List Profile)
    (h : seat.life.started = true) : seat.moved spec profiles = { seat with thread := spec.thread } := by
  unfold Seat.moved
  simp [h]

theorem Seat.moved_unstarted {seat : Seat} (spec : SeatSpec) (profiles : List Profile)
    (h : seat.life.started = false) : (seat.moved spec profiles).life.started = false := by
  unfold Seat.moved
  simp only [h, Bool.false_eq_true, ite_false]
  cases hl : seat.life with
  | planned => rfl
  | cast profile =>
    simp only []
    split <;> rfl
  | spawning run => simp [hl, Life.started] at h
  | active run => simp [hl, Life.started] at h
  | ended how => simp [hl, Life.started] at h

theorem Life.started_of_isDone {life : Life} (h : life.isDone = true) : life.started = true := by
  obtain ⟨run, c, rfl⟩ := Life.isDone_ended h
  rfl

theorem Open.replan_sound {o o' : Open} {plan : Plan} (hs : Rows.Sound o.rows)
    (h : o.replan plan = .ok o') : Rows.Sound o'.rows := by
  obtain ⟨_, _, seated, left, hr, _, hseats, hfit, _⟩ := Open.replan_ok h
  have hleft : left.Sublist o.seats := by
    have := reseat_left_sublist o.profiles plan.seats o.seats
    rw [hr] at this
    exact this
  have hcorr : Rows.Corr (fun _ => False) o.rows o'.rows := by
    constructor
    · intro q' hq'
      obtain ⟨t, ht, rfl⟩ := List.mem_map.mp hq'
      rw [hseats] at ht
      rcases List.mem_append.mp ht with ht | ht
      · rcases reseat_new_mem o.profiles plan.seats o.seats t (by rw [hr]; exact ht) with
          ⟨spec, _, rfl⟩ | ⟨q, hq, spec, _, rfl, _⟩
        · exact Or.inr rfl
        · by_cases hst : q.life.started = true
          · left
            rw [Seat.moved_started spec o.profiles hst]
            exact ⟨q.row, List.mem_map_of_mem hq, Row.Kin.refl _ _⟩
          · right
            exact Seat.moved_unstarted spec o.profiles (by simpa using hst)
      · obtain ⟨hl, _⟩ := List.mem_filter.mp ht
        exact Or.inl ⟨t.row, List.mem_map_of_mem (hleft.subset hl), Row.Kin.refl _ _⟩
    · intro d hd hdone
      obtain ⟨q, hq, rfl⟩ := List.mem_map.mp hd
      have hst : q.life.started = true := Life.started_of_isDone hdone
      rcases reseat_old_mem o.profiles plan.seats o.seats q hq with hl | ⟨spec, _, hname, hmem⟩
      · rw [hr] at hl
        refine ⟨q.row, List.mem_map_of_mem ?_, rfl, hdone⟩
        rw [hseats]
        exact List.mem_append_right _ (List.mem_filter.mpr ⟨hl, hst⟩)
      · rw [hr] at hmem
        refine ⟨(q.moved spec o.profiles).row, List.mem_map_of_mem ?_,
          (Seat.moved_name ..), ?_⟩
        · rw [hseats]
          exact List.mem_append_left _ hmem
        · simpa [Seat.row, Seat.moved_life_of_started _ _ _ hst] using hdone
  exact ⟨by simpa [Open.rows] using fits_apart hfit,
    Rows.waited_of_corr hs.waited hcorr (fun _ _ hready => hready.elim),
    Rows.proved_of_corr hs.proved hcorr⟩

theorem Open.offer_sound {o o' : Open} {offer : Offer} (hs : Rows.Sound o.rows)
    (h : o.offer offer = .ok o') : Rows.Sound o'.rows := by
  obtain ⟨g, hg, hseats, _⟩ := Open.offer_ok h
  have hrows : o'.rows = o.rows := by
    simp only [Open.rows, hseats, List.map_map]
    congr 1
    funext seat
    exact (hg seat).2.2.2
  rw [hrows]
  exact hs

theorem Life.started_of_ended {life : Life} {how : Ended} (h : life = .ended how) :
    life.started = true := by
  rw [h]
  rfl

theorem Open.confirm_sound {o o' : Open} {cast : List (String × String)} {budget : Option Nat}
    (hw : o.Wf) (hs : Rows.Sound o.rows) (h : o.confirm cast budget = .ok o') :
    Rows.Sound o'.rows := by
  obtain ⟨_, hseats, hstarted, _⟩ := Open.confirm_ok hw.1 h
  have kin : ∀ t ∈ o.seats, Row.Kin (fun _ => False) t.row
      (match cast.lookup t.name with
        | some profile => { t with life := .cast profile }
        | none => t).row := by
    intro t ht
    cases hl : cast.lookup t.name with
    | none => exact Row.Kin.refl _ _
    | some profile =>
      have hu : t.life.started = false := by
        cases hst : t.life.started
        · rfl
        · rw [hstarted t ht hst] at hl
          cases hl
      refine ⟨rfl, rfl, rfl, rfl, ?_, ?_, ?_⟩
      · intro how hhow
        have hhow' : t.life = Life.ended how := hhow
        rw [Life.started_of_ended hhow'] at hu
        cases hu
      · intro hrun
        simp [Seat.row, Life.run?] at hrun
      · intro run c hlife
        simp [Seat.row] at hlife
  refine Rows.sound_of_kin (ready := fun _ => False) hs ?_ ?_ (fun _ _ hr => hr.elim)
  · intro q' hq'
    simp only [Open.rows, hseats, List.map_map, List.mem_map, Function.comp_apply] at hq'
    obtain ⟨t, ht, rfl⟩ := hq'
    exact ⟨t.row, List.mem_map_of_mem ht, kin t ht⟩
  · intro q hq
    obtain ⟨t, ht, rfl⟩ := List.mem_map.mp hq
    refine ⟨_, ?_, kin t ht⟩
    simp only [Open.rows, hseats, List.map_map]
    exact List.mem_map_of_mem ht

theorem Life.run_settle (life : Life) : (Life.ended life.settle).run?.isSome = life.run?.isSome := by
  cases life <;> simp [Life.settle, Life.run?, Ended.run?]

theorem Open.close_sound {o : Open} (hs : Rows.Sound o.rows) : Rows.Sound o.close.rows := by
  have kin : ∀ t : Seat, Row.Kin (fun _ => False) t.row t.settled.row := by
    intro t
    refine ⟨rfl, rfl, rfl, rfl, ?_, ?_, ?_⟩
    · intro how hhow
      simp only [Seat.row] at hhow
      simp only [Seat.settled, Settled.row, hhow, Life.settle]
    · intro hrun
      left
      simpa [Seat.row, Settled.row, Seat.settled, Life.run_settle] using hrun
    · intro run c hlife
      simp only [Seat.row, Settled.row, Seat.settled] at hlife ⊢
      cases hl : t.life with
      | ended how =>
        left
        simp [Life.settle]
      | planned => simp [hl, Life.settle] at hlife
      | cast _ => simp [hl, Life.settle] at hlife
      | spawning _ => simp [hl, Life.settle] at hlife
      | active _ => simp [hl, Life.settle] at hlife
  refine Rows.sound_of_kin (ready := fun _ => False) hs ?_ ?_ (fun _ _ hr => hr.elim)
  · intro q' hq'
    obtain ⟨t', ht', rfl⟩ := List.mem_map.mp hq'
    obtain ⟨t, ht, rfl⟩ := List.mem_map.mp ht'
    exact ⟨t.row, List.mem_map_of_mem ht, kin t⟩
  · intro q hq
    obtain ⟨t, ht, rfl⟩ := List.mem_map.mp hq
    exact ⟨t.settled.row, List.mem_map_of_mem (List.mem_map_of_mem ht), kin t⟩

theorem Open.post_sound {o o' : Open} {sender receiver : Actor} (hs : Rows.Sound o.rows)
    (h : o.post sender receiver = .ok o') : Rows.Sound o'.rows := by
  unfold Open.post at h
  by_cases hr : o.reaches receiver = true
  · simp only [hr, ite_true] at h
    cases sender with
    | user =>
      cases h
      exact hs
    | coordinator =>
      cases h
      exact hs
    | seat name =>
      cases ht : o.touch name Seat.spoke with
      | error why => simp [ht] at h
      | ok o'' =>
        simp only [ht, Except.ok.injEq] at h
        subst h
        have key := Open.touch_sound hs (Seat.spoke_tame fun _ => False) (fun _ _ hr => hr.elim) ht
        exact key
  · simp only [hr] at h
    cases h

theorem Open.decide_sound {o o' : Open} {sender : Actor} {key : String} {said : Bool}
    (hs : Rows.Sound o.rows) (h : o.decide sender key said = .ok o') : Rows.Sound o'.rows := by
  unfold Open.decide at h
  by_cases hk : (!named key) = true
  · rw [ite_eq_left hk] at h
    cases h
  · rw [ite_eq_right hk] at h
    by_cases hd : (!said) = true
    · rw [ite_eq_left hd] at h
      cases h
    · rw [ite_eq_right hd] at h
      cases sender with
      | user =>
        cases h
        exact hs
      | coordinator =>
        cases h
        exact hs
      | seat name =>
        cases ht : o.touch name Seat.woke with
        | error why => simp [ht] at h
        | ok o'' =>
          simp only [ht, Except.ok.injEq] at h
          subst h
          have key :=
            Open.touch_sound hs (Seat.woke_tame fun _ => False) (fun _ _ hr => hr.elim) ht
          exact key

theorem Open.apply_sound {o o' : Open} {line : Line} (hw : o.Wf) (hs : Rows.Sound o.rows)
    (h : o.apply line = .ok o') : Rows.Sound o'.rows := by
  obtain ⟨actor, event⟩ := line
  unfold Open.apply at h
  simp only [] at h
  split at h
  · exact Open.replan_sound hs h
  · exact Open.offer_sound hs h
  · exact Open.confirm_sound hw hs h
  · refine Open.touch_sound hs (Seat.spawned_tame _ o.finished o.broke) ?_ h
    intro q _ hready n hn
    exact Open.finished_row (List.all_eq_true.mp hready n hn)
  · exact Open.touch_sound hs (Seat.noted_tame (fun _ => False) _) (fun _ _ hr => hr.elim) h
  · cases h
    exact hs
  · exact Open.post_sound hs h
  · exact Open.decide_sound hs h
  · exact Open.touch_sound hs (Seat.concluded_tame (fun _ => False) _ _) (fun _ _ hr => hr.elim) h
  · exact Open.touch_sound hs (Seat.failed_tame (fun _ => False) _) (fun _ _ hr => hr.elim) h
  · exact Open.touch_sound hs (Seat.cancelled_tame (fun _ => False)) (fun _ _ hr => hr.elim) h
  · exact Open.touch_sound hs (Seat.cancelled_tame (fun _ => False)) (fun _ _ hr => hr.elim) h
  · cases h

theorem Swarm.apply_sound {s s' : Swarm} {line : Line} (hw : s.Wf) (hs : Rows.Sound s.rows)
    (h : s.apply line = .ok s') : Rows.Sound s'.rows := by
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
          obtain ⟨hseats, _, hfit, _⟩ := Open.begin_ok hb
          refine ⟨fits_apart hfit, ?_, ?_⟩
          · intro r hr hrun
            obtain ⟨t, ht, rfl⟩ := List.mem_map.mp hr
            rw [hseats] at ht
            obtain ⟨spec, _, rfl⟩ := List.mem_map.mp ht
            simp [Seat.row, Seat.planned, Life.run?] at hrun
          · intro r hr _ run c hlife
            obtain ⟨t, ht, rfl⟩ := List.mem_map.mp hr
            rw [hseats] at ht
            obtain ⟨spec, _, rfl⟩ := List.mem_map.mp ht
            simp [Seat.row, Seat.planned] at hlife
    · simp [ha] at h
  | opened o =>
    obtain ⟨actor, event⟩ := line
    by_cases hc : event = .close
    · subst hc
      unfold Swarm.apply at h
      by_cases ha : actor.leads = true
      · simp only [ha, ite_true, Except.ok.injEq] at h
        subst h
        exact Open.close_sound hs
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
        exact Open.apply_sound hw hs hl

theorem sound_fold (tape : List Line) : Rows.Sound (fold tape).rows := by
  induction tape using tape_induction with
  | nil =>
    refine ⟨?_, ?_, ?_⟩ <;> intro x hx <;> cases hx
  | snoc xs line ih =>
    rw [fold_snoc]
    cases hl : (fold xs).apply line with
    | error why =>
      rw [Swarm.step_of_error hl]
      exact ih
    | ok s' =>
      rw [Swarm.step_of_ok hl]
      exact Swarm.apply_sound (homes xs) ih hl

theorem Swarm.rows_names_nodup {s : Swarm} (hw : s.Wf) : (s.rows.map (·.name)).Nodup := by
  cases s with
  | empty => simp [Swarm.rows]
  | opened o =>
    simpa [Swarm.rows, Open.rows, List.map_map, Function.comp_def, Seat.row] using hw.1
  | closed c =>
    simpa [Swarm.rows, Closed.rows, List.map_map, Function.comp_def, Settled.row] using hw.1

theorem Life.live_not_ended {life : Life} (h : life.live = true) : life.isEnded = false := by
  cases life <;> simp_all [Life.live, Life.isEnded]

theorem Life.live_run {life : Life} (h : life.live = true) : life.run?.isSome = true := by
  cases life <;> simp_all [Life.live, Life.run?]

theorem Life.live_not_done {life : Life} (h : life.live = true) : life.isDone = false := by
  cases life <;> simp_all [Life.live, Life.isDone]

theorem waited (tape : List Line) :
    ∀ r ∈ (fold tape).rows, ∀ run, r.life.run? = some run → ∀ n ∈ r.after,
      ∃ d ∈ (fold tape).rows, d.name = n ∧ d.life.isDone = true := by
  intro r hr run hrun
  exact (sound_fold tape).waited r hr (by simp [hrun])

theorem apart (tape : List Line) :
    ∀ x ∈ (fold tape).rows, ∀ y ∈ (fold tape).rows, x.name ≠ y.name → x.life.live = true →
      y.life.live = true → x.collides y = false := by
  intro x hx y hy hne hxl hyl
  cases hcol : x.collides y
  · rfl
  have hnodup := Swarm.rows_names_nodup (homes tape)
  have hsound := sound_fold tape
  have excluded : ∀ {a b : Row}, a ∈ (fold tape).rows → b ∈ (fold tape).rows →
      a.life.live = true → b.life.live = true → a.follows b = true → False := by
    intro a b ha hb hal hbl hf
    have hmem : b.name ∈ a.after := by simpa [Row.follows] using hf
    obtain ⟨d, hd, hdn, hdd⟩ :=
      hsound.waited a ha (Life.live_run hal) b.name hmem
    have hdb : d = b := eq_of_nodup_map (·.name) hnodup hd hb hdn
    rw [hdb, Life.live_not_done hbl] at hdd
    cases hdd
  rcases hsound.apart x hx y hy hne (Life.live_not_ended hxl) (Life.live_not_ended hyl)
    hcol with h | h
  · exact (excluded hx hy hxl hyl h).elim
  · exact (excluded hy hx hyl hxl h).elim

theorem proved (tape : List Line) :
    ∀ r ∈ (fold tape).rows, r.check = true → ∀ run c, r.life = .ended (.done run c) → c = true :=
  (sound_fold tape).proved

def Swarm.budget : Swarm → Nat
  | .empty => 0
  | .opened o => o.budget
  | .closed c => c.budget

def Swarm.broke : Swarm → Bool
  | .opened o => o.broke
  | _ => false

theorem Seat.spawned_not_broke {profile : String} {finished : String → Bool} {broke : Bool}
    {seat seat' : Seat} (h : Seat.spawned profile finished broke seat = .ok seat') :
    broke = false := by
  unfold Seat.spawned at h
  cases hl : seat.life <;> simp only [hl] at h <;> try cases h
  rename_i cast
  cases broke
  · rfl
  · by_cases hc : cast = profile <;> by_cases hw : seat.after.all finished = true <;>
      simp [hc, hw] at h

theorem Open.post_budget {o o' : Open} {sender receiver : Actor}
    (h : o.post sender receiver = .ok o') : o'.budget = o.budget := by
  unfold Open.post at h
  by_cases hr : o.reaches receiver = true
  · simp only [hr, ite_true] at h
    cases sender with
    | user =>
      cases h
      rfl
    | coordinator =>
      cases h
      rfl
    | seat name =>
      cases ht : o.touch name Seat.spoke with
      | error why => simp [ht] at h
      | ok o'' =>
        simp only [ht, Except.ok.injEq] at h
        subst h
        obtain ⟨_, _, _, _, _, _, _, _, hb, _⟩ := Open.touch_ok ht
        exact hb
  · simp only [hr] at h
    cases h

theorem Open.decide_budget {o o' : Open} {sender : Actor} {key : String} {said : Bool}
    (h : o.decide sender key said = .ok o') : o'.budget = o.budget := by
  unfold Open.decide at h
  by_cases hk : (!named key) = true
  · rw [ite_eq_left hk] at h
    cases h
  · rw [ite_eq_right hk] at h
    by_cases hd : (!said) = true
    · rw [ite_eq_left hd] at h
      cases h
    · rw [ite_eq_right hd] at h
      cases sender with
      | user =>
        cases h
        rfl
      | coordinator =>
        cases h
        rfl
      | seat name =>
        cases ht : o.touch name Seat.woke with
        | error why => simp [ht] at h
        | ok o'' =>
          simp only [ht, Except.ok.injEq] at h
          subst h
          obtain ⟨_, _, _, _, _, _, _, _, hb, _⟩ := Open.touch_ok ht
          exact hb

theorem Open.confirm_budget {o o' : Open} {cast : List (String × String)} {budget : Option Nat}
    (h : o.confirm cast budget = .ok o') : o'.budget = budget.getD o.budget := by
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
      rfl

theorem Open.apply_budget {o o' : Open} {line : Line} (h : o.apply line = .ok o') :
    o'.budget = o.budget ∨
      (line.actor = .user ∧ ∃ cast budget, line.event = .confirm cast (some budget)) := by
  obtain ⟨actor, event⟩ := line
  unfold Open.apply at h
  simp only [] at h
  split at h
  · obtain ⟨_, _, _, _, _, _, _, _, hb⟩ := Open.replan_ok h
    exact Or.inl hb
  · obtain ⟨_, _, _, _, hb⟩ := Open.offer_ok h
    exact Or.inl hb
  · rename_i cast budget
    have hb := Open.confirm_budget h
    cases budget with
    | none => exact Or.inl hb
    | some b => exact Or.inr ⟨rfl, cast, b, rfl⟩
  · obtain ⟨_, _, _, _, _, _, _, _, hb, _⟩ := Open.touch_ok h
    exact Or.inl hb
  · obtain ⟨_, _, _, _, _, _, _, _, hb, _⟩ := Open.touch_ok h
    exact Or.inl hb
  · cases h
    exact Or.inl rfl
  · exact Or.inl (Open.post_budget h)
  · exact Or.inl (Open.decide_budget h)
  · obtain ⟨_, _, _, _, _, _, _, _, hb, _⟩ := Open.touch_ok h
    exact Or.inl hb
  · obtain ⟨_, _, _, _, _, _, _, _, hb, _⟩ := Open.touch_ok h
    exact Or.inl hb
  · obtain ⟨_, _, _, _, _, _, _, _, hb, _⟩ := Open.touch_ok h
    exact Or.inl hb
  · obtain ⟨_, _, _, _, _, _, _, _, hb, _⟩ := Open.touch_ok h
    exact Or.inl hb
  · cases h

theorem Open.apply_spawn {o o' : Open} {actor : Actor} {seat profile : String}
    (h : o.apply ⟨actor, .spawn seat profile⟩ = .ok o') : o.broke = false := by
  cases actor with
  | coordinator =>
    simp only [Open.apply] at h
    obtain ⟨_, _, _, _, _, _, _, _, _, _, hf⟩ := Open.touch_ok h
    exact Seat.spawned_not_broke hf
  | user => simp [Open.apply] at h
  | seat name => simp [Open.apply] at h

theorem Swarm.apply_budget {s s' : Swarm} {line : Line} (h : s.apply line = .ok s') :
    s'.budget = s.budget ∨
      (line.actor = .user ∧ ∃ cast budget, line.event = .confirm cast (some budget)) := by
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
          exact Or.inl (Open.begin_ok hb).2.2.2
    · simp [ha] at h
  | opened o =>
    obtain ⟨actor, event⟩ := line
    by_cases hc : event = .close
    · subst hc
      unfold Swarm.apply at h
      by_cases ha : actor.leads = true
      · simp only [ha, ite_true, Except.ok.injEq] at h
        subst h
        exact Or.inl rfl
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
        exact Open.apply_budget hl

theorem Swarm.apply_spawn {s s' : Swarm} {actor : Actor} {seat profile : String}
    (h : s.apply ⟨actor, .spawn seat profile⟩ = .ok s') : s.broke = false := by
  cases s with
  | closed c => simp [Swarm.apply] at h
  | empty => simp [Swarm.apply] at h
  | opened o =>
    have key : (Swarm.opened o).apply ⟨actor, .spawn seat profile⟩ =
        (match o.apply ⟨actor, .spawn seat profile⟩ with
          | .ok o' => .ok (.opened o')
          | .error why => .error why) := rfl
    rw [key] at h
    cases hl : o.apply ⟨actor, .spawn seat profile⟩ with
    | error why => simp [hl] at h
    | ok o' => exact Open.apply_spawn hl

theorem budget_gate (tape : List Line) (line : Line) (s : Swarm)
    (h : (fold tape).apply line = .ok s) :
    (∀ seat profile, line.event = .spawn seat profile → (fold tape).broke = false) ∧
      ((fold tape).budget ≠ s.budget →
        line.actor = .user ∧ ∃ cast budget, line.event = .confirm cast (some budget)) := by
  obtain ⟨actor, event⟩ := line
  refine ⟨?_, ?_⟩
  · intro seat profile he
    simp only [] at he
    subst he
    exact Swarm.apply_spawn h
  · intro hne
    rcases Swarm.apply_budget h with hb | hc
    · exact absurd hb.symm hne
    · exact hc

end Tape
