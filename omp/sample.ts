import { cancel, done, encode, fail, note, post } from "./lines";

export const sample = (): string =>
	[
		note("lexer", "Adding Span to Token", "edit", 1),
		post("coordinator", "lexer", "You own `src/lexer.rs`.", 2),
		post("lexer", "coordinator", "[done] 41 tests pass.", 3),
		done("lexer", "\n\n  Span on every token  \nmore", 4),
		fail("verifier", "fixture 7: caret is one column off", 5),
		cancel("fixtures", "aborted", 6),
	]
		.map(encode)
		.join("");
