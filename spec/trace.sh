#!/usr/bin/env bash
set -u

here=$(cd "$(dirname "$0")" && pwd)
jar=${TLA2TOOLS:-$HOME/.local/share/tla2tools/tla2tools.jar}
base=${TLC_WORK:-/tmp/tlc-swarm}/trace

if [ "$#" -ne 2 ]; then
    echo "usage: bash spec/trace.sh TAPE OPS"
    exit 2
fi
if ! command -v java > /dev/null 2>&1; then
    echo "java is not on PATH"
    exit 2
fi
if [ ! -f "$jar" ]; then
    echo "tla2tools.jar not found at $jar"
    exit 2
fi

tape=$1
ops=$2
for file in "$tape" "$ops"; do
    if [ ! -f "$file" ]; then
        echo "$file: no such file"
        exit 2
    fi
done
work=$base/$(basename "$tape" .jsonl)
rm -rf "$work"
mkdir -p "$work"

if ! summary=$(python3 "$here/trace.py" "$tape" "$ops" "$work"); then
    echo "$summary"
    exit 1
fi
steps=${summary%% *}

(cd "$work" && java -XX:+UseParallelGC -cp "$jar" tlc2.TLC -workers 1 -cleanup \
    -metadir "$work/states" -config TraceRun.cfg TraceRun.tla > "$work/tlc.out" 2>&1)
code=$?

if [ "$code" -eq 0 ] && grep -q "No error has been found" "$work/tlc.out"; then
    echo "ok    $steps steps of $(basename "$tape") fit the model"
    exit 0
fi

last_pc=$(sed -n 's|^/\\ pc = \([0-9]*\)$|\1|p' "$work/tlc.out" | tail -1)
violated=$(sed -n -e 's/^Error: \(Invariant .* is violated\)\.$/\1/p' \
    -e 's/^Error: \(Action property .* is violated\)\.$/\1/p' "$work/tlc.out" | head -1)
if grep -q "Deadlock reached" "$work/tlc.out" && [ -n "$last_pc" ]; then
    step=$last_pc
    reason="no action of the model matches this step"
elif [ -n "$violated" ] && [ -n "$last_pc" ]; then
    step=$((last_pc - 1))
    reason=$violated
else
    echo "FAIL  TLC could not check the trace: $(grep -m 1 '^Error' "$work/tlc.out"), see $work/tlc.out"
    exit 1
fi
echo "FAIL  $(sed -n "${step}p" "$work/steps.txt")"
echo "      $reason"
exit 1
