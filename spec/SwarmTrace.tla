---------------------------- MODULE SwarmTrace ----------------------------
EXTENDS Swarm

CONSTANT Trace

VARIABLE pc

NoSymmetry == {}

TraceVars == <<vars, pc>>

NoProcessChange == UNCHANGED <<running, starts, coordinatorClosed, disp>>

TapeLine(step) == Write(step.line) /\ NoProcessChange

ClaimStep(step) ==
    /\ ClaimLine(step.dispatcher, step.line.e.seat, step.line.e.profile)
    /\ disp'[step.dispatcher].accepted = step.accepted

StartStep(step) ==
    \E d \in Dispatchers :
        /\ disp[d].seat = step.seat
        /\ Verify(d)
        /\ running'[step.seat] = running[step.seat] + 1

FinishStep(step) == FinishWith(step.line.by, step.line.e)

CrashStep(step) == WorkerCrashes(step.seat)

ReapStep(step) == Reap(step.seat)

Replayed(step) ==
    \/ step.op = "write" /\ TapeLine(step)
    \/ step.op = "claim" /\ ClaimStep(step)
    \/ step.op = "start" /\ StartStep(step)
    \/ step.op = "finish" /\ FinishStep(step)
    \/ step.op = "crash" /\ CrashStep(step)
    \/ step.op = "reap" /\ ReapStep(step)

Consumed == pc > Len(Trace)

TraceInit == Init /\ pc = 1

TraceNext == /\ ~Consumed /\ Replayed(Trace[pc]) /\ pc' = pc + 1

TraceSpec == TraceInit /\ [][TraceNext \/ (Consumed /\ UNCHANGED TraceVars)]_TraceVars

=============================================================================
