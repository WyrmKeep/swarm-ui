import SwarmTape.Digest
import SwarmTape.Json

namespace Tape

structure Rng where
  state : UInt64

def Rng.step (rng : Rng) : UInt64 × Rng :=
  let s := rng.state + 0x9E3779B97F4A7C15
  let a := (s ^^^ (s >>> 30)) * 0xBF58476D1CE4E5B9
  let b := (a ^^^ (a >>> 27)) * 0x94D049BB133111EB
  (b ^^^ (b >>> 31), { state := s })

abbrev Gen := StateM Rng

def below (bound : Nat) : Gen Nat := fun rng =>
  let (value, rng') := rng.step
  (value.toNat % (max bound 1), rng')

def chance (percent : Nat) : Gen Bool := do
  return (← below 100) < percent

def chooseOr {α : Type} (fallback : α) (items : List α) : Gen α := do
  let index ← below items.length
  return items.getD index fallback

def pickWeighted {α : Type} (fallback : Gen α) : Nat → List (Nat × Gen α) → Gen α
  | _, [] => fallback
  | roll, (weight, action) :: rest =>
    if roll < weight then action else pickWeighted fallback (roll - weight) rest

def weighted {α : Type} (fallback : Gen α) (options : List (Nat × Gen α)) : Gen α := do
  let total := options.foldl (fun sum option => sum + option.1) 0
  if total = 0 then fallback
  else
    let roll ← below total
    pickWeighted fallback roll options

def seatNames : List String := ["a", "b", "c"]

def threadIds : List String := ["x", "y"]

def profileNames : List String := ["p", "q", "r"]

def ghost : String := "ghost"

def anySeatName : Gen String :=
  weighted (pure ghost) [(12, chooseOr ghost seatNames), (1, pure ghost)]

def anyActor : Gen Actor :=
  weighted (pure .user)
    [(3, pure .user), (3, pure .coordinator),
      (5, do return Actor.seat (← chooseOr ghost seatNames)), (1, pure (.seat ghost))]

def genNeeds : Gen (List String) :=
  weighted (pure [])
    [(35, pure []), (20, pure ["read"]), (25, pure ["edit"]), (20, pure ["edit", "read"])]

def genTools (name : String) : Gen (Option (List String)) :=
  if name = "p" then
    weighted (pure none) [(88, pure none), (12, pure (some ["read"]))]
  else if name = "q" then
    weighted (pure none) [(88, pure (some ["edit", "read"])), (12, pure (some ["edit"]))]
  else
    weighted (pure none) [(85, pure (some ["read"])), (8, pure (some [])), (7, pure none)]

def genThreadsFresh : Gen (List String) :=
  weighted (pure threadIds)
    [(60, pure threadIds), (14, pure ["x"]), (14, pure ["y"]), (4, pure ["x", "x"]),
      (3, pure [""]), (3, pure ["bad id"]), (2, pure [])]

def genThreads (replan : Bool) : Gen (List String) :=
  if replan then weighted genThreadsFresh [(75, pure threadIds), (25, genThreadsFresh)]
  else genThreadsFresh

def castProfile (seat : Seat) : Option String :=
  match seat.life with
  | .cast profile => some profile
  | _ => none

def genSpec (threads : List String) (existing : Option Seat) (name : String) : Gen SeatSpec := do
  let keepThread ← chance 55
  let thread ←
    match existing with
    | some seat =>
      if keepThread then pure seat.thread else chooseOr "x" threads
    | none => chooseOr "x" threads
  let stray ← chance 6
  let keepNeeds ← chance 35
  let needs ←
    match existing with
    | some seat =>
      if keepNeeds then pure seat.needs
      else if seat.pick.isSome || (castProfile seat).isSome then
        weighted genNeeds [(50, pure ["edit"]), (50, genNeeds)]
      else genNeeds
    | none => genNeeds
  return { name := name, thread := if stray then "z" else thread, needs := needs }

def genSpecs (threads : List String) (current : List Seat) : Gen (List SeatSpec) := do
  let reversed ← chance 25
  let names := if reversed then seatNames.reverse else seatNames
  let mut specs : List SeatSpec := []
  for name in names do
    let existing := current.find? (·.name == name)
    let included ←
      chance (match existing with
        | some _ => 82
        | none => if current.isEmpty then 82 else 35)
    if included then
      specs := specs ++ [← genSpec threads existing name]
  let defect ← weighted (pure none)
    [(96, pure none), (1, pure (some "user")), (1, pure (some "coordinator")),
      (1, pure (some "a b")), (1, pure (some "a"))]
  match defect with
  | some name => specs := specs ++ [← genSpec threads none name]
  | none => pure ()
  return specs

def genPlan (current : List Seat) : Gen Plan := do
  let titled ← chance 96
  let threads ← genThreads (!current.isEmpty)
  let seats ← genSpecs threads current
  return { titled := titled, threads := threads, seats := seats }

def genOffer (seats : List Seat) : Gen Offer := do
  let names ← weighted (pure profileNames)
    [(62, pure profileNames), (10, pure ["r", "q", "p"]), (10, pure ["p", "r"]),
      (8, pure ["q", "r"]), (4, pure ["q"]), (3, pure ["p"]), (3, pure ["p", "q", "p"])]
  let mut profiles : List Profile := []
  for name in names do
    profiles := profiles ++ [{ name := name, tools := ← genTools name }]
  let mut picks : List (String × Pick) := []
  for name in seatNames do
    let present := seats.any (·.name == name)
    let wanted ← chance (if present then 45 else 6)
    if wanted then
      let inOffer ← chance 88
      let profile ← if inOffer then chooseOr "p" names else chooseOr "z" ["q", "z", "r"]
      picks := picks ++ [(name, { profile := profile })]
  let ghostPick ← chance 3
  if ghostPick then
    picks := picks ++ [(ghost, { profile := ← chooseOr "p" names })]
  return { profiles := profiles, picks := picks }

def isUnstarted (seat : Seat) : Bool := !seat.life.started

def isPlanned (seat : Seat) : Bool :=
  match seat.life with
  | .planned => true
  | _ => false

def genCast (o : Open) : Gen (List (String × String)) := do
  let shape ← weighted (pure 0) [(3, pure 1), (7, pure 2), (90, pure 0)]
  if shape = 1 then
    return []
  else if shape = 2 then
    let name ← anySeatName
    let profile ← chooseOr "p" ("z" :: profileNames)
    return [(name, profile)]
  else
    let mut cast : List (String × String) := []
    for name in seatNames do
      match o.seats.find? (·.name == name) with
      | some seat =>
        if isUnstarted seat then
          let wanted ← chance 60
          if wanted then
            let covering := (o.profiles.filter (·.covers seat.needs)).map (·.name)
            let sloppy ← chance 10
            let preferLimited ← chance 45
            let profile ←
              if sloppy || covering.isEmpty then chooseOr "p" profileNames
              else if preferLimited && covering.contains "r" then pure "r"
              else chooseOr "p" covering
            cast := cast ++ [(name, profile)]
        else
          let stray ← chance 4
          if stray then cast := cast ++ [(name, "p")]
      | none =>
        let stray ← chance 4
        if stray then cast := cast ++ [(name, "p")]
    if cast.isEmpty then
      match o.seats.filter isUnstarted with
      | [] => return []
      | seat :: _ =>
        let force ← chance 85
        if force then
          let covering := o.profiles.filter (·.covers seat.needs)
          let profile ← chooseOr "p" (if covering.isEmpty then profileNames else covering.map (·.name))
          return [(seat.name, profile)]
        else return []
    else return cast

def leadActor (coordinatorShare : Nat) : Gen Actor :=
  weighted anyActor
    [(coordinatorShare, pure .coordinator), (100 - coordinatorShare - 4, pure .user),
      (4, anyActor)]

def liveActor (o : Open) : Gen Actor := do
  let live := (o.seats.filter (·.life.live)).map (·.name)
  match live with
  | [] => anyActor
  | first :: _ =>
    weighted anyActor [(85, do return Actor.seat (← chooseOr first live)), (15, anyActor)]

def genReceiver : Gen Actor :=
  weighted (pure .user)
    [(5, do return Actor.seat (← chooseOr ghost seatNames)), (2, pure .user),
      (2, pure .coordinator), (1, pure (.seat ghost))]

def genSender (o : Open) : Gen Actor := do
  let live := (o.seats.filter (·.life.live)).map (·.name)
  weighted anyActor
    [((if live.isEmpty then 0 else 60), do return Actor.seat (← chooseOr ghost live)),
      (10, pure .user), (15, pure .coordinator), (15, anyActor)]

def genOpenLine (o : Open) (closing : Bool) : Gen Line := do
  let live := o.seats.filter (·.life.live)
  let casts := o.seats.filter (fun seat => (castProfile seat).isSome)
  let planned := o.seats.filter isPlanned
  let unstarted := o.seats.filter isUnstarted
  let wOffer := if o.profiles.isEmpty then 40 else 6
  let wConfirm :=
    if unstarted.isEmpty then 2
    else if planned.isEmpty then 4
    else if o.profiles.isEmpty then 8
    else 40
  let wSpawn := if casts.isEmpty then 4 else 25
  let wNote := if live.isEmpty then 4 else 25
  let wPost := if live.isEmpty then 5 else 25
  let wDone := if live.isEmpty then 1 else 6
  let wFail := if live.isEmpty then 1 else 3
  let wReplan :=
    if !casts.isEmpty then 22 else if o.seats.any (·.life.started) then 4 else 12
  let wClose := if closing then 400 else 0
  weighted (pure { actor := .user, event := .close })
    [(wOffer, do
        let actor ← leadActor 93
        return { actor := actor, event := .offer (← genOffer o.seats) }),
      (wConfirm, do
        let actor ← weighted (pure .user) [(92, pure .user), (8, anyActor)]
        return { actor := actor, event := .confirm (← genCast o) }),
      (wSpawn, do
        let actor ← leadActor 94
        let shape ← weighted (pure 0) [(70, pure 0), (10, pure 1), (10, pure 2), (5, pure 3)]
        match casts with
        | seat :: _ =>
          if shape = 0 then
            let target ← chooseOr seat casts
            return { actor := actor, event := .spawn target.name ((castProfile target).getD "p") }
          else if shape = 1 then
            let target ← chooseOr seat casts
            let other ← chooseOr "p" (profileNames.filter (· != (castProfile target).getD "p"))
            return { actor := actor, event := .spawn target.name other }
          else if shape = 2 then
            return { actor := actor, event := .spawn (← anySeatName) (← chooseOr "p" profileNames) }
          else
            return { actor := actor, event := .spawn ghost "p" }
        | [] =>
          return { actor := actor, event := .spawn (← anySeatName) (← chooseOr "p" profileNames) }),
      (wNote, do return { actor := ← liveActor o, event := .note }),
      (wPost, do return { actor := ← genSender o, event := .post (← genReceiver) }),
      (wDone, do return { actor := ← liveActor o, event := .done }),
      (wFail, do return { actor := ← liveActor o, event := .fail }),
      (3, do
        let actor ← weighted anyActor [(60, pure .coordinator), (35, pure .user), (5, anyActor)]
        return { actor := actor, event := .cancel (← anySeatName) }),
      (wReplan, do
        let actor ← leadActor 95
        return { actor := actor, event := .plan (← genPlan o.seats) }),
      (wClose, do
        let actor ← weighted anyActor [(55, pure .coordinator), (40, pure .user), (5, anyActor)]
        return { actor := actor, event := .close }),
      (1, do
        let name ← anySeatName
        return { actor := .seat name, event := .close })]

def genEmptyLine : Gen Line :=
  weighted (pure { actor := .coordinator, event := .close })
    [(88, do
        let actor ← leadActor 93
        return { actor := actor, event := .plan (← genPlan []) }),
      (12, do
        let actor ← anyActor
        let event ← weighted (pure Event.note)
          [(2, pure .note), (2, pure .done), (2, pure .close),
            (2, do return Event.offer (← genOffer [])),
            (2, do return Event.spawn (← anySeatName) "p"),
            (2, do return Event.plan (← genPlan []))]
        return { actor := actor, event := event })]

def genLine (s : Swarm) (closing : Bool) : Gen Line :=
  match s with
  | .empty => genEmptyLine
  | .opened o => genOpenLine o closing
  | .closed _ => do
    let actor ← anyActor
    let event ← weighted (pure Event.note)
      [(2, pure .note), (2, pure .close), (2, do return Event.plan (← genPlan []))]
    return { actor := actor, event := event }

def genTraceFrom (length closeAt : Nat) : Nat → Nat → Swarm → String → Gen String
  | 0, _, _, out => pure out
  | remaining + 1, index, s, out => do
    let line ← genLine s (index ≥ closeAt)
    let next := s.step line
    genTraceFrom length closeAt remaining (index + 1) next
      (out ++ line.json index ++ "\n" ++ (match s.apply line with
        | .ok _ => "+ "
        | .error _ => "- ") ++ next.digest ++ "\n")

def traceText (seed : UInt64) (length : Nat) : String :=
  let program : Gen String := do
    let early ← chance 30
    let offset ← below 35
    let closeAt := if early then 40 + offset else length + 1
    genTraceFrom length closeAt length 0 .empty ""
  (program.run { state := seed * 0xD1B54A32D192ED03 + 0x2545F4914F6CDD1D }).1

end Tape
