import SwarmTape.Generator

def traceCount : Nat := 200

def traceLength : Nat := 80

def padded (index : Nat) : String :=
  let digits := toString index
  "".pushn '0' (3 - digits.length) ++ digits

def Tally.report (entries : List Tape.Entry) : List String :=
  let reasons := (entries.filterMap Tape.Entry.reason).map Tape.Why.label
  let rejected := reasons.length
  [s!"accepted {entries.length - rejected}", s!"rejected {rejected}"] ++
    (Tape.Why.all.map fun why => s!"rejected {why.label} {reasons.count why.label}") ++
    [s!"accepted spawns of seats with after {(entries.filter Tape.Entry.spawnsWaiter).length}"]

def main (args : List String) : IO UInt32 := do
  match args with
  | [dir] =>
    IO.FS.createDirAll dir
    let mut entries : List Tape.Entry := []
    for index in [0:traceCount] do
      let path := System.FilePath.mk dir / (padded index ++ ".trace")
      let seed := UInt64.ofNat index
      IO.FS.writeFile path (Tape.traceText seed traceLength)
      entries := entries ++ Tape.traceEntries seed traceLength
    for row in Tally.report entries do
      IO.println row
    return 0
  | _ =>
    IO.eprintln "usage: lake exe traces <dir>"
    return 1
