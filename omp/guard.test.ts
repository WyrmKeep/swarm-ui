import { expect, test } from "bun:test";
import { confirms, type Holding, plain, reaches, targets, trespass, typesFromCode, typesFromShell } from "./guard";

const TAPE = "/home/me/.local/state/swarm/tapes/1-flashcards.jsonl";
const PLAN_THAT_WAS_BLOCKED = `swarm plan --new <<'JSON'
{"goal": {"title": "Flashcard study site in plain web code"},
 "threads": [{"id": "screens", "title": "Screens to manage and study"}],
 "seats": [{"name": "ui-kit", "thread": "screens", "task": "js/ui.js toasts, confirm and form dialogs"}]}
JSON`;

test("a plan that only mentions the word is not a confirm", () => {
	expect(confirms(PLAN_THAT_WAS_BLOCKED)).toBe(false);
	expect(confirms("swarm help | grep confirm")).toBe(false);
	expect(confirms("git commit -m 'swarm-ui: confirm dialog copy'")).toBe(false);
	expect(confirms("report_issue 'the swarm guard said only the user confirms the cast'")).toBe(false);
});

test("every spelling of the confirm command is one", () => {
	expect(confirms("swarm confirm --all")).toBe(true);
	expect(confirms("cd /tmp && /usr/local/bin/swarm confirm a=fast")).toBe(true);
	expect(confirms(`swarm --tape ${TAPE} confirm --all`)).toBe(true);
	expect(confirms('sw""arm con\'\'firm --all')).toBe(true);
	expect(confirms("swarm \\\nconfirm --all")).toBe(true);
	expect(confirms('subprocess.run(["swarm", "confirm", "--all"])')).toBe(true);
});

test("flags ahead of the word do not hide it", () => {
	expect(confirms("swarm --all confirm")).toBe(true);
	expect(confirms("swarm --json confirm --all")).toBe(true);
	expect(confirms("swarm --by user confirm --all")).toBe(true);
	expect(confirms("swarm -- confirm a=fast")).toBe(true);
	expect(confirms(`swarm --tape=${TAPE} confirm --all`)).toBe(true);
	expect(confirms("swarm --json status; echo confirm")).toBe(false);
	expect(confirms("swarm --stall 5 status | grep confirm")).toBe(false);
	expect(confirms("swarm --all confirmation")).toBe(false);
});

test("the tape is named only as the value of --tape", () => {
	expect(reaches(`swarm status --tape ${TAPE}`, TAPE)).toBe(false);
	expect(reaches(`swarm wait --for cast --tape "${TAPE}"`, TAPE)).toBe(false);
	expect(reaches("swarm status", TAPE)).toBe(false);
	expect(reaches("cat anything", "")).toBe(false);
});

test("any other mention of the tape file is a reach for it", () => {
	expect(reaches(`echo '{"t":1,"by":"user","e":{}}' >> ${TAPE}`, TAPE)).toBe(true);
	expect(reaches(`swarm status --tape ${TAPE}; cat "${TAPE}"`, TAPE)).toBe(true);
});

const PROJECT = "/work/app";
const SEATS: Holding[] = [
	{ name: "lexer", stage: "working", owns: ["src/lexer.rs", "tests/lexer"] },
	{ name: "parser", stage: "working", owns: ["src/parser"] },
	{ name: "docs", stage: "done", owns: ["docs"] },
	{ name: "free", stage: "working", owns: [] },
];

test("a seat may edit what it owns, by absolute or relative path, and below an owned directory", () => {
	expect(trespass("lexer", PROJECT, ["/work/app/src/lexer.rs"], SEATS)).toBeUndefined();
	expect(trespass("lexer", PROJECT, ["src/lexer.rs"], SEATS)).toBeUndefined();
	expect(trespass("lexer", PROJECT, ["tests/lexer/cases/one.rs"], SEATS)).toBeUndefined();
	expect(trespass("lexer", PROJECT, ["./src//x/../lexer.rs"], SEATS)).toBeUndefined();
});

test("a seat that owns paths is refused anywhere else, and the reason names its paths and the coordinator", () => {
	const reason = trespass("lexer", PROJECT, ["src/main.rs"], SEATS) ?? "";
	expect(reason).toContain("`src/main.rs`");
	expect(reason).toContain("`src/lexer.rs`");
	expect(reason).toContain("`tests/lexer`");
	expect(reason).toContain("ask the coordinator");
});

test("a path matches by whole parts, not by characters", () => {
	expect(trespass("lexer", PROJECT, ["src/lexer.rs.bak"], SEATS)).toBeDefined();
	expect(trespass("lexer", PROJECT, ["src/lexer.rs/inner"], SEATS)).toBeUndefined();
	expect(trespass("parser", PROJECT, ["src/parsers/mod.rs"], SEATS)).toBeDefined();
	expect(trespass("parser", PROJECT, ["src/parser"], SEATS)).toBeUndefined();
});

test("a seat that owns nothing is held back only from what another live seat owns", () => {
	expect(trespass("free", PROJECT, ["scratch/notes.md"], SEATS)).toBeUndefined();
	const reason = trespass("free", PROJECT, ["src/parser/mod.rs"], SEATS) ?? "";
	expect(reason).toContain("belongs to the seat `parser`");
	expect(reason).toContain("owns no paths");
	expect(reason).toContain("ask the coordinator");
});

test("a seat inside its own paths is never held back by another seat that owns an overlapping path", () => {
	const ordered: Holding[] = [
		{ name: "wide", stage: "working", owns: ["src"] },
		{ name: "narrow", stage: "working", owns: ["src/inner"] },
	];
	expect(trespass("wide", PROJECT, ["src/inner/a.rs"], ordered)).toBeUndefined();
	expect(trespass("narrow", PROJECT, ["src/inner/a.rs"], ordered)).toBeUndefined();
	expect(trespass("narrow", PROJECT, ["src/outer/a.rs"], ordered)).toContain("outside the paths the seat `narrow`");
});

test("paths of a seat that has ended are free", () => {
	expect(trespass("free", PROJECT, ["docs/readme.md"], SEATS)).toBeUndefined();
	const failed: Holding[] = [{ name: "gone", stage: "failed", owns: ["src"] }];
	expect(trespass("free", PROJECT, ["src/a.rs"], failed)).toBeUndefined();
	const cancelled: Holding[] = [{ name: "gone", stage: "cancelled", owns: ["src"] }];
	expect(trespass("free", PROJECT, ["src/a.rs"], cancelled)).toBeUndefined();
	const spawning: Holding[] = [{ name: "next", stage: "spawning", owns: ["src"] }];
	expect(trespass("free", PROJECT, ["src/a.rs"], spawning)).toBeDefined();
});

test("targets outside the project are not judged", () => {
	expect(trespass("lexer", PROJECT, ["/tmp/scratch.rs"], SEATS)).toBeUndefined();
	expect(trespass("lexer", PROJECT, ["../elsewhere/a.rs"], SEATS)).toBeUndefined();
	expect(trespass("lexer", PROJECT, ["/work/application/src/a.rs"], SEATS)).toBeUndefined();
	expect(trespass("lexer", PROJECT, ["/work/app"], SEATS)).toBeUndefined();
});

test("every target of one call is judged, and the first one over the line is named", () => {
	const reason = trespass("lexer", PROJECT, ["src/lexer.rs", "/tmp/x", "src/main.rs"], SEATS) ?? "";
	expect(reason).toContain("`src/main.rs`");
	expect(trespass("lexer", PROJECT, [], SEATS)).toBeUndefined();
});

test("a seat the tape does not know owns nothing", () => {
	expect(trespass("stranger", PROJECT, ["src/lexer.rs"], SEATS)).toContain("belongs to the seat `lexer`");
	expect(trespass("stranger", PROJECT, ["anywhere/else.rs"], SEATS)).toBeUndefined();
});

test("the targets of an edit are every path it names", () => {
	expect(targets({ path: "src/a.rs", content: "x" })).toEqual(["src/a.rs"]);
	expect(targets({ path: "[src/a.rs#1A2B]", paths: ["src/a.rs", "src/b.rs"] })).toEqual([
		"src/a.rs",
		"src/a.rs",
		"src/b.rs",
	]);
	expect(targets({ edits: [{ path: "a.rs", rename: "b.rs" }, { path: "c.rs", move: "d.rs" }] })).toEqual([
		"a.rs",
		"b.rs",
		"c.rs",
		"d.rs",
	]);
});

test("a hashline edit names its files in headers and its moves after MV", () => {
	const input = "[src/a.rs#1A2B]\nPUT 1:\n+x\n[src/b.rs#3C4D]\nMV \"src/my file.rs\"\nREM\n";
	expect(targets({ input })).toEqual(["src/a.rs", "src/b.rs", "src/my file.rs"]);
	expect(targets({ input: "[src/a.rs#1A2B]\nMV src/c.rs\n" })).toEqual(["src/a.rs", "src/c.rs"]);
});

test("addresses that are not files in the project are not targets", () => {
	expect(targets({ path: "agent://Lexer", content: "Hello" })).toEqual([]);
	expect(targets({ path: "local://notes.md" })).toEqual([]);
	expect(targets({ path: "" })).toEqual([]);
	expect(targets({})).toEqual([]);
});

test("a hashline header unwraps to its path", () => {
	expect(plain("[src/a.rs#1A2B]")).toBe("src/a.rs");
	expect(plain("src/a.rs")).toBe("src/a.rs");
});

test("a command that types into another block is caught in every spelling", () => {
	expect(typesFromShell("tern send 5 keys enter")).toBe(true);
	expect(typesFromShell("tern send @focused text y")).toBe(true);
	expect(typesFromShell('tern send swarm text "y"')).toBe(true);
	expect(typesFromShell("tern run -- ls")).toBe(true);
	expect(typesFromShell("tern ctl state")).toBe(true);
	expect(typesFromShell("tern --window 2 send 5 keys y")).toBe(true);
	expect(typesFromShell("/home/me/.local/bin/tern send 5 keys y")).toBe(true);
	expect(typesFromShell("cd /tmp && tern send 5 keys y")).toBe(true);
	expect(typesFromShell("sleep 1; tern send 5 keys y; echo ok")).toBe(true);
	expect(typesFromShell("ls | tern send 5 text x")).toBe(true);
	expect(typesFromShell("for p in 1 2; do tern send $p keys y; done")).toBe(true);
	expect(typesFromShell("sudo tern send 5 keys y")).toBe(true);
	expect(typesFromShell("TERN_PANE=3 tern send 5 keys y")).toBe(true);
	expect(typesFromShell("env TERN_PANE=3 timeout 5 tern send 5 keys y")).toBe(true);
	expect(typesFromShell("echo 5 | xargs -n1 tern send")).toBe(true);
	expect(typesFromShell("te\"\"rn s''end 5 keys y")).toBe(true);
	expect(typesFromShell("tern \\\nsend 5 keys y")).toBe(true);
	expect(typesFromShell("echo $(tern send 5 keys y)")).toBe(true);
	expect(typesFromShell('echo "$(tern send 5 keys y)"')).toBe(true);
});

test("a shell or interpreter that is handed such a command is caught too", () => {
	expect(typesFromShell("bash -c 'tern send 5 keys y'")).toBe(true);
	expect(typesFromShell('sh -c "cd /tmp; tern ctl state"')).toBe(true);
	expect(typesFromShell("bash -lc 'tern send 5 keys y'")).toBe(true);
	expect(typesFromShell('eval "tern send 5 keys y"')).toBe(true);
	expect(typesFromShell(`python3 -c 'import subprocess; subprocess.run(["tern", "send", "5", "keys", "y"])'`)).toBe(true);
	expect(typesFromShell("python3 - <<'PY'\nimport subprocess\nsubprocess.run(['tern', 'send', '5', 'keys', 'y'])\nPY")).toBe(
		true,
	);
	expect(typesFromShell("bash <<EOF\ntern send 5 keys y\nEOF")).toBe(true);
});

test("a command that only mentions those words is not caught", () => {
	expect(typesFromShell('git commit -m "docs: tern send and tern run are for the user"')).toBe(false);
	expect(typesFromShell("echo 'tern send is refused while a decision waits'")).toBe(false);
	expect(typesFromShell("grep -n 'tern send' docs/*.md")).toBe(false);
	expect(typesFromShell('swarm post coordinator user "ask them, do not tern send"')).toBe(false);
	expect(typesFromShell("gh issue comment 3 --body \"tern run and tern ctl\"")).toBe(false);
	expect(typesFromShell("man tern; tern --version")).toBe(false);
	expect(typesFromShell("cat notes-about-tern-send.md")).toBe(false);
	expect(typesFromShell("echo tern send")).toBe(false);
	expect(typesFromShell("python3 tools/report.py 'tern send'")).toBe(false);
	expect(typesFromShell("bash scripts/check.sh 'tern send'")).toBe(false);
});

test("a heredoc is data unless a shell or interpreter reads it", () => {
	expect(typesFromShell("swarm plan --new <<'JSON'\n{\"task\": \"never tern send\"}\nJSON")).toBe(false);
	expect(typesFromShell("cat <<EOF > notes.md\ntern send 5 keys y\nEOF")).toBe(false);
	expect(typesFromShell("swarm post coordinator user - <<'EOF'\ntern run is the user's\nEOF")).toBe(false);
});

test("the other Tern commands are not typing", () => {
	expect(typesFromShell("tern ls --json")).toBe(false);
	expect(typesFromShell("tern split 3 right --cwd /work -- swarm ui")).toBe(false);
	expect(typesFromShell("tern whoami")).toBe(false);
	expect(typesFromShell("tern capture 3 | grep send")).toBe(false);
	expect(typesFromShell("tern ls --json; echo send")).toBe(false);
});

test("code that runs such a command is caught, and code that does not is not", () => {
	expect(typesFromCode('subprocess.run(["tern", "send", "5", "keys", "y"])')).toBe(true);
	expect(typesFromCode('sh("tern ctl state")')).toBe(true);
	expect(typesFromCode("await Bun.$`tern send 5 keys y`")).toBe(true);
	expect(typesFromCode('os.system("tern --window 2 run -- ls")')).toBe(true);
	expect(typesFromCode('subprocess.run(["tern", "ls", "--json"])')).toBe(false);
	expect(typesFromCode("pattern send; terns run")).toBe(false);
	expect(typesFromCode("print(1 + 1)")).toBe(false);
});
