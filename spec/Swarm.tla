---------------------------- MODULE Swarm ----------------------------
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS
    Seats, Profiles, Threads, Needs, Covers, Dispatchers,
    User, Coordinator, Nil,
    AdversaryOn, FullAlphabet, ReaperStopsAllEnded

ASSUME
    /\ Seats \cap {User, Coordinator, Nil} = {}
    /\ User /= Coordinator
    /\ Profiles \cap Needs = {}
    /\ \A pair \in Covers : \E p \in Profiles, n \in Needs : pair = {p, n}
    /\ AdversaryOn \in BOOLEAN
    /\ FullAlphabet \in BOOLEAN
    /\ ReaperStopsAllEnded \in BOOLEAN

VARIABLES tape, swarm, running, starts, spawns, lastConfirm, coordinatorClosed, disp

vars == <<tape, swarm, running, starts, spawns, lastConfirm, coordinatorClosed, disp>>

ViewVars == <<swarm, running, starts, spawns, lastConfirm, coordinatorClosed, disp>>

Actors == {User, Coordinator} \cup Seats

LifeStates == {"planned", "cast", "spawning", "active", "done", "failed", "cancelled"}
EndedStates == {"done", "failed", "cancelled"}

PlannedLife == [st |-> "planned", prof |-> Nil]

LifeIn(st, p) == [st |-> st, prof |-> p]

Started(life) == life.st \notin {"planned", "cast"}
Live(life) == life.st \in {"spawning", "active"}
Ended(life) == life.st \in EndedStates

Settle(life) ==
    IF Ended(life)
        THEN life
        ELSE [st |-> "cancelled", prof |-> IF Started(life) THEN life.prof ELSE Nil]

Covering(sw, p, n) == p \in sw.profiles /\ {p, n} \in Covers

PlanSpecs == {Nil} \cup [thread : Threads, need : Needs]

PickMaps == [Seats -> Profiles \cup {Nil}]

PlanEvents ==
    {[kind |-> "plan", threads |-> t, seats |-> f] :
        t \in SUBSET Threads, f \in [Seats -> PlanSpecs]}

BadPlanEvents == {[kind |-> "badplan"]}

OfferEvents ==
    {[kind |-> "offer", profiles |-> P, picks |-> f] :
        P \in SUBSET Profiles, f \in PickMaps}

ConfirmEvents == {[kind |-> "confirm", cast |-> f] : f \in PickMaps}

SpawnEvents == {[kind |-> "spawn", seat |-> s, profile |-> p] : s \in Seats, p \in Profiles}

NoteEvents == {[kind |-> "note"]}

PostEvents == {[kind |-> "post", to |-> a] : a \in Actors}

DoneEvents == {[kind |-> "done"]}

FailEvents == {[kind |-> "fail"]}

CancelEvents == {[kind |-> "cancel", seat |-> s] : s \in Seats}

CloseEvents == {[kind |-> "close"]}

Events ==
    PlanEvents \cup BadPlanEvents \cup OfferEvents \cup ConfirmEvents \cup SpawnEvents
    \cup NoteEvents \cup PostEvents \cup DoneEvents \cup FailEvents \cup CancelEvents
    \cup CloseEvents

Writers(kind) ==
    CASE kind \in {"plan", "badplan", "offer", "spawn"} -> {Coordinator}
      [] kind = "confirm" -> {User}
      [] kind \in {"note", "done", "fail"} -> Seats
      [] kind = "post" -> Actors
      [] kind \in {"cancel", "close"} -> {User, Coordinator}

FullLines == {[by |-> a, e |-> e] : a \in Actors, e \in Events}

PermittedLines == {l \in FullLines : l.by \in Writers(l.e.kind)}

RefusedLine == [by |-> User, e |-> [kind |-> "badplan"]]

EmptySwarm ==
    [tag |-> "empty", threads |-> {}, profiles |-> {}, seats |-> [s \in Seats |-> Nil]]

WellFormed(plan) ==
    \A s \in Seats : plan.seats[s] /= Nil => plan.seats[s].thread \in plan.threads

OpenFrom(plan) ==
    [tag |-> "open", threads |-> plan.threads, profiles |-> {},
     seats |-> [s \in Seats |->
        IF plan.seats[s] = Nil
            THEN Nil
            ELSE [thread |-> plan.seats[s].thread, need |-> plan.seats[s].need,
                  life |-> PlannedLife]]]

Strands(sw, plan) ==
    \E s \in Seats :
        /\ sw.seats[s] /= Nil
        /\ Started(sw.seats[s].life)
        /\ LET home == IF plan.seats[s] = Nil THEN sw.seats[s].thread ELSE plan.seats[s].thread
           IN home \notin plan.threads

Moved(sw, seat, spec) ==
    IF Started(seat.life)
        THEN [seat EXCEPT !.thread = spec.thread]
        ELSE [thread |-> spec.thread, need |-> spec.need,
              life |-> IF seat.life.st = "cast" /\ ~Covering(sw, seat.life.prof, spec.need)
                            THEN PlannedLife
                            ELSE seat.life]

ReplanSeat(sw, plan, s) ==
    IF plan.seats[s] /= Nil
        THEN IF sw.seats[s] = Nil
                THEN [thread |-> plan.seats[s].thread, need |-> plan.seats[s].need,
                      life |-> PlannedLife]
                ELSE Moved(sw, sw.seats[s], plan.seats[s])
        ELSE IF sw.seats[s] /= Nil /\ Started(sw.seats[s].life)
                THEN sw.seats[s]
                ELSE Nil

Replan(sw, plan) ==
    [sw EXCEPT !.threads = plan.threads,
               !.seats = [s \in Seats |-> ReplanSeat(sw, plan, s)]]

OfferValid(sw, offer) ==
    \A s \in Seats :
        offer.picks[s] /= Nil =>
            /\ sw.seats[s] /= Nil
            /\ offer.picks[s] \in offer.profiles
            /\ {offer.picks[s], sw.seats[s].need} \in Covers

ConfirmValid(sw, confirm) ==
    /\ \E s \in Seats : confirm.cast[s] /= Nil
    /\ \A s \in Seats :
        confirm.cast[s] /= Nil =>
            /\ sw.seats[s] /= Nil
            /\ ~Started(sw.seats[s].life)
            /\ Covering(sw, confirm.cast[s], sw.seats[s].need)

CastSeats(sw, confirm) ==
    [sw EXCEPT !.seats = [s \in Seats |->
        IF confirm.cast[s] = Nil
            THEN sw.seats[s]
            ELSE [sw.seats[s] EXCEPT !.life = LifeIn("cast", confirm.cast[s])]]]

SeatLive(sw, s) == sw.seats[s] /= Nil /\ Live(sw.seats[s].life)

MoveLife(sw, s, st) == [sw EXCEPT !.seats[s].life = LifeIn(st, sw.seats[s].life.prof)]

CloseSwarm(sw) ==
    [sw EXCEPT !.tag = "closed",
               !.seats = [s \in Seats |->
                    IF sw.seats[s] = Nil
                        THEN Nil
                        ELSE [sw.seats[s] EXCEPT !.life = Settle(sw.seats[s].life)]]]

ApplyOpen(sw, by, e) ==
    CASE e.kind = "close" ->
            IF by \in {User, Coordinator} THEN CloseSwarm(sw) ELSE Nil
      [] e.kind = "plan" ->
            IF by = Coordinator /\ WellFormed(e) /\ ~Strands(sw, e)
                THEN Replan(sw, e)
                ELSE Nil
      [] e.kind = "offer" ->
            IF by = Coordinator /\ OfferValid(sw, e)
                THEN [sw EXCEPT !.profiles = e.profiles]
                ELSE Nil
      [] e.kind = "confirm" ->
            IF by = User /\ ConfirmValid(sw, e) THEN CastSeats(sw, e) ELSE Nil
      [] e.kind = "spawn" ->
            IF /\ by = Coordinator
               /\ sw.seats[e.seat] /= Nil
               /\ sw.seats[e.seat].life = LifeIn("cast", e.profile)
                THEN MoveLife(sw, e.seat, "spawning")
                ELSE Nil
      [] e.kind = "note" ->
            IF by \in Seats /\ SeatLive(sw, by) THEN MoveLife(sw, by, "active") ELSE Nil
      [] e.kind = "post" ->
            IF /\ (e.to \in Seats => sw.seats[e.to] /= Nil)
               /\ (by \in Seats => SeatLive(sw, by))
                THEN IF by \in Seats THEN MoveLife(sw, by, "active") ELSE sw
                ELSE Nil
      [] e.kind = "done" ->
            IF by \in Seats /\ SeatLive(sw, by) THEN MoveLife(sw, by, "done") ELSE Nil
      [] e.kind = "fail" ->
            IF by \in Seats /\ SeatLive(sw, by) THEN MoveLife(sw, by, "failed") ELSE Nil
      [] e.kind = "cancel" ->
            IF /\ by \in {User, Coordinator}
               /\ sw.seats[e.seat] /= Nil
               /\ ~Ended(sw.seats[e.seat].life)
                THEN [sw EXCEPT !.seats[e.seat].life = Settle(sw.seats[e.seat].life)]
                ELSE Nil
      [] OTHER -> Nil

Apply(sw, line) ==
    IF sw.tag = "closed"
        THEN Nil
        ELSE IF sw.tag = "empty"
            THEN IF line.e.kind = "plan" /\ line.by = Coordinator /\ WellFormed(line.e)
                    THEN OpenFrom(line.e)
                    ELSE Nil
            ELSE ApplyOpen(sw, line.by, line.e)

Accepted(sw, line) == Apply(sw, line) /= Nil

After(sw, line) == IF Apply(sw, line) = Nil THEN sw ELSE Apply(sw, line)

RECURSIVE FoldFrom(_, _)
FoldFrom(sw, lines) ==
    IF lines = <<>> THEN sw ELSE FoldFrom(After(sw, Head(lines)), Tail(lines))

Bump(n) == IF n >= 2 THEN 2 ELSE n + 1

IdleDispatcher == [phase |-> "idle", seat |-> Nil, profile |-> Nil, accepted |-> FALSE]

Init ==
    /\ tape = <<>>
    /\ swarm = EmptySwarm
    /\ running = [s \in Seats |-> 0]
    /\ starts = [s \in Seats |-> 0]
    /\ spawns = [s \in Seats |-> 0]
    /\ lastConfirm = [s \in Seats |-> Nil]
    /\ coordinatorClosed = FALSE
    /\ disp = [d \in Dispatchers |-> IdleDispatcher]

Write(line) ==
    LET result == Apply(swarm, line)
        ok == result /= Nil
    IN /\ tape' = Append(tape, line)
       /\ swarm' = IF ok THEN result ELSE swarm
       /\ lastConfirm' =
            IF ok /\ line.e.kind = "confirm"
                THEN [s \in Seats |->
                        IF line.e.cast[s] = Nil THEN lastConfirm[s] ELSE line.e.cast[s]]
                ELSE lastConfirm
       /\ spawns' =
            IF ok /\ line.e.kind = "spawn"
                THEN [spawns EXCEPT ![line.e.seat] = Bump(@)]
                ELSE spawns

KeepTape == UNCHANGED <<tape, swarm, spawns, lastConfirm, coordinatorClosed>>

AdversaryAnyLine ==
    \E line \in FullLines : Write(line)

AdversaryAcceptedLine ==
    \E line \in FullLines : Accepted(swarm, line) /\ Write(line)

AdversaryRefusedLine == Write(RefusedLine)

Adversary ==
    /\ AdversaryOn
    /\ IF FullAlphabet
        THEN AdversaryAnyLine
        ELSE AdversaryAcceptedLine \/ AdversaryRefusedLine
    /\ UNCHANGED <<running, starts, coordinatorClosed, disp>>

CoordinatorLines ==
    {l \in PermittedLines :
        l.by = Coordinator /\ l.e.kind \in {"plan", "offer", "cancel"}}

UserLines ==
    {l \in PermittedLines : l.by = User /\ l.e.kind \in {"confirm", "cancel", "close"}}

CoordinatorWrites ==
    /\ ~AdversaryOn
    /\ \E line \in CoordinatorLines :
        /\ Accepted(swarm, line)
        /\ Write(line)
    /\ UNCHANGED <<running, starts, coordinatorClosed, disp>>

CoordinatorClose ==
    /\ swarm.tag = "open"
    /\ Write([by |-> Coordinator, e |-> [kind |-> "close"]])
    /\ coordinatorClosed' = TRUE
    /\ UNCHANGED <<running, starts, disp>>

UserWrites ==
    /\ ~AdversaryOn
    /\ \E line \in UserLines :
        /\ Accepted(swarm, line)
        /\ Write(line)
    /\ UNCHANGED <<running, starts, coordinatorClosed, disp>>

WorkerEvents == NoteEvents \cup PostEvents

WorkerWrites(s) ==
    /\ running[s] > 0
    /\ \E e \in WorkerEvents :
        /\ Write([by |-> s, e |-> e])
        /\ UNCHANGED <<running, starts, coordinatorClosed, disp>>

WorkerFinishes(s) ==
    /\ running[s] > 0
    /\ \E e \in DoneEvents \cup FailEvents :
        /\ Write([by |-> s, e |-> e])
        /\ running' = [running EXCEPT ![s] = @ - 1]
        /\ UNCHANGED <<starts, coordinatorClosed, disp>>

WorkerCrashes(s) ==
    /\ running[s] > 0
    /\ running' = [running EXCEPT ![s] = @ - 1]
    /\ KeepTape
    /\ UNCHANGED <<starts, disp>>

SeatEnded(s) ==
    \/ swarm.tag = "closed"
    \/ /\ swarm.tag = "open"
       /\ swarm.seats[s] /= Nil
       /\ Ended(swarm.seats[s].life)

Reapable(s) ==
    \/ swarm.tag = "closed"
    \/ /\ swarm.tag = "open"
       /\ swarm.seats[s] /= Nil
       /\ IF ReaperStopsAllEnded
            THEN Ended(swarm.seats[s].life)
            ELSE swarm.seats[s].life.st = "cancelled"

Reap(s) ==
    /\ running[s] > 0
    /\ Reapable(s)
    /\ running' = [running EXCEPT ![s] = 0]
    /\ KeepTape
    /\ UNCHANGED <<starts, disp>>

StartProcess(s) ==
    /\ running' = [running EXCEPT ![s] = @ + 1]
    /\ starts' = [starts EXCEPT ![s] = Bump(@)]

SpawnLine(s, p) ==
    [by |-> Coordinator, e |-> [kind |-> "spawn", seat |-> s, profile |-> p]]

Claim(d) ==
    /\ disp[d].phase = "idle"
    /\ swarm.tag = "open"
    /\ \E s \in Seats, p \in Profiles :
        /\ Write(SpawnLine(s, p))
        /\ disp' = [disp EXCEPT ![d] =
            [phase |-> "claimed", seat |-> s, profile |-> p,
             accepted |-> Accepted(swarm, SpawnLine(s, p))]]
    /\ UNCHANGED <<running, starts, coordinatorClosed>>

Verify(d) ==
    /\ disp[d].phase = "claimed"
    /\ IF disp[d].accepted
        THEN StartProcess(disp[d].seat)
        ELSE UNCHANGED <<running, starts>>
    /\ disp' = [disp EXCEPT ![d] = IdleDispatcher]
    /\ KeepTape

Forget(d) ==
    /\ disp[d].phase = "claimed"
    /\ disp' = [disp EXCEPT ![d] = IdleDispatcher]
    /\ KeepTape
    /\ UNCHANGED <<running, starts>>

HonestDispatcher == \E d \in Dispatchers : Claim(d) \/ Verify(d) \/ Forget(d)

Actions ==
    \/ Adversary
    \/ CoordinatorWrites
    \/ CoordinatorClose
    \/ UserWrites
    \/ \E s \in Seats : WorkerWrites(s) \/ WorkerFinishes(s) \/ WorkerCrashes(s) \/ Reap(s)

Quiescent ==
    /\ swarm.tag = "closed"
    /\ \A s \in Seats : running[s] = 0
    /\ \A d \in Dispatchers : disp[d].phase = "idle"

Finished == Quiescent /\ UNCHANGED vars

Next == Actions \/ HonestDispatcher \/ Finished

NextWithoutFinish == Actions \/ HonestDispatcher

Fairness == \A s \in Seats : WF_vars(Reap(s))

Spec == Init /\ [][Next]_vars /\ Fairness

FairCloseSpec == Spec /\ WF_vars(CoordinatorClose)

SafetySpec == Init /\ [][Next]_vars

StrictSpec == Init /\ [][NextWithoutFinish]_vars

Present == {s \in Seats : swarm.seats[s] /= Nil}

CountIn(st) == Cardinality({s \in Present : swarm.seats[s].life.st = st})

LifeShape(life) ==
    /\ life.st \in LifeStates
    /\ CASE life.st = "planned" -> life.prof = Nil
         [] life.st = "cancelled" -> life.prof \in Profiles \cup {Nil}
         [] OTHER -> life.prof \in Profiles

SeatSet == [thread : Threads, need : Needs, life : [st : LifeStates, prof : Profiles \cup {Nil}]]

TypeOK ==
    /\ tape \in Seq(FullLines)
    /\ swarm \in [tag : {"empty", "open", "closed"},
                  threads : SUBSET Threads,
                  profiles : SUBSET Profiles,
                  seats : [Seats -> {Nil} \cup SeatSet]]
    /\ \A s \in Present : LifeShape(swarm.seats[s].life)
    /\ running \in [Seats -> Nat]
    /\ starts \in [Seats -> 0..2]
    /\ spawns \in [Seats -> 0..2]
    /\ lastConfirm \in [Seats -> Profiles \cup {Nil}]
    /\ coordinatorClosed \in BOOLEAN
    /\ disp \in [Dispatchers -> [phase : {"idle", "claimed", "checked"},
                                 seat : Seats \cup {Nil},
                                 profile : Profiles \cup {Nil},
                                 accepted : BOOLEAN]]

TagShape ==
    /\ swarm.tag = "empty" => swarm.threads = {} /\ swarm.profiles = {} /\ Present = {}
    /\ swarm.tag = "empty" => coordinatorClosed = FALSE

Homes ==
    swarm.tag /= "empty" => \A s \in Present : swarm.seats[s].thread \in swarm.threads

Replay == swarm = FoldFrom(EmptySwarm, tape)

Conservation ==
    CountIn("planned") + CountIn("cast") + CountIn("spawning") + CountIn("active")
    + CountIn("done") + CountIn("failed") + CountIn("cancelled") = Cardinality(Present)

ClosedHasNoLiveSeat ==
    swarm.tag = "closed" => \A s \in Present : Ended(swarm.seats[s].life)

HasRun(s) == s \in Present /\ Started(swarm.seats[s].life) /\ swarm.seats[s].life.prof /= Nil

Consent ==
    \A s \in Seats :
        /\ HasRun(s) => lastConfirm[s] = swarm.seats[s].life.prof
        /\ (s \in Present /\ swarm.seats[s].life.st = "cast")
            => lastConfirm[s] = swarm.seats[s].life.prof

OneAcceptedSpawnPerSeat == \A s \in Seats : spawns[s] <= 1

SpawnCountMatchesRuns == \A s \in Seats : (spawns[s] = 1) <=> HasRun(s)

AtMostOneProcessPerSeat == \A s \in Seats : starts[s] <= 1 /\ running[s] <= 1

ProcessBackedBySpawn == \A s \in Seats : starts[s] <= spawns[s] /\ (running[s] > 0 => spawns[s] >= 1)

Last(lines) == lines[Len(lines)]

Appended == tape' /= tape /\ tape' = Append(tape, Last(tape'))

LifeMoves(old, new) ==
    /\ <<old.st, new.st>> \in
        {<<"planned", "planned">>, <<"planned", "cast">>, <<"planned", "cancelled">>,
         <<"cast", "cast">>, <<"cast", "planned">>, <<"cast", "spawning">>,
         <<"cast", "cancelled">>,
         <<"spawning", "spawning">>, <<"spawning", "active">>, <<"spawning", "done">>,
         <<"spawning", "failed">>, <<"spawning", "cancelled">>,
         <<"active", "active">>, <<"active", "done">>, <<"active", "failed">>,
         <<"active", "cancelled">>,
         <<"done", "done">>, <<"failed", "failed">>, <<"cancelled", "cancelled">>}
    /\ Started(old) => new.prof = old.prof
    /\ Ended(old) => new = old
    /\ (new.st = "cancelled" /\ old.st \in {"planned", "cast"}) => new.prof = Nil

LifeOnlyMovesForward ==
    [][ /\ swarm.tag = "closed" => swarm' = swarm
        /\ swarm.tag = "empty" =>
            \A s \in Seats : swarm'.seats[s] /= Nil => swarm'.seats[s].life = PlannedLife
        /\ swarm.tag = "open" =>
            \A s \in Seats :
                swarm.seats[s] /= Nil =>
                    IF swarm'.seats[s] = Nil
                        THEN ~Started(swarm.seats[s].life)
                        ELSE LifeMoves(swarm.seats[s].life, swarm'.seats[s].life)
        /\ swarm.tag = "open" =>
            \A s \in Seats :
                (swarm.seats[s] = Nil /\ swarm'.seats[s] /= Nil)
                    => swarm'.seats[s].life = PlannedLife
        /\ (swarm.tag = "open" /\ swarm'.tag = "open" /\ swarm' /= swarm) =>
            \A s \in Seats :
                (swarm.seats[s] /= Nil /\ swarm'.seats[s] /= Nil
                    /\ swarm.seats[s].life.st = "cast" /\ swarm'.seats[s].life.st = "planned")
                    => (Appended /\ Last(tape').e.kind = "plan")
      ]_vars

EndedStaysEnded ==
    [][ \A s \in Seats :
            (swarm.tag /= "empty" /\ swarm.seats[s] /= Nil /\ Ended(swarm.seats[s].life))
                => /\ swarm'.seats[s] /= Nil
                   /\ swarm'.seats[s].life = swarm.seats[s].life
      ]_vars

StartedSeatsNeverLeave ==
    [][ swarm.tag /= "empty" =>
            \A s \in Seats :
                (swarm.seats[s] /= Nil /\ Started(swarm.seats[s].life)) => swarm'.seats[s] /= Nil
      ]_vars

SeatCountsConserved ==
    [][ swarm.tag /= "empty" =>
            /\ (swarm'.tag = "closed" \/ ~(Appended /\ Last(tape').e.kind = "plan")) =>
                Present' = Present
            /\ CountIn("done")' + CountIn("failed")' + CountIn("cancelled")'
                >= CountIn("done") + CountIn("failed") + CountIn("cancelled")
      ]_vars

OnlyTheTableMoves ==
    [][ swarm' /= swarm => (Appended /\ swarm' = Apply(swarm, Last(tape'))) ]_vars

ConfirmsOnlyByUser ==
    [][ lastConfirm' /= lastConfirm =>
            /\ Appended
            /\ Last(tape').by = User
            /\ Last(tape').e.kind = "confirm"
            /\ Accepted(swarm, Last(tape'))
      ]_vars

SpawnsOnlyByCoordinator ==
    [][ spawns' /= spawns =>
            /\ Appended
            /\ Last(tape').by = Coordinator
            /\ Last(tape').e.kind = "spawn"
            /\ Accepted(swarm, Last(tape'))
      ]_vars

ProcessesNeverTouchTheFold ==
    [][ (running' /= running /\ ~Appended) => swarm' = swarm ]_vars

EndedSeatProcessStops ==
    \A s \in Seats : (running[s] > 0 /\ SeatEnded(s)) ~> (running[s] = 0)

Silent == \A s \in Seats : running[s] = 0

ClosedSwarmGoesQuiet == (swarm.tag = "closed") ~> []Silent

CoordinatorCloseGoesQuiet ==
    (<>coordinatorClosed) => (<>(swarm.tag = "closed") /\ <>[]Silent)

OpenSwarmEventuallyCloses == (swarm.tag = "open") ~> (swarm.tag = "closed")

OpenSwarmGoesQuiet == (swarm.tag = "open") ~> []Silent

Symmetry ==
    Permutations(Seats) \cup Permutations(Dispatchers) \cup Permutations(Threads)

=============================================================================
