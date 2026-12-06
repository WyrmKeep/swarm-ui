------------------------- MODULE SwarmNaive -------------------------
EXTENDS Swarm

Check(d) ==
    /\ disp[d].phase = "idle"
    /\ swarm.tag = "open"
    /\ \E s \in Seats, p \in Profiles :
        /\ swarm.seats[s] /= Nil
        /\ swarm.seats[s].life = LifeIn("cast", p)
        /\ disp' = [disp EXCEPT ![d] =
            [phase |-> "checked", seat |-> s, profile |-> p, accepted |-> FALSE]]
    /\ KeepTape
    /\ UNCHANGED <<running, starts>>

Act(d) ==
    /\ disp[d].phase = "checked"
    /\ Write(SpawnLine(disp[d].seat, disp[d].profile))
    /\ StartProcess(disp[d].seat)
    /\ disp' = [disp EXCEPT ![d] = IdleDispatcher]
    /\ UNCHANGED coordinatorClosed

NaiveDispatcher == \E d \in Dispatchers : Check(d) \/ Act(d)

NaiveNext == Actions \/ NaiveDispatcher \/ Finished

NaiveSpec == Init /\ [][NaiveNext]_vars

=============================================================================
