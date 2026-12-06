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

def rank (name : String) : Nat :=
  seatNames.idxOf name

def ownsMenu (name : String) : List (List String) :=
  if name = "a" then
    [[], [], ["src/a.rs"], ["src/a.rs"], ["src"], ["lib"], ["src", "docs/x.md"]]
  else if name = "b" then
    [[], [], ["src/b.rs"], ["src/b.rs"], ["src/a.rs"], ["docs"], ["lib/"]]
  else
    [[], [], ["docs"], ["docs"], ["docs/x.md"], ["src//b.rs"], ["tests/t.rs", "lib"]]

def badPaths : List String :=
  ["/src", "src/../lib", "./src", "", "src/./a.rs", "..", "/", "//"]

def missingSeats : List String :=
  ["z", ghost, "nobody"]

def genEarlier (earlier : List String) : Gen (List String) := do
  let mut after : List String := []
  for name in earlier do
    let wanted ← chance 60
    if wanted then after := after ++ [name]
  return after

def genSpec (threads : List String) (existing : Option Seat) (earlier : List String)
    (name : String) : Gen SeatSpec := do
  let keepThread ← chance 55
  let thread ←
    match existing with
    | some seat =>
      if keepThread then pure seat.thread else chooseOr "x" threads
    | none => chooseOr "x" threads
  let stray ← chance 6
  let keepNeeds ← chance 50
  let needs ←
    match existing with
    | some seat =>
      if keepNeeds then pure seat.needs
      else if seat.pick.isSome || (castProfile seat).isSome then
        weighted genNeeds [(50, pure ["edit"]), (50, genNeeds)]
      else genNeeds
    | none => genNeeds
  let keepRest ← chance 60
  let freshAfter ← genEarlier earlier
  let freshOwns ← chooseOr [] (ownsMenu name)
  let freshCheck ← chance 35
  let (after, owns, check) :=
    match existing with
    | some seat =>
      if keepRest then (seat.after, seat.owns, seat.check) else (freshAfter, freshOwns, freshCheck)
    | none => (freshAfter, freshOwns, freshCheck)
  return { name := name, thread := if stray then "z" else thread, needs := needs, after := after,
           owns := owns, check := check }

def genIncluded (current : List Seat) : Gen (List String) := do
  let reversed ← chance 25
  let names := if reversed then seatNames.reverse else seatNames
  let mut included : List String := []
  for name in names do
    let existing := current.find? (·.name == name)
    let kept ←
      chance (match existing with
        | some _ => 82
        | none => if current.isEmpty then 82 else 35)
    if kept then included := included ++ [name]
  return included

structure Standing where
  name : String
  after : List String
  owns : List String
  ended : Bool

def Seat.standing (seat : Seat) : Standing :=
  { name := seat.name, after := seat.after, owns := seat.owns, ended := seat.life.isEnded }

def isStarted (current : List Seat) (name : String) : Bool :=
  (current.find? (·.name == name)).any (·.life.started)

def standings (current : List Seat) (specs : List SeatSpec) : List Standing :=
  let listed := specs.map fun spec =>
    match current.find? (·.name == spec.name) with
    | some seat =>
      if seat.life.started then seat.standing
      else { name := spec.name, after := spec.after, owns := spec.owns, ended := false }
    | none => { name := spec.name, after := spec.after, owns := spec.owns, ended := false }
  let kept := (current.filter fun seat =>
    seat.life.started && !specs.any (·.name == seat.name)).map Seat.standing
  listed ++ kept

def repaired (current : List Seat) (specs : List SeatSpec) : List SeatSpec :=
  let all := standings current specs
  specs.map fun spec =>
    if isStarted current spec.name then spec
    else
      let waits := all.filter fun other =>
        other.name != spec.name && !other.ended && collide spec.owns other.owns &&
          !spec.after.contains other.name && !other.after.contains spec.name &&
          (isStarted current other.name || rank other.name < rank spec.name)
      { spec with after := spec.after ++ waits.map (·.name) }

def amend (target : String) (change : SeatSpec → SeatSpec) (specs : List SeatSpec) :
    List SeatSpec :=
  specs.map fun spec => if spec.name = target then change spec else spec

def ringed (names : List String) : List (String × String) :=
  match names with
  | [] => []
  | first :: _ => (names.zip (names.drop 1 ++ [first]))

def genFault (current : List Seat) (specs : List SeatSpec) : Gen (List SeatSpec) := do
  let fresh := (specs.filter fun spec => !isStarted current spec.name).map (·.name)
  let kind ← weighted (pure 0) [(66, pure 0), (7, pure 1), (7, pure 2), (13, pure 3), (7, pure 4)]
  if kind = 1 then
    let target ← chooseOr "a" fresh
    let missing ← chooseOr "z" missingSeats
    return amend target (fun spec => { spec with after := spec.after ++ [missing] }) specs
  else if kind = 2 then
    let mut changed := specs
    for edge in ringed fresh do
      changed := amend edge.1 (fun spec => { spec with after := spec.after ++ [edge.2] }) changed
    return changed
  else if kind = 3 then
    match fresh with
    | first :: second :: _ =>
      let strip (other : String) (spec : SeatSpec) : SeatSpec :=
        { spec with after := spec.after.filter (· != other) }
      return amend first (fun spec => { (strip second spec) with owns := ["src"] })
        (amend second (fun spec => { (strip first spec) with owns := ["src/b.rs"] }) specs)
    | _ => return specs
  else if kind = 4 then
    let target ← chooseOr "a" (specs.map (·.name))
    let bad ← chooseOr "/src" badPaths
    return amend target (fun spec => { spec with owns := spec.owns ++ [bad] }) specs
  else return specs

def genSpecs (threads : List String) (current : List Seat) : Gen (List SeatSpec) := do
  let included ← genIncluded current
  let mut specs : List SeatSpec := []
  for name in included do
    let existing := current.find? (·.name == name)
    let earlier := included.filter fun other => rank other < rank name
    specs := specs ++ [← genSpec threads existing earlier name]
  let unrepaired ← chance 25
  specs := if unrepaired then specs else repaired current specs
  specs ← genFault current specs
  let defect ← weighted (pure none)
    [(96, pure none), (1, pure (some "user")), (1, pure (some "coordinator")),
      (1, pure (some "a b")), (1, pure (some "a"))]
  match defect with
  | some name => specs := specs ++ [← genSpec threads none [] name]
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
          let wanted ← chance 75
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

def genUsage (current : Nat) : Gen (Option Nat) :=
  weighted (pure none)
    [(40, pure none), (45, do return some (current + (← below 25))),
      (10, do return some (← below 25)), (5, pure (some 0))]

def genCheck (seat : Option Seat) : Gen (Option Bool) :=
  if (seat.map (·.check)).getD false then
    weighted (pure none) [(70, pure (some true)), (18, pure none), (12, pure (some false))]
  else
    weighted (pure none) [(50, pure none), (35, pure (some true)), (15, pure (some false))]

def genBudgetValue (o : Open) : Gen Nat :=
  if o.broke then
    weighted (pure 0) [(70, do return o.spent + 100 + (← below 300)), (30, pure 0)]
  else
    weighted (pure 0)
      [(10, pure 0), (30, do return o.spent + 1 + (← below 40)),
        (20, do return o.spent + 100 + (← below 400)), (20, pure o.spent),
        (20, do return 1 + (← below 30))]

def genBudget (o : Open) : Gen (Option Nat) :=
  weighted (pure none)
    [((if o.broke then 15 else 50), pure none),
      ((if o.broke then 85 else 50), do return some (← genBudgetValue o))]

def genConfirm (o : Open) : Gen Event := do
  let budgetOnly ← chance (if o.broke then 60 else 12)
  if budgetOnly then
    return .confirm [] (some (← genBudgetValue o))
  else
    let cast ← genCast o
    return .confirm cast (← genBudget o)

def actorSeat (o : Open) : Actor → Option Seat
  | .seat name => o.find name
  | _ => none

def spentBy (o : Open) (actor : Actor) : Nat :=
  ((actorSeat o actor).map (·.spent)).getD 0

def goodKeys : List String :=
  ["span", "errors", "naming", "k-1", "retry_2"]

def badKeys : List String :=
  ["", "a b", "x/y", "k.k", "kéy", "abcdefghijklmnopqrstuvwxyz0123456789"]

def genKey : Gen String :=
  weighted (pure "span") [(88, chooseOr "span" goodKeys), (12, chooseOr "" badKeys)]

def genDecider (o : Open) : Gen Actor := do
  let live := (o.seats.filter (·.life.live)).map (·.name)
  weighted anyActor
    [((if live.isEmpty then 0 else 50), do return Actor.seat (← chooseOr ghost live)),
      (20, pure .coordinator), (15, pure .user), (15, anyActor)]

def genOpenLine (o : Open) (closing : Bool) : Gen Line := do
  let live := o.seats.filter (·.life.live)
  let casts := o.seats.filter (fun seat => (castProfile seat).isSome)
  let spawnable := casts.filter fun seat => seat.after.all o.finished && !o.broke
  let planned := o.seats.filter isPlanned
  let unstarted := o.seats.filter isUnstarted
  let wOffer := if o.profiles.isEmpty then 40 else 6
  let wConfirm :=
    (if unstarted.isEmpty then 2
    else if planned.isEmpty then 4
    else if o.profiles.isEmpty then 8
    else 40) + (if o.broke then 30 else 0)
  let blocked := casts.filter fun seat => !seat.after.all o.finished
  let wSpawn :=
    if casts.isEmpty then 4 else if spawnable.isEmpty && !o.broke then 10 else 45
  let wNote := if live.isEmpty then 4 else 16
  let wLead := 5
  let wDecide := if live.isEmpty then 4 else 9
  let wPost := if live.isEmpty then 5 else 12
  let wDone := if live.isEmpty then 1 else if blocked.isEmpty then 12 else 36
  let wFail := if live.isEmpty then 1 else 3
  let wReplan :=
    if !spawnable.isEmpty then 6 else if !casts.isEmpty then 14 else if o.seats.any (·.life.started) then 4 else 12
  let wClose := if closing then 400 else 0
  weighted (pure { actor := .user, event := .close })
    [(wOffer, do
        let actor ← leadActor 93
        return { actor := actor, event := .offer (← genOffer o.seats) }),
      (wConfirm, do
        let actor ← weighted (pure .user) [(92, pure .user), (8, anyActor)]
        return { actor := actor, event := ← genConfirm o }),
      (wSpawn, do
        let actor ← leadActor 94
        let shape ← weighted (pure 0) [(70, pure 0), (10, pure 1), (10, pure 2), (5, pure 3)]
        match casts with
        | seat :: _ =>
          if shape = 0 then
            let preferred ← chance 80
            let target ←
              match spawnable with
              | ready :: _ => if preferred then chooseOr ready spawnable else chooseOr seat casts
              | [] => chooseOr seat casts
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
      (wNote, do
        let actor ← liveActor o
        return { actor := actor, event := .note (← genUsage (spentBy o actor)) }),
      (wLead, do
        let actor ← weighted anyActor [(70, pure .coordinator), (30, anyActor)]
        let current := if actor = .coordinator then o.lead else spentBy o actor
        return { actor := actor, event := .note (← genUsage current) }),
      (wDecide, do
        let actor ← genDecider o
        return { actor := actor, event := .decide (← genKey) (← chance 92) }),
      (wPost, do return { actor := ← genSender o, event := .post (← genReceiver) }),
      (wDone, do
        let actor ← liveActor o
        let check ← genCheck (actorSeat o actor)
        return { actor := actor, event := .done check (← genUsage (spentBy o actor)) }),
      (wFail, do
        let actor ← liveActor o
        return { actor := actor, event := .fail (← genUsage (spentBy o actor)) }),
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
        let event ← weighted (pure (Event.note none))
          [(2, pure (.note none)), (2, pure (.done none none)), (2, pure .close),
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
    let event ← weighted (pure (Event.note none))
      [(2, pure (.note none)), (2, pure .close), (2, do return Event.plan (← genPlan []))]
    return { actor := actor, event := event }

structure Entry where
  before : Swarm
  line : Line
  result : Except Why Swarm

def Entry.after (entry : Entry) : Swarm :=
  match entry.result with
  | .ok next => next
  | .error _ => entry.before

def Entry.reason (entry : Entry) : Option Why :=
  match entry.result with
  | .ok _ => none
  | .error why => some why

def Entry.spawnsWaiter (entry : Entry) : Bool :=
  match entry.before, entry.line.event, entry.result with
  | .opened o, .spawn name _, .ok _ => ((o.find name).map fun seat => !seat.after.isEmpty).getD false
  | _, _, _ => false

def PlanFault.label : PlanFault → String
  | .noTitle => "noTitle"
  | .badName => "badName"
  | .reservedName => "reservedName"
  | .duplicateThread => "duplicateThread"
  | .duplicateSeat => "duplicateSeat"
  | .unknownThread => "unknownThread"
  | .strands => "strands"
  | .badPath => "badPath"
  | .unknownAfter => "unknownAfter"
  | .loops => "loops"
  | .collides => "collides"

def Why.label : Why → String
  | .notOpen => "notOpen"
  | .closed => "closed"
  | .actor => "actor"
  | .plan fault => "plan " ++ fault.label
  | .nothing => "nothing"
  | .unknownSeat => "unknownSeat"
  | .unknownProfile => "unknownProfile"
  | .duplicateProfile => "duplicateProfile"
  | .missingTool => "missingTool"
  | .started => "started"
  | .notCast => "notCast"
  | .wrongProfile => "wrongProfile"
  | .notLive => "notLive"
  | .ended => "ended"
  | .waits => "waits"
  | .spent => "spent"
  | .unchecked => "unchecked"
  | .badKey => "badKey"

def Why.all : List Why :=
  [.notOpen, .closed, .actor, .plan .noTitle, .plan .badName, .plan .reservedName,
    .plan .duplicateThread, .plan .duplicateSeat, .plan .unknownThread, .plan .strands,
    .plan .badPath, .plan .unknownAfter, .plan .loops, .plan .collides, .nothing, .unknownSeat,
    .unknownProfile, .duplicateProfile, .missingTool, .started, .notCast, .wrongProfile,
    .notLive, .ended, .waits, .spent, .unchecked, .badKey]

def genEntries : Nat → Nat → Nat → Swarm → List Entry → Gen (List Entry)
  | _, _, 0, _, out => pure out.reverse
  | closeAt, index, remaining + 1, s, out => do
    let line ← genLine s (index ≥ closeAt)
    let result := s.apply line
    let entry : Entry := { before := s, line := line, result := result }
    genEntries closeAt (index + 1) remaining entry.after (entry :: out)

def traceEntries (seed : UInt64) (length : Nat) : List Entry :=
  let program : Gen (List Entry) := do
    let early ← chance 30
    let offset ← below 35
    let closeAt := if early then 40 + offset else length + 1
    genEntries closeAt 0 length .empty []
  (program.run { state := seed * 0xD1B54A32D192ED03 + 0x2545F4914F6CDD1D }).1

def Entry.text (entry : Entry) (index : Nat) : String :=
  entry.line.json index ++ "\n" ++ (match entry.result with
    | .ok _ => "+ "
    | .error _ => "- ") ++ entry.after.digest ++ "\n"

def traceText (seed : UInt64) (length : Nat) : String :=
  let entries := traceEntries seed length
  (entries.zipIdx.map fun pair => pair.1.text pair.2).foldl (· ++ ·) ""

end Tape
