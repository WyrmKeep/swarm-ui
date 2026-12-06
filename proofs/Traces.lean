import SwarmTape.Generator

def traceCount : Nat := 200

def traceLength : Nat := 80

def padded (index : Nat) : String :=
  let digits := toString index
  "".pushn '0' (3 - digits.length) ++ digits

def main (args : List String) : IO UInt32 := do
  match args with
  | [dir] =>
    IO.FS.createDirAll dir
    for index in [0:traceCount] do
      let path := System.FilePath.mk dir / (padded index ++ ".trace")
      IO.FS.writeFile path (Tape.traceText (UInt64.ofNat index) traceLength)
    return 0
  | _ =>
    IO.eprintln "usage: lake exe traces <dir>"
    return 1
