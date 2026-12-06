---------------------------- MODULE Swarm ----------------------------
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS
    Seats, Profiles, Threads, Needs, Covers, Dispatchers, Paths, Costs, Budgets, Keys,
    User, Coordinator, Nil,
    AdversaryOn, FullAlphabet, ReaperStopsAllEnded, OrderingOn, ChecksOn

ASSUME
    /\ Seats \cap {User, Coordinator, Nil} = {}
    /\ User /= Coordinator
    /\ Profiles \cap Needs = {}
    /\ \A pair \in Covers : \E p \in Profiles, n \in Needs : pair = {p, n}
    /\ AdversaryOn \in BOOLEAN
    /\ FullAlphabet \in BOOLEAN
    /\ ReaperStopsAllEnded \in BOOLEAN
    /\ OrderingOn \in BOOLEAN
    /\ ChecksOn \in BOOLEAN
    /\ Costs \subseteq Nat
    /\ Budgets \subseteq Nat
    /\ Nil \notin Keys

VARIABLES tape, swarm, running, starts, spawns, lastConfirm, coordinatorClosed, disp

vars == <<tape, swarm, running, starts, spawns, lastConfirm, coordinatorClosed, disp>>

ViewVars == <<swarm, running, starts, spawns, lastConfirm, coordinatorClosed, disp>>

Actors == {User, Coordinator} \cup Seats

LifeStates == {"planned", "cast", "spawning", "active", "done", "failed", "cancelled"}
EndedStates == {"done", "failed", "cancelled"}
UnstartedStates == {"planned", "cast"}
LiveStates == {"spawning", "active"}

LifeIn(st, p) == [st |-> st, prof |-> p, proved |-> FALSE]

PlannedLife == LifeIn("planned", Nil)

Started(life) == life.st \notin UnstartedStates
Live(life) == life.st \in LiveStates
Ended(life) == life.st \in EndedStates

Settle(life) ==
    IF Ended(life)
        THEN life
        ELSE LifeIn("cancelled", IF Started(life) THEN life.prof ELSE Nil)

Covering(sw, p, n) == p \in sw.profiles /\ {p, n} \in Covers

Afters == IF OrderingOn THEN SUBSET Seats ELSE {{}}

Proofs == IF ChecksOn THEN BOOLEAN ELSE {FALSE}

Reported == {Nil} \cup Costs

Stated == {Nil} \cup Budgets

Unspent == 0

NoBudget == 0

Totals == {Unspent} \cup Costs

PlanSpecs ==
    {Nil} \cup [thread : Threads, need : Needs, after : Afters, owns : SUBSET Paths, check : Proofs]

PickMaps == [Seats -> Profiles \cup {Nil}]

PlanEvents ==
    {[kind |-> "plan", threads |-> t, seats |-> f] :
        t \in SUBSET Threads, f \in [Seats -> PlanSpecs]}

BadPlanEvents == {[kind |-> "badplan"]}

OfferEvents ==
    {[kind |-> "offer", profiles |-> P, picks |-> f] :
        P \in SUBSET Profiles, f \in PickMaps}

ConfirmEvents == {[kind |-> "confirm", cast |-> f, budget |-> b] : f \in PickMaps, b \in Stated}

SpawnEvents == {[kind |-> "spawn", seat |-> s, profile |-> p] : s \in Seats, p \in Profiles}

NoteEvents == {[kind |-> "note", usage |-> u] : u \in Reported}

PostEvents == {[kind |-> "post", to |-> a] : a \in Actors}

DecideEvents == {[kind |-> "decide", key |-> k, blank |-> b] : k \in Keys \cup {Nil}, b \in BOOLEAN}

DoneEvents == {[kind |-> "done", proved |-> c, usage |-> u] : c \in Proofs, u \in Reported}

FailEvents == {[kind |-> "fail", usage |-> u] : u \in Reported}

CancelEvents == {[kind |-> "cancel", seat |-> s] : s \in Seats}

CloseEvents == {[kind |-> "close"]}

Events ==
    PlanEvents \cup BadPlanEvents \cup OfferEvents \cup ConfirmEvents \cup SpawnEvents
    \cup NoteEvents \cup PostEvents \cup DecideEvents \cup DoneEvents \cup FailEvents
    \cup CancelEvents \cup CloseEvents

Writers(kind) ==
    CASE kind \in {"plan", "badplan", "offer", "spawn"} -> {Coordinator}
      [] kind = "confirm" -> {User}
      [] kind = "note" -> Seats \cup {Coordinator}
      [] kind \in {"done", "fail"} -> Seats
      [] kind \in {"post", "decide"} -> Actors
      [] kind \in {"cancel", "close"} -> {User, Coordinator}

FullLines == {[by |-> a, e |-> e] : a \in Actors, e \in Events}

PermittedLines == {l \in FullLines : l.by \in Writers(l.e.kind)}

RefusedLine == [by |-> User, e |-> [kind |-> "badplan"]]

WellFormedPlanEvents ==
    UNION {[kind : {"plan"}, threads : {t},
            seats : [Seats -> {Nil} \cup [thread : t, need : Needs, after : Afters,
                                          owns : SUBSET Paths, check : Proofs]]] :
        t \in SUBSET Threads}

GoodDecideEvents == {[kind |-> "decide", key |-> k, blank |-> FALSE] : k \in Keys}

EmptySwarm ==
    [tag |-> "empty", threads |-> {}, profiles |-> {}, seats |-> [s \in Seats |-> Nil],
     budget |-> NoBudget, lead |-> Unspent, decisions |-> [k \in Keys |-> Nil]]

WellFormed(plan) ==
    \A s \in Seats : plan.seats[s] /= Nil => plan.seats[s].thread \in plan.threads

SeatFrom(spec) ==
    [thread |-> spec.thread, need |-> spec.need, after |-> spec.after, owns |-> spec.owns,
     check |-> spec.check, usage |-> Unspent, life |-> PlannedLife]

PlannedSeats(plan) ==
    [s \in Seats |-> IF plan.seats[s] = Nil THEN Nil ELSE SeatFrom(plan.seats[s])]

OpenFrom(plan) ==
    [EmptySwarm EXCEPT !.tag = "open", !.threads = plan.threads, !.seats = PlannedSeats(plan)]

Named(seats) == {s \in Seats : seats[s] /= Nil}

Colliding(one, other) == one.owns \cap other.owns /= {}

RECURSIVE Unblocked(_, _)
Unblocked(seats, free) ==
    LET next == free \cup {s \in Named(seats) : seats[s].after \subseteq free}
    IN IF next = free THEN free ELSE Unblocked(seats, next)

KnownAfter(seats) == ~OrderingOn \/ \A s \in Named(seats) : seats[s].after \subseteq Named(seats)

NoLoops(seats) == ~OrderingOn \/ Unblocked(seats, {}) = Named(seats)

NoCollisions(seats) ==
    Paths = {} \/ \A s, t \in Named(seats) :
        (/\ s /= t
         /\ ~Ended(seats[s].life)
         /\ ~Ended(seats[t].life)
         /\ Colliding(seats[s], seats[t]))
            => (t \in seats[s].after \/ s \in seats[t].after)

Fits(seats) ==
    /\ KnownAfter(seats)
    /\ NoLoops(seats)
    /\ NoCollisions(seats)

Strands(sw, plan) ==
    \E s \in Seats :
        /\ sw.seats[s] /= Nil
        /\ Started(sw.seats[s].life)
        /\ LET home == IF plan.seats[s] = Nil THEN sw.seats[s].thread ELSE plan.seats[s].thread
           IN home \notin plan.threads

Moved(sw, seat, spec) ==
    IF Started(seat.life)
        THEN [seat EXCEPT !.thread = spec.thread]
        ELSE [seat EXCEPT !.thread = spec.thread, !.need = spec.need, !.after = spec.after,
                          !.owns = spec.owns, !.check = spec.check,
                          !.life = IF seat.life.st = "cast" /\ ~Covering(sw, seat.life.prof, spec.need)
                                        THEN PlannedLife
                                        ELSE seat.life]

ReplanSeat(sw, plan, s) ==
    IF plan.seats[s] /= Nil
        THEN IF sw.seats[s] = Nil
                THEN SeatFrom(plan.seats[s])
                ELSE Moved(sw, sw.seats[s], plan.seats[s])
        ELSE IF sw.seats[s] /= Nil /\ Started(sw.seats[s].life)
                THEN sw.seats[s]
                ELSE Nil

ReplanSeats(sw, plan) == [s \in Seats |-> ReplanSeat(sw, plan, s)]

OfferValid(sw, offer) ==
    \A s \in Seats :
        offer.picks[s] /= Nil =>
            /\ sw.seats[s] /= Nil
            /\ offer.picks[s] \in offer.profiles
            /\ {offer.picks[s], sw.seats[s].need} \in Covers

ConfirmValid(sw, confirm) ==
    /\ \/ \E s \in Seats : confirm.cast[s] /= Nil
       \/ confirm.budget /= Nil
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

WithBudget(sw, budget) == IF budget = Nil THEN sw ELSE [sw EXCEPT !.budget = budget]

SeatLive(sw, s) == sw.seats[s] /= Nil /\ Live(sw.seats[s].life)

MoveLife(sw, s, st) == [sw EXCEPT !.seats[s].life = LifeIn(st, sw.seats[s].life.prof)]

MarkDone(sw, s, proved) ==
    [sw EXCEPT !.seats[s].life = [LifeIn("done", sw.seats[s].life.prof) EXCEPT !.proved = proved]]

Report(sw, s, usage) == IF usage = Nil THEN sw ELSE [sw EXCEPT !.seats[s].usage = usage]

Decided(sw, key, by) == [sw EXCEPT !.decisions[key] = by]

DoneSeats(sw) == {s \in Seats : sw.seats[s] /= Nil /\ sw.seats[s].life.st = "done"}

RECURSIVE Spend(_, _)
Spend(sw, rest) ==
    IF rest = {}
        THEN Unspent
        ELSE LET s == CHOOSE x \in rest : TRUE
                 own == IF sw.seats[s] = Nil THEN Unspent ELSE sw.seats[s].usage
             IN own + Spend(sw, rest \ {s})

Spent(sw) == sw.lead + Spend(sw, Seats)

Broke(sw) == sw.budget > NoBudget /\ Spent(sw) >= sw.budget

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
                THEN LET seats == ReplanSeats(sw, e)
                     IN IF Fits(seats) THEN [sw EXCEPT !.threads = e.threads, !.seats = seats] ELSE Nil
                ELSE Nil
      [] e.kind = "offer" ->
            IF by = Coordinator /\ OfferValid(sw, e)
                THEN [sw EXCEPT !.profiles = e.profiles]
                ELSE Nil
      [] e.kind = "confirm" ->
            IF by = User /\ ConfirmValid(sw, e) THEN WithBudget(CastSeats(sw, e), e.budget) ELSE Nil
      [] e.kind = "spawn" ->
            IF /\ by = Coordinator
               /\ sw.seats[e.seat] /= Nil
               /\ sw.seats[e.seat].life = LifeIn("cast", e.profile)
               /\ sw.seats[e.seat].after \subseteq DoneSeats(sw)
               /\ ~Broke(sw)
                THEN MoveLife(sw, e.seat, "spawning")
                ELSE Nil
      [] e.kind = "note" ->
            IF by = Coordinator
                THEN [sw EXCEPT !.lead = IF e.usage = Nil THEN sw.lead ELSE e.usage]
                ELSE IF by \in Seats /\ SeatLive(sw, by)
                    THEN Report(MoveLife(sw, by, "active"), by, e.usage)
                    ELSE Nil
      [] e.kind = "post" ->
            IF /\ (e.to \in Seats => sw.seats[e.to] /= Nil)
               /\ (by \in Seats => SeatLive(sw, by))
                THEN IF by \in Seats THEN MoveLife(sw, by, "active") ELSE sw
                ELSE Nil
      [] e.kind = "decide" ->
            IF /\ e.key \in Keys
               /\ ~e.blank
               /\ (by \in Seats => SeatLive(sw, by))
                THEN Decided(IF by \in Seats THEN MoveLife(sw, by, "active") ELSE sw, e.key, by)
                ELSE Nil
      [] e.kind = "done" ->
            IF /\ by \in Seats
               /\ SeatLive(sw, by)
               /\ (sw.seats[by].check => e.proved)
                THEN Report(MarkDone(sw, by, e.proved), by, e.usage)
                ELSE Nil
      [] e.kind = "fail" ->
            IF by \in Seats /\ SeatLive(sw, by)
                THEN Report(MoveLife(sw, by, "failed"), by, e.usage)
                ELSE Nil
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
            THEN IF /\ line.e.kind = "plan"
                    /\ line.by = Coordinator
                    /\ WellFormed(line.e)
                    /\ Fits(PlannedSeats(line.e))
                    THEN OpenFrom(line.e)
                    ELSE Nil
            ELSE ApplyOpen(sw, line.by, line.e)

Accepted(sw, line) == Apply(sw, line) /= Nil

After(sw, line) ==
    LET result == Apply(sw, line)
    IN IF result = Nil THEN sw ELSE result

Eligible(sw, kind) == {a \in Writers(kind) : a \in Seats => SeatLive(sw, a)}

LinesOf(sw, kind, events) == [by : Eligible(sw, kind), e : events]

OpenCandidates(sw) ==
    LinesOf(sw, "plan", WellFormedPlanEvents) \cup LinesOf(sw, "offer", OfferEvents)
    \cup LinesOf(sw, "confirm", ConfirmEvents) \cup LinesOf(sw, "spawn", SpawnEvents)
    \cup LinesOf(sw, "note", NoteEvents) \cup LinesOf(sw, "post", PostEvents)
    \cup LinesOf(sw, "decide", GoodDecideEvents) \cup LinesOf(sw, "done", DoneEvents)
    \cup LinesOf(sw, "fail", FailEvents) \cup LinesOf(sw, "cancel", CancelEvents)
    \cup LinesOf(sw, "close", CloseEvents)

Candidates(sw) ==
    CASE sw.tag = "open" -> OpenCandidates(sw)
      [] sw.tag = "empty" -> LinesOf(sw, "plan", WellFormedPlanEvents)
      [] OTHER -> {}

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

Written(line, result) ==
    LET ok == result /= Nil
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

Write(line) == Written(line, Apply(swarm, line))

KeepTape == UNCHANGED <<tape, swarm, spawns, lastConfirm, coordinatorClosed>>

AdversaryAnyLine ==
    \E line \in FullLines : Write(line)

Visible(line, result) == result /= swarm \/ line.e.kind \in {"confirm", "spawn"}

AdversaryAcceptedLine ==
    \E line \in Candidates(swarm) :
        LET result == Apply(swarm, line)
        IN /\ result /= Nil
           /\ Visible(line, result)
           /\ Written(line, result)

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

WorkerEvents == NoteEvents \cup PostEvents \cup DecideEvents

WorkerWrites(s) ==
    /\ running[s] > 0
    /\ \E e \in WorkerEvents :
        /\ Write([by |-> s, e |-> e])
        /\ UNCHANGED <<running, starts, coordinatorClosed, disp>>

FinishWith(s, e) ==
    /\ running[s] > 0
    /\ Write([by |-> s, e |-> e])
    /\ running' = [running EXCEPT ![s] = @ - 1]
    /\ UNCHANGED <<starts, coordinatorClosed, disp>>

WorkerFinishes(s) == \E e \in DoneEvents \cup FailEvents : FinishWith(s, e)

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

ClaimLine(d, s, p) ==
    /\ disp[d].phase = "idle"
    /\ Write(SpawnLine(s, p))
    /\ disp' = [disp EXCEPT ![d] =
        [phase |-> "claimed", seat |-> s, profile |-> p,
         accepted |-> Accepted(swarm, SpawnLine(s, p))]]
    /\ UNCHANGED <<running, starts, coordinatorClosed>>

Claim(d) ==
    /\ swarm.tag = "open"
    /\ \E s \in Seats, p \in Profiles : ClaimLine(d, s, p)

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

EndedCount == Cardinality({s \in Present : Ended(swarm.seats[s].life)})

LifeShape(life) ==
    /\ life.st \in LifeStates
    /\ life.proved \in BOOLEAN
    /\ life.proved => life.st = "done"
    /\ CASE life.st = "planned" -> life.prof = Nil
         [] life.st = "cancelled" -> life.prof \in Profiles \cup {Nil}
         [] OTHER -> life.prof \in Profiles

SeatSet ==
    [thread : Threads, need : Needs, after : SUBSET Seats, owns : SUBSET Paths, check : BOOLEAN,
     usage : Totals, life : [st : LifeStates, prof : Profiles \cup {Nil}, proved : BOOLEAN]]

TypeOK ==
    /\ tape \in Seq(FullLines)
    /\ swarm \in [tag : {"empty", "open", "closed"},
                  threads : SUBSET Threads,
                  profiles : SUBSET Profiles,
                  seats : [Seats -> {Nil} \cup SeatSet],
                  budget : {NoBudget} \cup Budgets,
                  lead : Totals,
                  decisions : [Keys -> Actors \cup {Nil}]]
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

CandidatesComplete == \A line \in FullLines : Accepted(swarm, line) => line \in Candidates(swarm)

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

Order ==
    \A s \in Seats : HasRun(s) => swarm.seats[s].after \subseteq DoneSeats(swarm)

Apart ==
    \A s, t \in Present :
        (s /= t /\ Live(swarm.seats[s].life) /\ Live(swarm.seats[t].life))
            => ~Colliding(swarm.seats[s], swarm.seats[t])

Proof ==
    \A s \in Present :
        (swarm.seats[s].life.st = "done" /\ swarm.seats[s].check) => swarm.seats[s].life.proved

Last(lines) == lines[Len(lines)]

Appended == Len(tape') = Len(tape) + 1 /\ tape' = Append(tape, Last(tape'))

AppendsKind(kind) == Len(tape') > 0 /\ Last(tape').e.kind = kind /\ Appended

LifeSteps ==
    {<<"planned", "planned">>, <<"planned", "cast">>, <<"planned", "cancelled">>,
     <<"cast", "cast">>, <<"cast", "planned">>, <<"cast", "spawning">>,
     <<"cast", "cancelled">>,
     <<"spawning", "spawning">>, <<"spawning", "active">>, <<"spawning", "done">>,
     <<"spawning", "failed">>, <<"spawning", "cancelled">>,
     <<"active", "active">>, <<"active", "done">>, <<"active", "failed">>,
     <<"active", "cancelled">>,
     <<"done", "done">>, <<"failed", "failed">>, <<"cancelled", "cancelled">>}

LifeMoves(old, new) ==
    /\ <<old.st, new.st>> \in LifeSteps
    /\ Started(old) => new.prof = old.prof
    /\ Ended(old) => new = old
    /\ (new.st = "cancelled" /\ old.st \in UnstartedStates) => new.prof = Nil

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
                    => AppendsKind("plan")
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
            /\ (swarm'.tag = "closed" \/ ~AppendsKind("plan")) =>
                Present' = Present
            /\ EndedCount' >= EndedCount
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

StartedSeatsKeepTheirTerms ==
    [][ swarm.tag /= "empty" =>
            \A s \in Seats :
                (swarm.seats[s] /= Nil /\ Started(swarm.seats[s].life)) =>
                    /\ swarm'.seats[s] /= Nil
                    /\ swarm'.seats[s].need = swarm.seats[s].need
                    /\ swarm'.seats[s].after = swarm.seats[s].after
                    /\ swarm'.seats[s].owns = swarm.seats[s].owns
                    /\ swarm'.seats[s].check = swarm.seats[s].check
      ]_vars

BudgetGate ==
    [][ (AppendsKind("spawn") /\ Accepted(swarm, Last(tape'))) => ~Broke(swarm) ]_vars

BudgetOnlyByUser ==
    [][ swarm'.budget /= swarm.budget =>
            /\ Appended
            /\ Last(tape').by = User
            /\ Last(tape').e.kind = "confirm"
            /\ Accepted(swarm, Last(tape'))
      ]_vars

UsageOnlyByItsOwner ==
    [][ /\ swarm'.lead /= swarm.lead =>
            /\ Appended
            /\ Last(tape').by = Coordinator
            /\ Last(tape').e.kind = "note"
        /\ \A s \in Seats :
            (swarm.seats[s] /= Nil /\ swarm'.seats[s] /= Nil
                /\ swarm'.seats[s].usage /= swarm.seats[s].usage)
                => (Appended /\ Last(tape').by = s)
      ]_vars

OnlyGoodDecisions ==
    [][ swarm'.decisions /= swarm.decisions =>
            /\ Appended
            /\ Last(tape').e.kind = "decide"
            /\ ~Last(tape').e.blank
            /\ Last(tape').e.key \in Keys
            /\ swarm'.decisions[Last(tape').e.key] = Last(tape').by
      ]_vars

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
    \cup Permutations(Paths) \cup Permutations(Keys)

=============================================================================
