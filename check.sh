#!/bin/sh
set -eu
cd "$(dirname "$0")"
python3 scripts/comments.py
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
bun test omp
bun omp/fixture.ts
git diff --exit-code -- omp/lines.fixture.jsonl
python3 eval/verify.py
if [ "${SWARM_CHECK:-all}" = "all" ]; then
	fresh="$(mktemp -d)"
	(cd proofs && lake build && lake exe traces "$fresh")
	diff -r proofs/traces "$fresh"
	rm -rf "$fresh"
	bash spec/check.sh
fi
