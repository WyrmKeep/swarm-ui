namespace Tape

inductive Actor where
  | user
  | coordinator
  | seat (name : String)
  deriving DecidableEq, Repr

def Actor.leads : Actor → Bool
  | .user => true
  | .coordinator => true
  | .seat _ => false

structure SeatSpec where
  name : String
  thread : String
  needs : List String
  after : List String
  owns : List String
  check : Bool
  deriving DecidableEq, Repr

structure Plan where
  titled : Bool
  threads : List String
  seats : List SeatSpec
  deriving DecidableEq, Repr

structure Profile where
  name : String
  tools : Option (List String)
  deriving DecidableEq, Repr

structure Pick where
  profile : String
  deriving DecidableEq, Repr

structure Offer where
  profiles : List Profile
  picks : List (String × Pick)
  deriving DecidableEq, Repr

inductive Event where
  | plan (plan : Plan)
  | offer (offer : Offer)
  | confirm (cast : List (String × String)) (budget : Option Nat)
  | spawn (seat : String) (profile : String)
  | note (usage : Option Nat)
  | post (to : Actor)
  | decide (key : String) (said : Bool)
  | done (check : Option Bool) (usage : Option Nat)
  | fail (usage : Option Nat)
  | cancel (seat : String)
  | close
  deriving DecidableEq, Repr

structure Line where
  actor : Actor
  event : Event
  deriving DecidableEq, Repr

inductive PlanFault where
  | noTitle
  | badName
  | reservedName
  | duplicateThread
  | duplicateSeat
  | unknownThread
  | strands
  | badPath
  | unknownAfter
  | loops
  | collides
  deriving DecidableEq, Repr

inductive Why where
  | notOpen
  | closed
  | actor
  | plan (fault : PlanFault)
  | nothing
  | unknownSeat
  | unknownProfile
  | duplicateProfile
  | missingTool
  | started
  | notCast
  | wrongProfile
  | notLive
  | ended
  | waits
  | spent
  | unchecked
  | badKey
  deriving DecidableEq, Repr

structure Run where
  profile : String
  deriving DecidableEq, Repr

inductive Ended where
  | done (run : Run) (checked : Bool)
  | failed (run : Run)
  | cancelled (run : Option Run)
  deriving DecidableEq, Repr

inductive Life where
  | planned
  | cast (profile : String)
  | spawning (run : Run)
  | active (run : Run)
  | ended (how : Ended)
  deriving DecidableEq, Repr

structure Seat where
  name : String
  thread : String
  needs : List String
  after : List String
  owns : List String
  check : Bool
  pick : Option Pick
  said : Nat
  spent : Nat
  life : Life
  deriving DecidableEq, Repr

structure Settled where
  name : String
  thread : String
  after : List String
  owns : List String
  check : Bool
  said : Nat
  spent : Nat
  how : Ended
  deriving DecidableEq, Repr

structure Open where
  threads : List String
  seats : List Seat
  profiles : List Profile
  decisions : List String
  budget : Nat
  lead : Nat
  posts : Nat
  deriving DecidableEq, Repr

structure Closed where
  threads : List String
  seats : List Settled
  decisions : List String
  budget : Nat
  lead : Nat
  posts : Nat
  deriving DecidableEq, Repr

inductive Swarm where
  | empty
  | opened (opened_ : Open)
  | closed (closed_ : Closed)
  deriving DecidableEq, Repr

def Profile.has (profile : Profile) (tool : String) : Bool :=
  match profile.tools with
  | none => true
  | some tools => tools.contains tool

def Profile.covers (profile : Profile) (needs : List String) : Bool :=
  needs.all profile.has

def Ended.run? : Ended → Option Run
  | .done run _ => some run
  | .failed run => some run
  | .cancelled run => run

def Life.started : Life → Bool
  | .planned => false
  | .cast _ => false
  | .spawning _ => true
  | .active _ => true
  | .ended _ => true

def Life.live : Life → Bool
  | .spawning _ => true
  | .active _ => true
  | _ => false

def Life.isEnded : Life → Bool
  | .ended _ => true
  | _ => false

def Life.isDone : Life → Bool
  | .ended (.done _ _) => true
  | _ => false

def Life.run? : Life → Option Run
  | .planned => none
  | .cast _ => none
  | .spawning run => some run
  | .active run => some run
  | .ended how => how.run?

def Life.settle : Life → Ended
  | .ended how => how
  | .planned => .cancelled none
  | .cast _ => .cancelled none
  | .spawning run => .cancelled (some run)
  | .active run => .cancelled (some run)

def Life.profile? : Life → Option String
  | .planned => none
  | .cast profile => some profile
  | .spawning run => some run.profile
  | .active run => some run.profile
  | .ended how => how.run?.map Run.profile

def named (text : String) : Bool :=
  text.length != 0 && text.length ≤ 32 &&
    text.toList.all fun c => c.isAlphanum || c == '_' || c == '-'

def splitParts : List Char → List Char → List String
  | [], current => if current.isEmpty then [] else [String.ofList current.reverse]
  | c :: rest, current =>
    if c = '/' then
      if current.isEmpty then splitParts rest []
      else String.ofList current.reverse :: splitParts rest []
    else splitParts rest (c :: current)

def parts (path : String) : List String :=
  splitParts path.toList []

def plain (path : String) : Bool :=
  path.toList.head? != some '/' && !(parts path).isEmpty &&
    (parts path).all fun part => part != "." && part != ".."

def sharePrefix : List String → List String → Bool
  | one :: ones, other :: others => one == other && sharePrefix ones others
  | _, _ => true

def overlap (one other : String) : Bool :=
  sharePrefix (parts one) (parts other)

def collide (mine theirs : List String) : Bool :=
  mine.any fun path => theirs.any (overlap path)

def threadFault (before : List String) : List String → Option PlanFault
  | [] => none
  | id :: rest =>
    if !named id then some .badName
    else if before.contains id then some .duplicateThread
    else threadFault (id :: before) rest

def seatFault (threads : List String) (before : List String) : List SeatSpec → Option PlanFault
  | [] => none
  | spec :: rest =>
    if !named spec.name then some .badName
    else if spec.name == "user" || spec.name == "coordinator" then some .reservedName
    else if before.contains spec.name then some .duplicateSeat
    else if !threads.contains spec.thread then some .unknownThread
    else if !spec.owns.all plain then some .badPath
    else seatFault threads (spec.name :: before) rest

def Plan.fault (plan : Plan) : Option PlanFault :=
  if !plan.titled then some .noTitle
  else
    match threadFault [] plan.threads with
    | some fault => some fault
    | none => seatFault plan.threads [] plan.seats

def Seat.planned (spec : SeatSpec) : Seat :=
  { name := spec.name
    thread := spec.thread
    needs := spec.needs
    after := spec.after
    owns := spec.owns
    check := spec.check
    pick := none
    said := 0
    spent := 0
    life := .planned }

def Seat.collides (seat other : Seat) : Bool :=
  collide seat.owns other.owns

def Seat.follows (seat other : Seat) : Bool :=
  seat.after.contains other.name

def Seat.apart (seat other : Seat) : Bool :=
  other.life.isEnded || !seat.collides other || seat.follows other || other.follows seat

def release (seats : List Seat) (free : List String) : List String :=
  free ++ (seats.filter fun seat =>
    !free.contains seat.name && seat.after.all free.contains).map (·.name)

def freed (seats : List Seat) : Nat → List String → List String
  | 0, free => free
  | rounds + 1, free => freed seats rounds (release seats free)

def loops (seats : List Seat) : Bool :=
  let free := freed seats seats.length []
  !seats.all fun seat => free.contains seat.name

def clash (before : List Seat) : List Seat → Bool
  | [] => false
  | seat :: rest => (!seat.life.isEnded && !before.all seat.apart) || clash (seat :: before) rest

def fits (seats : List Seat) : Option PlanFault :=
  if !seats.all (fun seat => seat.after.all fun name => seats.any (·.name == name)) then
    some .unknownAfter
  else if loops seats then some .loops
  else if clash [] seats then some .collides
  else none

def covered (profiles : List Profile) (needs : List String) (profile : String) : Bool :=
  match profiles.find? (·.name == profile) with
  | some known => known.covers needs
  | none => false

def Seat.moved (seat : Seat) (spec : SeatSpec) (profiles : List Profile) : Seat :=
  if seat.life.started then { seat with thread := spec.thread }
  else
    let pick :=
      match seat.pick with
      | some pick => if covered profiles spec.needs pick.profile then some pick else none
      | none => none
    let life :=
      match seat.life with
      | .cast profile => if covered profiles spec.needs profile then Life.cast profile else .planned
      | life => life
    { seat with
      thread := spec.thread
      needs := spec.needs
      after := spec.after
      owns := spec.owns
      check := spec.check
      pick := pick
      life := life }

def Seat.woke (seat : Seat) : Except Why Seat :=
  match seat.life with
  | .spawning run => .ok { seat with life := .active run }
  | .active run => .ok { seat with life := .active run }
  | _ => .error .notLive

def Seat.noted (usage : Option Nat) (seat : Seat) : Except Why Seat :=
  match seat.woke with
  | .ok woke => .ok { woke with spent := usage.getD woke.spent }
  | .error why => .error why

def Seat.spoke (seat : Seat) : Except Why Seat :=
  match seat.woke with
  | .ok woke => .ok { woke with said := woke.said + 1 }
  | .error why => .error why

def Seat.spawned (profile : String) (finished : String → Bool) (broke : Bool) (seat : Seat) :
    Except Why Seat :=
  match seat.life with
  | .planned => .error .notCast
  | .cast cast =>
    if cast != profile then .error .wrongProfile
    else if !seat.after.all finished then .error .waits
    else if broke then .error .spent
    else .ok { seat with life := .spawning { profile := profile } }
  | .spawning _ => .error .started
  | .active _ => .error .started
  | .ended _ => .error .ended

def Seat.finished (how : Run → Ended) (usage : Option Nat) (seat : Seat) : Except Why Seat :=
  match seat.life with
  | .spawning run => .ok { seat with life := .ended (how run), spent := usage.getD seat.spent }
  | .active run => .ok { seat with life := .ended (how run), spent := usage.getD seat.spent }
  | _ => .error .notLive

def Seat.concluded (check : Option Bool) (usage : Option Nat) (seat : Seat) : Except Why Seat :=
  if seat.life.live && seat.check && check != some true then .error .unchecked
  else seat.finished (fun run => .done run (check == some true)) usage

def Seat.cancelled (seat : Seat) : Except Why Seat :=
  match seat.life with
  | .ended _ => .error .ended
  | life => .ok { seat with life := .ended life.settle }

def updateFirst (name : String) (f : Seat → Except Why Seat) : List Seat → Except Why (List Seat)
  | [] => .error .unknownSeat
  | seat :: rest =>
    if seat.name == name then
      match f seat with
      | .ok seat' => .ok (seat' :: rest)
      | .error why => .error why
    else
      match updateFirst name f rest with
      | .ok rest' => .ok (seat :: rest')
      | .error why => .error why

def takeNamed (name : String) : List Seat → Option Seat × List Seat
  | [] => (none, [])
  | seat :: rest =>
    if seat.name == name then (some seat, rest)
    else
      let (found, rest') := takeNamed name rest
      (found, seat :: rest')

def reseat (profiles : List Profile) : List SeatSpec → List Seat → List Seat × List Seat
  | [], old => ([], old)
  | spec :: specs, old =>
    let (was, old') := takeNamed spec.name old
    let seat :=
      match was with
      | some seat => seat.moved spec profiles
      | none => Seat.planned spec
    let (rest, left) := reseat profiles specs old'
    (seat :: rest, left)

def Open.find (o : Open) (name : String) : Option Seat :=
  o.seats.find? (·.name == name)

def Open.begin (plan : Plan) : Except Why Open :=
  let seats := plan.seats.map Seat.planned
  match fits seats with
  | some fault => .error (.plan fault)
  | none =>
    .ok
      { threads := plan.threads
        seats := seats
        profiles := []
        decisions := []
        budget := 0
        lead := 0
        posts := 0 }

def Open.touch (o : Open) (name : String) (f : Seat → Except Why Seat) : Except Why Open :=
  match updateFirst name f o.seats with
  | .ok seats => .ok { o with seats := seats }
  | .error why => .error why

def Open.stranded (o : Open) (plan : Plan) : Bool :=
  o.seats.any fun seat =>
    let thread :=
      match plan.seats.find? (·.name == seat.name) with
      | some spec => spec.thread
      | none => seat.thread
    seat.life.started && !plan.threads.contains thread

def Open.replan (o : Open) (plan : Plan) : Except Why Open :=
  match plan.fault with
  | some fault => .error (.plan fault)
  | none =>
    if o.stranded plan then .error (.plan .strands)
    else
      let (seated, left) := reseat o.profiles plan.seats o.seats
      let seats := seated ++ left.filter (·.life.started)
      match fits seats with
      | some fault => .error (.plan fault)
      | none => .ok { o with threads := plan.threads, seats := seats }

def duplicateProfile : List Profile → Bool
  | [] => false
  | profile :: rest => rest.any (·.name == profile.name) || duplicateProfile rest

def Open.pickFault (o : Open) (offer : Offer) (entry : String × Pick) : Option Why :=
  match o.find entry.1 with
  | none => some .unknownSeat
  | some seat =>
    match offer.profiles.find? (·.name == entry.2.profile) with
    | none => some .unknownProfile
    | some profile => if profile.covers seat.needs then none else some .missingTool

def Open.offer (o : Open) (offer : Offer) : Except Why Open :=
  if duplicateProfile offer.profiles then .error .duplicateProfile
  else
    match offer.picks.findSome? (o.pickFault offer) with
    | some why => .error why
    | none =>
      .ok { o with
        profiles := offer.profiles
        seats := o.seats.map fun seat =>
          match offer.picks.lookup seat.name with
          | some pick => { seat with pick := some pick }
          | none => seat }

def Open.castFault (o : Open) (entry : String × String) : Option Why :=
  match o.find entry.1 with
  | none => some .unknownSeat
  | some seat =>
    if seat.life.started then some .started
    else
      match o.profiles.find? (·.name == entry.2) with
      | none => some .unknownProfile
      | some profile => if profile.covers seat.needs then none else some .missingTool

def Open.confirm (o : Open) (cast : List (String × String)) (budget : Option Nat) :
    Except Why Open :=
  if cast.isEmpty && budget.isNone then .error .nothing
  else
    match cast.findSome? o.castFault with
    | some why => .error why
    | none =>
      .ok { o with
        budget := budget.getD o.budget
        seats := o.seats.map fun seat =>
          match cast.lookup seat.name with
          | some profile => { seat with life := .cast profile }
          | none => seat }

def Open.finished (o : Open) (name : String) : Bool :=
  match o.find name with
  | some seat => seat.life.isDone
  | none => false

def Open.spent (o : Open) : Nat :=
  o.seats.foldl (fun sum seat => sum + seat.spent) o.lead

def Open.broke (o : Open) : Bool :=
  0 < o.budget && o.budget ≤ o.spent

def Open.reaches (o : Open) : Actor → Bool
  | .seat name => (o.find name).isSome
  | _ => true

def Open.post (o : Open) (sender receiver : Actor) : Except Why Open :=
  if o.reaches receiver then
    match sender with
    | .seat name =>
      match o.touch name Seat.spoke with
      | .ok o' => .ok { o' with posts := o'.posts + 1 }
      | .error why => .error why
    | _ => .ok { o with posts := o.posts + 1 }
  else .error .unknownSeat

def Open.decided (o : Open) (key : String) : Open :=
  { o with decisions := if o.decisions.contains key then o.decisions else o.decisions ++ [key] }

def Open.decide (o : Open) (sender : Actor) (key : String) (said : Bool) : Except Why Open :=
  if !named key then .error .badKey
  else if !said then .error .nothing
  else
    match sender with
    | .seat name =>
      match o.touch name Seat.woke with
      | .ok o' => .ok (o'.decided key)
      | .error why => .error why
    | _ => .ok (o.decided key)

def Seat.settled (seat : Seat) : Settled :=
  { name := seat.name
    thread := seat.thread
    after := seat.after
    owns := seat.owns
    check := seat.check
    said := seat.said
    spent := seat.spent
    how := seat.life.settle }

def Open.close (o : Open) : Closed :=
  { threads := o.threads
    decisions := o.decisions
    budget := o.budget
    lead := o.lead
    posts := o.posts
    seats := o.seats.map Seat.settled }

def Open.apply (o : Open) (line : Line) : Except Why Open :=
  match line.actor, line.event with
  | .coordinator, .plan plan => o.replan plan
  | .coordinator, .offer offer => o.offer offer
  | .user, .confirm cast budget => o.confirm cast budget
  | .coordinator, .spawn seat profile => o.touch seat (Seat.spawned profile o.finished o.broke)
  | .seat name, .note usage => o.touch name (Seat.noted usage)
  | .coordinator, .note usage => .ok { o with lead := usage.getD o.lead }
  | sender, .post to => o.post sender to
  | sender, .decide key said => o.decide sender key said
  | .seat name, .done check usage => o.touch name (Seat.concluded check usage)
  | .seat name, .fail usage => o.touch name (Seat.finished .failed usage)
  | .user, .cancel seat => o.touch seat Seat.cancelled
  | .coordinator, .cancel seat => o.touch seat Seat.cancelled
  | _, _ => .error .actor

def Swarm.apply : Swarm → Line → Except Why Swarm
  | .closed _, _ => .error .closed
  | .empty, line =>
    match line.event with
    | .plan plan =>
      if line.actor = .coordinator then
        match plan.fault with
        | some fault => .error (.plan fault)
        | none =>
          match Open.begin plan with
          | .ok o => .ok (.opened o)
          | .error why => .error why
      else .error .actor
    | _ => .error .notOpen
  | .opened o, line =>
    match line.event with
    | .close => if line.actor.leads then .ok (.closed o.close) else .error .actor
    | _ =>
      match o.apply line with
      | .ok o' => .ok (.opened o')
      | .error why => .error why

def Swarm.step (s : Swarm) (line : Line) : Swarm :=
  match s.apply line with
  | .ok s' => s'
  | .error _ => s

def Swarm.foldFrom (s : Swarm) (lines : List Line) : Swarm :=
  lines.foldl Swarm.step s

def fold (lines : List Line) : Swarm :=
  Swarm.empty.foldFrom lines

end Tape
