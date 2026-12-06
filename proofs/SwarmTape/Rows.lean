import SwarmTape.Model

namespace Tape

structure Row where
  name : String
  after : List String
  owns : List String
  check : Bool
  life : Life

def Seat.row (seat : Seat) : Row :=
  { name := seat.name, after := seat.after, owns := seat.owns, check := seat.check,
    life := seat.life }

def Settled.row (seat : Settled) : Row :=
  { name := seat.name, after := seat.after, owns := seat.owns, check := seat.check,
    life := .ended seat.how }

def Row.collides (row other : Row) : Bool :=
  collide row.owns other.owns

def Row.follows (row other : Row) : Bool :=
  row.after.contains other.name

def Rows.Apart (rows : List Row) : Prop :=
  ∀ x ∈ rows, ∀ y ∈ rows, x.name ≠ y.name → x.life.isEnded = false → y.life.isEnded = false →
    x.collides y = true → x.follows y = true ∨ y.follows x = true

def Rows.Waited (rows : List Row) : Prop :=
  ∀ r ∈ rows, r.life.run?.isSome = true → ∀ n ∈ r.after,
    ∃ d ∈ rows, d.name = n ∧ d.life.isDone = true

def Rows.Proved (rows : List Row) : Prop :=
  ∀ r ∈ rows, r.check = true → ∀ run c, r.life = .ended (.done run c) → c = true

structure Rows.Sound (rows : List Row) : Prop where
  apart : Rows.Apart rows
  waited : Rows.Waited rows
  proved : Rows.Proved rows

structure Row.Kin (ready : Row → Prop) (row row' : Row) : Prop where
  name : row'.name = row.name
  after : row'.after = row.after
  owns : row'.owns = row.owns
  check : row'.check = row.check
  final : ∀ how, row.life = .ended how → row'.life = .ended how
  gain : row'.life.run?.isSome = true → row.life.run?.isSome = true ∨ ready row
  proved : ∀ run c, row'.life = .ended (.done run c) →
    row.life = row'.life ∨ (row.check = true → c = true)

structure Rows.Corr (ready : Row → Prop) (rows rows' : List Row) : Prop where
  kin : ∀ q' ∈ rows', (∃ q ∈ rows, Row.Kin ready q q') ∨ q'.life.started = false
  keep : ∀ d ∈ rows, d.life.isDone = true →
    ∃ d' ∈ rows', d'.name = d.name ∧ d'.life.isDone = true

theorem Row.Kin.refl (ready : Row → Prop) (row : Row) : Row.Kin ready row row :=
  ⟨rfl, rfl, rfl, rfl, fun _ h => h, fun h => Or.inl h, fun _ _ _ => Or.inl rfl⟩

theorem Life.started_of_run {life : Life} (h : life.run?.isSome = true) : life.started = true := by
  cases life with
  | planned => simp [Life.run?] at h
  | cast _ => simp [Life.run?] at h
  | spawning _ => rfl
  | active _ => rfl
  | ended _ => rfl

theorem Life.ended_of_isEnded {life : Life} (h : life.isEnded = true) : ∃ how, life = .ended how := by
  cases life <;> simp [Life.isEnded] at h
  rename_i how
  exact ⟨how, rfl⟩

theorem Life.isEnded_of_eq {life : Life} {how : Ended} (h : life = .ended how) :
    life.isEnded = true := by
  rw [h]
  rfl

theorem Life.isDone_ended {life : Life} (h : life.isDone = true) :
    ∃ run c, life = .ended (.done run c) := by
  cases life with
  | ended how =>
    cases how with
    | done run c => exact ⟨run, c, rfl⟩
    | failed _ => simp [Life.isDone] at h
    | cancelled _ => simp [Life.isDone] at h
  | planned => simp [Life.isDone] at h
  | cast _ => simp [Life.isDone] at h
  | spawning _ => simp [Life.isDone] at h
  | active _ => simp [Life.isDone] at h

theorem Life.isDone_of_eq {life : Life} {run : Run} {c : Bool} (h : life = .ended (.done run c)) :
    life.isDone = true := by
  rw [h]
  rfl

theorem Rows.waited_of_corr {ready : Row → Prop} {rows rows' : List Row}
    (hw : Rows.Waited rows) (hc : Rows.Corr ready rows rows')
    (hr : ∀ q ∈ rows, ready q → ∀ n ∈ q.after, ∃ d ∈ rows, d.name = n ∧ d.life.isDone = true) :
    Rows.Waited rows' := by
  intro q' hq' hrun n hn
  rcases hc.kin q' hq' with ⟨q, hq, k⟩ | hfresh
  · rw [k.after] at hn
    have hd : ∃ d ∈ rows, d.name = n ∧ d.life.isDone = true := by
      rcases k.gain hrun with h | h
      · exact hw q hq h n hn
      · exact hr q hq h n hn
    obtain ⟨d, hd, hdn, hdd⟩ := hd
    obtain ⟨d', hd', hn', hdone'⟩ := hc.keep d hd hdd
    exact ⟨d', hd', hn'.trans hdn, hdone'⟩
  · rw [Life.started_of_run hrun] at hfresh
    cases hfresh

theorem Rows.proved_of_corr {ready : Row → Prop} {rows rows' : List Row}
    (hp : Rows.Proved rows) (hc : Rows.Corr ready rows rows') : Rows.Proved rows' := by
  intro q' hq' hcheck run c hlife
  rcases hc.kin q' hq' with ⟨q, hq, k⟩ | hfresh
  · rcases k.proved run c hlife with h | h
    · exact hp q hq (by rw [← k.check]; exact hcheck) run c (by rw [h]; exact hlife)
    · exact h (by rw [← k.check]; exact hcheck)
  · rw [hlife] at hfresh
    cases hfresh

theorem Rows.apart_of_kin {ready : Row → Prop} {rows rows' : List Row}
    (ha : Rows.Apart rows) (hk : ∀ q' ∈ rows', ∃ q ∈ rows, Row.Kin ready q q') :
    Rows.Apart rows' := by
  intro x' hx' y' hy' hne hxe hye hcol
  obtain ⟨x, hx, kx⟩ := hk x' hx'
  obtain ⟨y, hy, ky⟩ := hk y' hy'
  have unended : ∀ {q q' : Row}, Row.Kin ready q q' → q'.life.isEnded = false →
      q.life.isEnded = false := by
    intro q q' k h
    cases hq : q.life.isEnded
    · rfl
    · obtain ⟨how, hh⟩ := Life.ended_of_isEnded hq
      rw [Life.isEnded_of_eq (k.final how hh)] at h
      cases h
  have hcol' : x.collides y = true := by
    simp only [Row.collides] at hcol ⊢
    rwa [kx.owns, ky.owns] at hcol
  rcases ha x hx y hy (by rw [← kx.name, ← ky.name]; exact hne) (unended kx hxe)
    (unended ky hye) hcol' with h | h
  · left
    simp only [Row.follows] at h ⊢
    rwa [kx.after, ky.name]
  · right
    simp only [Row.follows] at h ⊢
    rwa [ky.after, kx.name]

theorem sharePrefix_comm : ∀ a b : List String, sharePrefix a b = sharePrefix b a
  | [], [] => rfl
  | [], _ :: _ => rfl
  | _ :: _, [] => rfl
  | x :: xs, y :: ys => by
    simp only [sharePrefix]
    rw [sharePrefix_comm xs ys]
    by_cases hxy : x = y
    · rw [hxy]
    · have hyx : y ≠ x := fun h => hxy h.symm
      have a : (x == y) = false := by simpa using hxy
      have b : (y == x) = false := by simpa using hyx
      rw [a, b]

theorem overlap_comm (a b : String) : overlap a b = overlap b a :=
  sharePrefix_comm _ _

theorem collide_comm (a b : List String) : collide a b = collide b a := by
  have key : ∀ a b : List String, collide a b = true → collide b a = true := by
    intro a b h
    simp only [collide, List.any_eq_true] at h ⊢
    obtain ⟨p, hp, q, hq, hpq⟩ := h
    exact ⟨q, hq, p, hp, by rw [overlap_comm]; exact hpq⟩
  cases h1 : collide a b <;> cases h2 : collide b a
  · rfl
  · rw [key b a h2] at h1
    cases h1
  · rw [key a b h1] at h2
    cases h2
  · rfl

theorem pairwise_forall {α : Type} {R : α → α → Prop} (hs : ∀ a b, R a b → R b a) {l : List α}
    (h : l.Pairwise R) {a b : α} (ha : a ∈ l) (hb : b ∈ l) (hne : a ≠ b) : R a b := by
  induction l with
  | nil => cases ha
  | cons x rest ih =>
    rw [List.pairwise_cons] at h
    rcases List.mem_cons.mp ha with rfl | ha' <;> rcases List.mem_cons.mp hb with rfl | hb'
    · exact absurd rfl hne
    · exact h.1 b hb'
    · exact hs _ _ (h.1 a ha')
    · exact ih h.2 ha' hb'

def Seat.Order (seat other : Seat) : Prop :=
  seat.life.isEnded = false → other.life.isEnded = false → seat.collides other = true →
    seat.follows other = true ∨ other.follows seat = true

theorem Seat.Order.symm {seat other : Seat} (h : seat.Order other) : other.Order seat := by
  intro he hs hc
  have hc' : seat.collides other = true := by
    simp only [Seat.collides] at hc ⊢
    rwa [collide_comm] at hc
  exact (h hs he hc').symm

theorem clash_false {before rest : List Seat} (h : clash before rest = false) :
    (∀ s ∈ rest, ∀ b ∈ before, b.Order s) ∧ rest.Pairwise Seat.Order := by
  induction rest generalizing before with
  | nil => simp
  | cons seat rest ih =>
    unfold clash at h
    simp only [Bool.or_eq_false_iff] at h
    obtain ⟨h1, h2⟩ := h
    obtain ⟨i1, i2⟩ := ih h2
    have head : ∀ b ∈ before, b.Order seat := by
      intro b hb hbe hse hcol
      cases hs : seat.life.isEnded
      · have hall : before.all seat.apart = true := by
          simpa [hs] using h1
        have hap := List.all_eq_true.mp hall b hb
        have hcol' : seat.collides b = true := by
          simp only [Seat.collides] at hcol ⊢
          rwa [collide_comm] at hcol
        simp only [Seat.apart, hbe, hcol', Bool.false_or, Bool.not_true, Bool.or_eq_true] at hap
        rcases hap with h | h
        · exact Or.inr h
        · exact Or.inl h
      · rw [hs] at hse
        cases hse
    refine ⟨?_, ?_⟩
    · intro s hs b hb
      rcases List.mem_cons.mp hs with rfl | hs'
      · exact head b hb
      · exact i1 s hs' b (List.mem_cons_of_mem _ hb)
    · rw [List.pairwise_cons]
      exact ⟨fun s hs => i1 s hs seat (List.mem_cons_self ..), i2⟩

theorem fits_apart {seats : List Seat} (h : fits seats = none) : Rows.Apart (seats.map Seat.row) := by
  have hc : clash [] seats = false := by
    unfold fits at h
    by_cases h1 : (!seats.all fun seat => seat.after.all fun name => seats.any (·.name == name)) = true
    · rw [ite_eq_left h1] at h
      cases h
    · rw [ite_eq_right h1] at h
      by_cases h2 : loops seats = true
      · rw [ite_eq_left h2] at h
        cases h
      · rw [ite_eq_right h2] at h
        by_cases h3 : clash [] seats = true
        · rw [ite_eq_left h3] at h
          cases h
        · simpa using h3
  have hp := (clash_false hc).2
  intro x hx y hy hne hxe hye hcol
  obtain ⟨a, ha, rfl⟩ := List.mem_map.mp hx
  obtain ⟨b, hb, rfl⟩ := List.mem_map.mp hy
  have hab : a ≠ b := fun heq => hne (by rw [heq])
  exact pairwise_forall (fun _ _ => Seat.Order.symm) hp ha hb hab hxe hye hcol

end Tape
