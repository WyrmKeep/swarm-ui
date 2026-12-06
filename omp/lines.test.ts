import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { clip, headline, POST_LIMIT } from "./lines";
import { sample } from "./sample";

const FIXTURE = join(import.meta.dir, "lines.fixture.jsonl");

test("lines start with the clock so a reader can find them inside a torn line", () => {
	for (const row of sample().trimEnd().split("\n")) expect(row.startsWith('{"t":')).toBe(true);
});

test("the fixture the Rust fold parses is what this module writes", () => {
	expect(readFileSync(FIXTURE, "utf8")).toBe(sample());
});

test("a summary is the first line that says something", () => {
	expect(headline("\n\n  Span on every token  \nmore")).toBe("Span on every token");
});

test("long bodies are cut, and say so", () => {
	const cut = clip("x".repeat(POST_LIMIT + 1));
	expect(cut.length).toBeLessThan(POST_LIMIT + 64);
	expect(cut.endsWith(`[cut at ${POST_LIMIT} characters]`)).toBe(true);
});
