import SwarmTape.Theorems
import SwarmTape.Digest

namespace Tape

def sampleTape : List Line :=
  [⟨.coordinator, .plan ⟨true, ["x"], [⟨"a", "x", ["edit"]⟩]⟩⟩,
    ⟨.coordinator, .offer ⟨[⟨"p", none⟩], []⟩⟩,
    ⟨.user, .confirm [("a", "p")]⟩,
    ⟨.coordinator, .spawn "a" "p"⟩,
    ⟨.seat "a", .note⟩]

theorem sample_reaches_active :
    (fold sampleTape).digest = "open posts=0 threads=x profiles=p [a@x#0?-{edit}:active(p)]" := by
  decide +kernel

theorem sample_close_settles :
    (fold (sampleTape ++ [⟨.user, .close⟩])).digest = "closed posts=0 threads=x [a@x#0:cancelled(p)]" := by
  decide +kernel

def duplicated : Swarm :=
  .opened
    { threads := ["x"]
      seats :=
        [{ name := "a", thread := "x", needs := [], pick := none, said := 0, life := .planned },
          { name := "a", thread := "x", needs := [], pick := none, said := 0,
            life := .ended (.cancelled none) }]
      profiles := [⟨"p", none⟩]
      posts := 0 }

def duplicatedAfter : Swarm :=
  .opened
    { threads := ["x"]
      seats :=
        [{ name := "a", thread := "x", needs := [], pick := none, said := 0, life := .cast "p" },
          { name := "a", thread := "x", needs := [], pick := none, said := 0, life := .cast "p" }]
      profiles := [⟨"p", none⟩]
      posts := 0 }

theorem ended_final_needs_unique_names :
    ∃ (s s' : Swarm) (line : Line) (n : String) (how : Ended),
      s.apply line = .ok s' ∧ (n, Life.ended how) ∈ s.entries ∧ (n, Life.ended how) ∉ s'.entries :=
  ⟨duplicated, duplicatedAfter, ⟨.user, .confirm [("a", "p")]⟩, "a", .cancelled none,
    rfl, by decide +kernel, by decide +kernel⟩

end Tape
