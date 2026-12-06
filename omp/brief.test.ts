import { expect, test } from "bun:test";
import { briefed } from "./brief";

const BRIEFS = new Map([
	["lexer", "## Brief\nYou own `src/lexer.rs`."],
	["parser", "## Brief\nYou own `src/parser`."],
]);

test("a batch call gets the brief of each item that names a seat, after its own words", () => {
	const input = {
		context: "Shared background.",
		tasks: [
			{ name: "lexer", agent: "task", task: "Add Span." },
			{ name: "helper", agent: "task", task: "Look around." },
			{ name: "parser", agent: "scout", task: "Use Span." },
		],
	};
	expect(briefed(input, BRIEFS)).toEqual({
		context: "Shared background.",
		tasks: [
			{ name: "lexer", agent: "task", task: "Add Span.\n\n## Brief\nYou own `src/lexer.rs`." },
			{ name: "helper", agent: "task", task: "Look around." },
			{ name: "parser", agent: "scout", task: "Use Span.\n\n## Brief\nYou own `src/parser`." },
		],
	});
});

test("the call the coordinator wrote is left as it was", () => {
	const input = { context: "x", tasks: [{ name: "lexer", task: "Add Span." }] };
	briefed(input, BRIEFS);
	expect(input).toEqual({ context: "x", tasks: [{ name: "lexer", task: "Add Span." }] });
});

test("a flat call is one item", () => {
	expect(briefed({ name: "lexer", agent: "task", task: "Add Span." }, BRIEFS)).toEqual({
		name: "lexer",
		agent: "task",
		task: "Add Span.\n\n## Brief\nYou own `src/lexer.rs`.",
	});
});

test("the brief joins the first step when the call has steps instead of a task", () => {
	expect(briefed({ name: "lexer", steps: ["Add Span.", "Run the tests."] }, BRIEFS)).toEqual({
		name: "lexer",
		steps: ["Add Span.\n\n## Brief\nYou own `src/lexer.rs`.", "Run the tests."],
	});
});

test("nothing changes when no item names a seat that has a brief", () => {
	expect(briefed({ context: "x", tasks: [{ name: "helper", task: "Look." }] }, BRIEFS)).toBeUndefined();
	expect(briefed({ context: "x", tasks: [{ name: "lexer", task: "Add Span." }] }, new Map())).toBeUndefined();
	expect(briefed({ context: "x", tasks: [{ task: "No name." }, null] }, BRIEFS)).toBeUndefined();
	expect(briefed({ name: "lexer" }, BRIEFS)).toBeUndefined();
});

test("a seat named like an object method gets no brief", () => {
	expect(briefed({ context: "x", tasks: [{ name: "constructor", task: "Look." }] }, BRIEFS)).toBeUndefined();
});
