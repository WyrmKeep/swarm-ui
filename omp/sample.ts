import { cancel, decide, done, encode, fail, note, post, type Usage } from "./lines";

const LEXER: Usage = { input: 1200, output: 300, cache_read: 800, cache_write: 150, micros: 4100 };
const PARSER: Usage = { input: 5400, output: 910, cache_read: 0, cache_write: 0, micros: 17250 };
const VERIFIER: Usage = { input: 200, output: 40, cache_read: 0, cache_write: 0, micros: 600 };
const LEAD: Usage = { input: 9000, output: 1200, cache_read: 30000, cache_write: 2000, micros: 52000 };

export const sample = (): string =>
	[
		note("lexer", "Adding Span to Token", "edit", undefined, 1),
		post("coordinator", "lexer", "You own `src/lexer.rs`.", 2),
		post("lexer", "coordinator", "[done] 41 tests pass.", 3),
		done("lexer", "\n\n  Span on every token  \nmore", LEXER, undefined, 4),
		fail("verifier", "fixture 7: caret is one column off", VERIFIER, 5),
		cancel("fixtures", "aborted", 6),
		note("lexer", "Running the lexer tests", "bash", LEXER, 7),
		done("parser", "All 12 parser tests pass.", PARSER, { exit: 0, ms: 812 }, 8),
		decide("coordinator", "token-span", "Tokens carry a span of byte offsets.", 9),
		note("coordinator", "Reading src/lexer.rs", "read", LEAD, 10),
	]
		.map(encode)
		.join("");
