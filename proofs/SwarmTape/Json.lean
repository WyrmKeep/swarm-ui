import SwarmTape.Model

namespace Tape

def hexDigit (value : Nat) : Char :=
  if value < 10 then Char.ofNat (48 + value) else Char.ofNat (87 + value)

def escapeChar (c : Char) : String :=
  if c = '"' then "\\\""
  else if c = '\\' then "\\\\"
  else if c = '\n' then "\\n"
  else if c = '\r' then "\\r"
  else if c = '\t' then "\\t"
  else if c.toNat < 32 then
    "\\u00" ++ String.singleton (hexDigit (c.toNat / 16)) ++ String.singleton (hexDigit (c.toNat % 16))
  else String.singleton c

def jsonString (text : String) : String :=
  "\"" ++ text.toList.foldl (fun out c => out ++ escapeChar c) "" ++ "\""

def jsonList (items : List String) : String :=
  "[" ++ ",".intercalate items ++ "]"

def jsonObject (fields : List (String × String)) : String :=
  "{" ++ ",".intercalate (fields.map fun field => jsonString field.1 ++ ":" ++ field.2) ++ "}"

def Actor.name : Actor → String
  | .user => "user"
  | .coordinator => "coordinator"
  | .seat name => name

def SeatSpec.json (spec : SeatSpec) : String :=
  jsonObject
    ([("name", jsonString spec.name), ("thread", jsonString spec.thread),
      ("task", jsonString "task"), ("needs", jsonList (spec.needs.map jsonString))] ++
      (if spec.after.isEmpty then [] else [("after", jsonList (spec.after.map jsonString))]) ++
      (if spec.owns.isEmpty then [] else [("owns", jsonList (spec.owns.map jsonString))]) ++
      (if spec.check then [("check", jsonString "check")] else []))

def Plan.json (plan : Plan) : String :=
  jsonObject
    [("goal", jsonObject [("title", jsonString (if plan.titled then "goal" else ""))]),
      ("threads", jsonList (plan.threads.map fun id =>
        jsonObject [("id", jsonString id), ("title", jsonString id)])),
      ("seats", jsonList (plan.seats.map SeatSpec.json))]

def Profile.json (profile : Profile) : String :=
  jsonObject
    ([("name", jsonString profile.name)] ++
      match profile.tools with
      | none => []
      | some tools => [("tools", jsonList (tools.map jsonString))])

def Offer.json (offer : Offer) : String :=
  jsonObject
    [("profiles", jsonList (offer.profiles.map Profile.json)),
      ("picks", jsonObject (offer.picks.map fun entry =>
        (entry.1, jsonObject [("profile", jsonString entry.2.profile)])))]

def usageJson (usage : Option Nat) : List (String × String) :=
  match usage with
  | none => []
  | some micros => [("usage", jsonObject [("micros", toString micros)])]

def passingExit : String := "0"

def failingExit : String := "1"

def checkJson (check : Option Bool) : List (String × String) :=
  match check with
  | none => []
  | some passed => [("check", jsonObject [("exit", if passed then passingExit else failingExit)])]

def Event.json : Event → String
  | .plan body => jsonObject [("plan", body.json)]
  | .offer body => jsonObject [("offer", body.json)]
  | .confirm cast budget =>
    jsonObject
      [("confirm", jsonObject
        ([("cast", jsonObject (cast.map fun entry => (entry.1, jsonString entry.2)))] ++
          match budget with
          | none => []
          | some micros => [("budget", toString micros)]))]
  | .spawn seat profile =>
    jsonObject [("spawn", jsonObject [("seat", jsonString seat), ("profile", jsonString profile)])]
  | .note usage =>
    jsonObject [("note", jsonObject ([("text", jsonString "note")] ++ usageJson usage))]
  | .post to =>
    jsonObject [("post", jsonObject [("to", jsonString to.name), ("body", jsonString "body")])]
  | .decide key said =>
    jsonObject
      [("decide", jsonObject
        [("key", jsonString key), ("text", jsonString (if said then "text" else " "))])]
  | .done check usage => jsonObject [("done", jsonObject (checkJson check ++ usageJson usage))]
  | .fail usage => jsonObject [("fail", jsonObject (usageJson usage))]
  | .cancel seat => jsonObject [("cancel", jsonObject [("seat", jsonString seat)])]
  | .close => jsonObject [("close", jsonObject [])]

def Line.json (line : Line) (index : Nat) : String :=
  "{\"t\":" ++ toString index ++ ",\"by\":" ++ jsonString line.actor.name ++ ",\"e\":" ++
    line.event.json ++ "}"

end Tape
