import SwarmTape.Model

namespace Tape

def joined (separator : String) (items : List String) : String :=
  separator.intercalate items

def Ended.digest : Ended → String
  | .done run checked => "done(" ++ run.profile ++ ")" ++ (if checked then "+" else "")
  | .failed run => "failed(" ++ run.profile ++ ")"
  | .cancelled run => "cancelled(" ++ (run.map Run.profile).getD "-" ++ ")"

def Life.digest : Life → String
  | .planned => "planned"
  | .cast profile => "cast(" ++ profile ++ ")"
  | .spawning run => "spawning(" ++ run.profile ++ ")"
  | .active run => "active(" ++ run.profile ++ ")"
  | .ended how => how.digest

def Seat.digest (seat : Seat) : String :=
  seat.name ++ "@" ++ seat.thread ++ "#" ++ toString seat.said ++ "?" ++
    (seat.pick.map Pick.profile).getD "-" ++ "{" ++ joined "," seat.needs ++ "}<" ++
    joined "," seat.after ++ ">|" ++ joined "," seat.owns ++ "|" ++
    (if seat.check then "!" else "") ++ "$" ++ toString seat.spent ++ ":" ++ seat.life.digest

def Settled.digest (seat : Settled) : String :=
  seat.name ++ "@" ++ seat.thread ++ "#" ++ toString seat.said ++ "$" ++ toString seat.spent ++
    ":" ++ seat.how.digest

def ledger (posts budget lead : Nat) (decisions : List String) : String :=
  " posts=" ++ toString posts ++ " budget=" ++ toString budget ++ " lead=" ++ toString lead ++
    " decided=" ++ joined "," decisions ++ " threads="

def Swarm.digest : Swarm → String
  | .empty => "empty"
  | .opened o =>
    "open" ++ ledger o.posts o.budget o.lead o.decisions ++ joined "," o.threads ++
      " profiles=" ++ joined "," (o.profiles.map (·.name)) ++ " [" ++
      joined ";" (o.seats.map Seat.digest) ++ "]"
  | .closed c =>
    "closed" ++ ledger c.posts c.budget c.lead c.decisions ++ joined "," c.threads ++ " [" ++
      joined ";" (c.seats.map Settled.digest) ++ "]"

end Tape
