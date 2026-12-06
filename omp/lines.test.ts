import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { clip, gist, headline, note, POST_LIMIT } from "./lines";
import { sample } from "./sample";

const FIXTURE = join(import.meta.dir, "lines.fixture.jsonl");

test("lines start with the clock so a reader can find them inside a torn line", () => {
	for (const row of sample().trimEnd().split("\n")) expect(row.startsWith('{"t":')).toBe(true);
});

test("the fixture the Rust fold parses is what this module writes", () => {
	expect(readFileSync(FIXTURE, "utf8")).toBe(sample());
});

test("a note names its tool only when it has one", () => {
	expect(note("lexer", "Adding Span", "edit", 1).e).toEqual({ note: { text: "Adding Span", tool: "edit" } });
	expect(note("lexer", "Thinking", "", 1).e).toEqual({ note: { text: "Thinking" } });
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

test("long bodies are cut, and say so", () => {
	const cut = clip("x".repeat(POST_LIMIT + 1));
	expect(cut.length).toBeLessThan(POST_LIMIT + 64);
	expect(cut.endsWith(`[cut at ${POST_LIMIT} characters]`)).toBe(true);
});
