#!/usr/bin/env bash
set -u

here=$(cd "$(dirname "$0")" && pwd)
jar=${TLA2TOOLS:-$HOME/.local/share/tla2tools/tla2tools.jar}
work=${TLC_WORK:-/tmp/tlc-swarm}/mutants
mkdir -p "$work"
failures=0
all_started=$SECONDS

write_config() {
    file=$1
    specification=$2
    invariants=$3
    properties=$4
    {
        echo "SPECIFICATION $specification"
        echo "CONSTANTS"
        echo "    Seats = {a, b}"
        echo "    Profiles = {p, q}"
        echo "    Threads = {x}"
        echo "    Needs = {basic}"
        echo "    Covers = {{p, basic}, {q, basic}}"
        echo "    Dispatchers = {d1}"
        echo "    User = user"
        echo "    Coordinator = coordinator"
        echo "    Nil = nil"
        echo "    AdversaryOn = TRUE"
        echo "    FullAlphabet = FALSE"
        echo "    ReaperStopsAllEnded = TRUE"
        echo "INVARIANTS"
        for item in $invariants; do
            echo "    $item"
        done
        if [ -n "$properties" ]; then
            echo "PROPERTIES"
            for item in $properties; do
                echo "    $item"
            done
        fi
        echo "VIEW ViewVars"
    } > "$file"
}

mutant() {
    name=$1
    specification=$2
    invariants=$3
    properties=$4
    marker=$5
    shift 5
    dir="$work/$name"
    started=$SECONDS
    rm -rf "$dir"
    mkdir -p "$dir"
    sed "$@" "$here/Swarm.tla" > "$dir/Swarm.tla"
    if cmp -s "$here/Swarm.tla" "$dir/Swarm.tla"; then
        printf 'FAIL  %-22s the mutation changed nothing\n' "$name"
        failures=$((failures + 1))
        return
    fi
    write_config "$dir/Swarm.cfg" "$specification" "$invariants" "$properties"
    java -XX:+UseParallelGC -cp "$jar" tlc2.TLC -workers auto -cleanup \
        -metadir "$dir/states" -config "$dir/Swarm.cfg" "$dir/Swarm.tla" > "$dir/out" 2>&1
    code=$?
    seconds=$((SECONDS - started))
    if grep -q -e "$marker" "$dir/out"; then
        printf 'ok    %-22s caught by %-34s exit %-3s %4ss\n' "$name" "$invariants $properties" "$code" "$seconds"
    else
        printf 'FAIL  %-22s survived %s (exit %s) see %s\n' "$name" "$invariants$properties" "$code" "$dir/out"
        failures=$((failures + 1))
    fi
}

spawn_guard='s/\/\\ sw.seats\[e.seat\].life = LifeIn("cast", e.profile)/\/\\ sw.seats[e.seat].life.st \\in {"cast", "spawning"}/'
spawn_effect='s/THEN MoveLife(sw, e.seat, "spawning")/THEN [sw EXCEPT !.seats[e.seat].life = LifeIn("spawning", e.profile)]/'
spawn_any_cast='s/\/\\ sw.seats\[e.seat\].life = LifeIn("cast", e.profile)/\/\\ sw.seats[e.seat].life.st = "cast"/'

mutant spawn-wrong-profile SafetySpec "TypeOK Consent" "" \
    "Invariant Consent is violated" -e "$spawn_any_cast" -e "$spawn_effect"
mutant spawn-twice SafetySpec "TypeOK OneAcceptedSpawnPerSeat" "" \
    "Invariant OneAcceptedSpawnPerSeat is violated" -e "$spawn_guard"
mutant spawn-twice-two-processes SafetySpec "TypeOK AtMostOneProcessPerSeat" "" \
    "Invariant AtMostOneProcessPerSeat is violated" -e "$spawn_guard"
mutant close-keeps-live-seats SafetySpec "TypeOK ClosedHasNoLiveSeat" "" \
    "Invariant ClosedHasNoLiveSeat is violated" \
    -e 's/ELSE \[sw.seats\[s\] EXCEPT !.life = Settle(sw.seats\[s\].life)\]\]\]/ELSE sw.seats[s]]]/'
mutant close-settles-ended SafetySpec "TypeOK" "EndedStaysEnded" \
    "Action property EndedStaysEnded is violated" -e 's/^    IF Ended(life)$/    IF FALSE/'
mutant replan-drops-started SafetySpec "TypeOK" "StartedSeatsNeverLeave" \
    "Action property StartedSeatsNeverLeave is violated" -e 's/^ \{16\}THEN sw.seats\[s\]$/                THEN Nil/'
mutant confirm-after-start SafetySpec "TypeOK" "LifeOnlyMovesForward" \
    "Action property LifeOnlyMovesForward is violated" -e '/^            \/\\ ~Started(sw.seats\[s\].life)$/d'
mutant note-revives-ended SafetySpec "TypeOK" "LifeOnlyMovesForward" \
    "Action property LifeOnlyMovesForward is violated" \
    -e 's/^SeatLive(sw, s) == .*$/SeatLive(sw, s) == sw.seats[s] \/= Nil \/\\ Started(sw.seats[s].life) \/\\ sw.seats[s].life.prof \/= Nil/'
mutant confirm-by-anyone SafetySpec "TypeOK" "ConfirmsOnlyByUser" \
    "Action property ConfirmsOnlyByUser is violated" -e 's/IF by = User \/\\ ConfirmValid(sw, e)/IF ConfirmValid(sw, e)/'
mutant verify-ignored SafetySpec "TypeOK ProcessBackedBySpawn" "" \
    "Invariant ProcessBackedBySpawn is violated" -e 's/^    \/\\ IF disp\[d\].accepted$/    \/\\ IF TRUE/'
mutant reaper-idle Spec "TypeOK" "EndedSeatProcessStops" \
    "Temporal properties were violated" -e 's/^    \/\\ Reapable(s)$/    \/\\ FALSE/'
mutant reaper-unfair Spec "TypeOK" "EndedSeatProcessStops" \
    "Temporal properties were violated" -e 's/^Fairness == .*$/Fairness == TRUE/'

echo "total $((SECONDS - all_started))s, $failures mutant(s) not caught"
[ "$failures" -eq 0 ]
