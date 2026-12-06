#!/usr/bin/env bash
set -u

here=$(cd "$(dirname "$0")" && pwd)
jar=${TLA2TOOLS:-$HOME/.local/share/tla2tools/tla2tools.jar}
work=${TLC_WORK:-/tmp/tlc-swarm}

if ! command -v java > /dev/null 2>&1; then
    echo "java is not on PATH"
    exit 2
fi
if [ ! -f "$jar" ]; then
    echo "tla2tools.jar not found at $jar"
    exit 2
fi

mkdir -p "$work"
failures=0
all_started=$SECONDS

distinct_of() {
    sed -n 's/^[0-9]* states generated, \([0-9]*\) distinct states found.*/\1/p' "$1" | tail -1
}

run() {
    name=$1
    module=$2
    expected_exit=$3
    marker=$4
    role=$5
    started=$SECONDS
    java -XX:+UseParallelGC -cp "$jar" tlc2.TLC -workers auto -cleanup \
        -metadir "$work/$name" -config "$here/$name.cfg" "$here/$module.tla" \
        > "$work/$name.out" 2>&1
    code=$?
    states=$(distinct_of "$work/$name.out")
    seconds=$((SECONDS - started))
    if [ "$code" -eq "$expected_exit" ] && grep -q -E -e "$marker" "$work/$name.out"; then
        printf 'ok    %-20s %-34s exit %-3s %9s states %4ss\n' "$name" "$role" "$code" "${states:-0}" "$seconds"
    else
        printf 'FAIL  %-20s %-34s exit %-3s (wanted %s with: %s) see %s\n' \
            "$name" "$role" "$code" "$expected_exit" "$marker" "$work/$name.out"
        failures=$((failures + 1))
    fi
}

pass="No error has been found"

run Swarm Swarm 0 "$pass" "safety, adversary on"
run SwarmThreads Swarm 0 "$pass" "safety, two threads"
run SwarmLive Swarm 0 "$pass" "liveness, reaper fairness"
run SwarmLiveClose Swarm 0 "$pass" "liveness, fair coordinator close"
run SwarmQuiet Swarm 0 "$pass" "no deadlock, adversary off"
run SwarmReduced Swarm 0 "$pass" "adversary, accepted lines only"
run SwarmFull Swarm 0 "$pass" "adversary, every line"
run SwarmStrict Swarm 11 "Deadlock reached" "control: no final state"
run SwarmReapCancelled Swarm 13 "Temporal propert(ies were|y EndedSeatProcessStops was) violated" "control: reaper skips done, fail"
run SwarmNaive SwarmNaive 12 "Invariant AtMostOneProcessPerSeat is violated" "naive dispatcher, two of them"
run SwarmNaiveStale SwarmNaive 12 "Invariant ProcessBackedBySpawn is violated" "naive dispatcher, stale check"

reduced=$(distinct_of "$work/SwarmReduced.out")
full=$(distinct_of "$work/SwarmFull.out")
if [ -n "$reduced" ] && [ "$reduced" = "$full" ]; then
    echo "ok    the reduced and the full adversary reach the same $reduced states"
else
    echo "FAIL  the reduced adversary reaches ${reduced:-none} states, the full one ${full:-none}"
    failures=$((failures + 1))
fi

echo "total $((SECONDS - all_started))s, $failures failure(s)"
[ "$failures" -eq 0 ]
