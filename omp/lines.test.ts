import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
	clip,
	decide,
	done,
	fail,
	fromOmp,
	fromTape,
	gist,
	headline,
	NO_USAGE,
	note,
	plus,
	POST_LIMIT,
	type Usage,
} from "./lines";
import { sample } from "./sample";

const FIXTURE = join(import.meta.dir, "lines.fixture.jsonl");

test("lines start with the clock so a reader can find them inside a torn line", () => {
	for (const row of sample().trimEnd().split("\n")) expect(row.startsWith('{"t":')).toBe(true);
});

test("the fixture the Rust fold parses is what this module writes", () => {
	expect(readFileSync(FIXTURE, "utf8")).toBe(sample());
});

const SPENT: Usage = { input: 1200, output: 300, cache_read: 800, cache_write: 150, micros: 4100 };

test("a note names its tool only when it has one", () => {
	expect(note("lexer", "Adding Span", "edit", undefined, 1).e).toEqual({
		note: { text: "Adding Span", tool: "edit" },
	});
	expect(note("lexer", "Thinking", "", undefined, 1).e).toEqual({ note: { text: "Thinking" } });
});

test("a note, a done and a fail carry the usage they are given and nothing else", () => {
	expect(note("lexer", "Thinking", "", SPENT, 1).e).toEqual({ note: { text: "Thinking", usage: SPENT } });
	expect(done("lexer", "Span", SPENT, undefined, 1).e).toEqual({ done: { summary: "Span", usage: SPENT } });
	expect(fail("lexer", "broke", SPENT, 1).e).toEqual({ fail: { error: "broke", usage: SPENT } });
	expect(done("lexer", "Span", undefined, undefined, 1).e).toEqual({ done: { summary: "Span" } });
	expect(fail("lexer", "broke", undefined, 1).e).toEqual({ fail: { error: "broke" } });
});

test("a done carries its check, and fields keep the order the tape writes them in", () => {
	const finished = done("parser", "Passes", SPENT, { exit: 0, ms: 812 }, 1);
	expect(finished.e).toEqual({ done: { summary: "Passes", check: { exit: 0, ms: 812 }, usage: SPENT } });
	expect(JSON.stringify(finished.e)).toBe(
		'{"done":{"summary":"Passes","check":{"exit":0,"ms":812},"usage":{"input":1200,"output":300,"cache_read":800,"cache_write":150,"micros":4100}}}',
	);
	expect(Object.keys(note("lexer", "Thinking", "edit", SPENT, 1).e.note as object)).toEqual(["text", "tool", "usage"]);
});

test("a decision is written by whoever decides it", () => {
	const decided = decide("coordinator", "token-span", "Tokens carry a span.", 1);
	expect(decided.by).toBe("coordinator");
	expect(decided.e).toEqual({ decide: { key: "token-span", text: "Tokens carry a span." } });
});

test("a note by the coordinator is a note by that name", () => {
	const lead = note("coordinator", "Reading src/lexer.rs", "read", SPENT, 1);
	expect(lead.by).toBe("coordinator");
	expect(lead.e).toEqual({ note: { text: "Reading src/lexer.rs", tool: "read", usage: SPENT } });
});

test("omp's usage becomes the tape's, with dollars as millionths rounded to whole numbers", () => {
	const spent = { input: 100, output: 20, cacheRead: 7, cacheWrite: 3, totalTokens: 130, cost: { total: 0.0041 } };
	expect(fromOmp(spent)).toEqual({ input: 100, output: 20, cache_read: 7, cache_write: 3, micros: 4100 });
	expect(fromOmp({ cost: { total: 0.0000346 } }).micros).toBe(35);
	expect(fromOmp({ cost: { total: 0.1 + 0.2 } }).micros).toBe(300000);
});

test("usage that omp leaves out or garbles counts as nothing", () => {
	expect(fromOmp(undefined)).toEqual(NO_USAGE);
	expect(fromOmp({ input: Number.NaN, output: undefined, cost: {} })).toEqual(NO_USAGE);
	expect(fromTape({ input: 5, micros: 9 })).toEqual({ input: 5, output: 0, cache_read: 0, cache_write: 0, micros: 9 });
	expect(fromTape(undefined)).toEqual(NO_USAGE);
});

test("two usages add field by field and neither changes", () => {
	const other: Usage = { input: 1, output: 2, cache_read: 3, cache_write: 4, micros: 5 };
	expect(plus(SPENT, other)).toEqual({ input: 1201, output: 302, cache_read: 803, cache_write: 154, micros: 4105 });
	expect(plus(NO_USAGE, SPENT)).toEqual(SPENT);
	expect(other).toEqual({ input: 1, output: 2, cache_read: 3, cache_write: 4, micros: 5 });
});

test("a summary is the first line that says something", () => {
	expect(headline("\n\n  Span on every token  \nmore")).toBe("Span on every token");
});

test("a result's gist skips the labels a report opens with", () => {
	expect(gist("**Files written**\n- `js/srs.js`: Leitner scheduling\n")).toBe("`js/srs.js`: Leitner scheduling");
	expect(gist("## Files written\n\nFiles written:\n1. `js/util.js`")).toBe("`js/util.js`");
	expect(gist("All 13 tests pass.\n\n## Files written")).toBe("All 13 tests pass.");
	expect(gist("**Files written** (only this one): `js/views/home.js`")).toBe(
		"**Files written** (only this one): `js/views/home.js`",
	);
	expect(gist("## Checks run")).toBe("## Checks run");
	expect(gist("")).toBe("");
});

test("a result's gist skips a sign-off that says nothing", () => {
	const report = "Done. Assignment complete.\n\n**Files written:**\n- `src/stats.js`: exports `wordCount(text)`\n";
	expect(gist(report)).toBe("`src/stats.js`: exports `wordCount(text)`");
	expect(gist("Assignment complete.")).toBe("Assignment complete.");
	expect(gist("All done!\nThe parser names the token and the line.")).toBe("The parser names the token and the line.");
	expect(gist("Done with the lexer; 41 tests pass.")).toBe("Done with the lexer; 41 tests pass.");
});

test("long bodies are cut, and say so", () => {
	const cut = clip("x".repeat(POST_LIMIT + 1));
	expect(cut.length).toBeLessThan(POST_LIMIT + 64);
	expect(cut.endsWith(`[cut at ${POST_LIMIT} characters]`)).toBe(true);
});
