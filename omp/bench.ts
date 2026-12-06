import { closeSync, mkdtempSync, openSync, rmSync, writeSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { encode, note, NO_USAGE } from "./lines";

const APPENDS = 200_000;
const ROUNDS = 5;

const dir = mkdtempSync(join(tmpdir(), "swarm-bench-"));
const fd = openSync(join(dir, "tape.jsonl"), "a");
const rounds: number[] = [];
for (let round = 0; round < ROUNDS; round++) {
	const start = Bun.nanoseconds();
	for (let at = 0; at < APPENDS; at++) writeSync(fd, encode(note("lexer", "Adding Span to Token", "edit", NO_USAGE, at)));
	rounds.push((Bun.nanoseconds() - start) / APPENDS);
}
closeSync(fd);
rmSync(dir, { recursive: true });
console.log(`| observe one tool call | the omp extension itself: build the line and \`writeSync\` it, in-process | ${Math.min(...rounds).toFixed(0)} ns | ${Math.max(...rounds).toFixed(0)} ns |`);
