import SwarmTape.Theorems
import SwarmTape.Invariants
import SwarmTape.Digest

namespace Tape

def sampleTape : List Line :=
  [⟨.coordinator, .plan ⟨true, ["x"], [⟨"a", "x", ["edit"], [], [], false⟩]⟩⟩,
    ⟨.coordinator, .offer ⟨[⟨"p", none⟩], []⟩⟩,
    ⟨.user, .confirm [("a", "p")] none⟩,
    ⟨.coordinator, .spawn "a" "p"⟩,
    ⟨.seat "a", .note none⟩]

theorem sample_reaches_active :
    (fold sampleTape).digest =
      "open posts=0 budget=0 lead=0 decided= threads=x profiles=p [a@x#0?-{edit}<>||$0:active(p)]" := by
  decide +kernel

theorem sample_close_settles :
    (fold (sampleTape ++ [⟨.user, .close⟩])).digest =
      "closed posts=0 budget=0 lead=0 decided= threads=x [a@x#0$0:cancelled(p)]" := by
  decide +kernel

def orderedTape : List Line :=
  [⟨.coordinator, .plan ⟨true, ["x"],
      [⟨"a", "x", [], [], ["src"], true⟩, ⟨"b", "x", [], ["a"], ["src/b.rs"], false⟩]⟩⟩,
    ⟨.coordinator, .offer ⟨[⟨"p", none⟩], []⟩⟩,
    ⟨.user, .confirm [("a", "p"), ("b", "p")] (some 500)⟩,
    ⟨.coordinator, .spawn "b" "p"⟩,
    ⟨.coordinator, .spawn "a" "p"⟩,
    ⟨.seat "a", .note (some 40)⟩,
    ⟨.seat "a", .done none none⟩,
    ⟨.seat "a", .done (some true) (some 90)⟩,
    ⟨.coordinator, .spawn "b" "p"⟩,
    ⟨.seat "b", .decide "span" true⟩]

theorem ordered_waits_then_runs :
    (fold orderedTape).digest =
      "open posts=0 budget=500 lead=0 decided=span threads=x profiles=p [a@x#0?-{}<>|src|!$90:done(p)+;b@x#0?-{}<a>|src/b.rs|$0:active(p)]" := by
  decide +kernel

def reason (s : Swarm) (line : Line) : Option Why :=
  match s.apply line with
  | .error why => some why
  | .ok _ => none

theorem ordered_waits_first :
    reason (fold (orderedTape.take 4)) ⟨.coordinator, .spawn "b" "p"⟩ = some .waits := by
  decide +kernel

theorem ordered_check_gate :
    reason (fold (orderedTape.take 7)) ⟨.seat "a", .done none none⟩ = some .unchecked := by
  decide +kernel

theorem parts_drops_empty : parts "a//b/" = ["a", "b"] := by
  decide +kernel

theorem overlap_is_by_parts : overlap "src" "src/lexer.rs" = true ∧ overlap "src" "srcs" = false := by
  decide +kernel

def duplicated : Swarm :=
  .opened
    { threads := ["x"]
      seats :=
        [{ name := "a", thread := "x", needs := [], after := [], owns := [], check := false,
           pick := none, said := 0, spent := 0, life := .planned },
          { name := "a", thread := "x", needs := [], after := [], owns := [], check := false,
            pick := none, said := 0, spent := 0, life := .ended (.cancelled none) }]
      profiles := [⟨"p", none⟩]
      decisions := []
      budget := 0
      lead := 0
      posts := 0 }

def duplicatedAfter : Swarm :=
  .opened
    { threads := ["x"]
      seats :=
        [{ name := "a", thread := "x", needs := [], after := [], owns := [], check := false,
           pick := none, said := 0, spent := 0, life := .cast "p" },
          { name := "a", thread := "x", needs := [], after := [], owns := [], check := false,
            pick := none, said := 0, spent := 0, life := .cast "p" }]
      profiles := [⟨"p", none⟩]
      decisions := []
      budget := 0
      lead := 0
      posts := 0 }

theorem ended_final_needs_unique_names :
    ∃ (s s' : Swarm) (line : Line) (n : String) (how : Ended),
      s.apply line = .ok s' ∧ (n, Life.ended how) ∈ s.entries ∧ (n, Life.ended how) ∉ s'.entries :=
  ⟨duplicated, duplicatedAfter, ⟨.user, .confirm [("a", "p")] none⟩, "a", .cancelled none,
    rfl, by decide +kernel, by decide +kernel⟩

end Tape
