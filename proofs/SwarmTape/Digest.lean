import SwarmTape.Model

namespace Tape

def joined (separator : String) (items : List String) : String :=
  separator.intercalate items

def Ended.digest : Ended → String
  | .done run => "done(" ++ run.profile ++ ")"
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
    (seat.pick.map Pick.profile).getD "-" ++ "{" ++ joined "," seat.needs ++ "}:" ++
    seat.life.digest

def Settled.digest (seat : Settled) : String :=
  seat.name ++ "@" ++ seat.thread ++ "#" ++ toString seat.said ++ ":" ++ seat.how.digest

def Swarm.digest : Swarm → String
  | .empty => "empty"
  | .opened o =>
    "open posts=" ++ toString o.posts ++ " threads=" ++ joined "," o.threads ++ " profiles=" ++
      joined "," (o.profiles.map (·.name)) ++ " [" ++ joined ";" (o.seats.map Seat.digest) ++ "]"
  | .closed c =>
    "closed posts=" ++ toString c.posts ++ " threads=" ++ joined "," c.threads ++ " [" ++
      joined ";" (c.seats.map Settled.digest) ++ "]"

end Tape
