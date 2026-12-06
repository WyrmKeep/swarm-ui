import { afterEach, expect, test } from "bun:test";
import { execFile } from "node:child_process";
import {
	appendFileSync,
	chmodSync,
	existsSync,
	mkdirSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	realpathSync,
	rmSync,
	statSync,
	symlinkSync,
	writeFileSync,
} from "node:fs";
import { connect } from "node:net";
import { homedir, tmpdir } from "node:os";
import { basename, join, relative } from "node:path";
import { promisify } from "node:util";
import { brokerRoot, launcherPath, recordPath, socketPath, strangerPath } from "./broker";
import { list } from "./disk";
import { invocation, script, ternSockets } from "./jail";

const dir = mkdtempSync(join(tmpdir(), "swarm-extension-"));
const project = join(dir, "project");
const tapePath = join(dir, "tape.jsonl");
const opsPath = join(dir, "ops.jsonl");
const callsPath = join(dir, "calls.log");
const CHILD = "task:subagent:event";
const LIFECYCLE = "task:subagent:lifecycle";
const WAIT_MS = 3000;
const POLL_MS = 10;
const SETTLE_MS = 80;
const EXECUTABLE = 0o755;
const OPS_OF_A_FINISHED_WORKER = 3;
const PLAN_LINE = `${JSON.stringify({ t: 1, by: "coordinator", e: { plan: {} } })}\n`;

const runtime = join(dir, "run");
const swarmHome = join(dir, "home");
const TOO_LONG_BYTES = 200_000;
const PAST_BUDGET_MS = 25_000;
const SETTLE_LIMIT_MS = 10_000;
const SPAWN_BUDGET_MS = 20_000;
const PART_SPENT_MS = 7_000;
const SLOW_CHECK_SECONDS = 3;
const DONE_SLOW_SECONDS = 0.5;
const RECORD = 0o600;
mkdirSync(project);
mkdirSync(swarmHome);
process.env.XDG_RUNTIME_DIR = runtime;
process.env.SWARM_HOME = swarmHome;
writeFileSync(
	join(dir, "swarm"),
	`#!/bin/sh
dir="$(dirname "$0")"
echo "$(pwd -P) $*" >> "$dir/calls.log"
case "$1" in
	path) cat "$dir/tape.path" ;;
	status) cat "$dir/status.json" ;;
	brief) echo "Brief for $5" ;;
	resume) echo "Resume page" ;;
	spawn) exit "$(cat "$dir/spawn.code")" ;;
	done) sleep "$(cat "$dir/done.sleep")"; echo "recorded $*" >> "$dir/calls.log"; cat "$dir/done.err" >&2; exit "$(cat "$dir/done.code")" ;;
	fail) bun -e 'const [tape, usage, seat, error] = Bun.argv.slice(1); require("node:fs").appendFileSync(tape, JSON.stringify({ t: 1, by: seat, e: { fail: { error, usage: JSON.parse(usage) } } }) + "\\n")' "$3" "$5" "$7" "$8" ;;
esac
`,
);
chmodSync(join(dir, "swarm"), EXECUTABLE);
writeFileSync(join(dir, "tape.path"), tapePath);
process.env.SWARM_BIN = join(dir, "swarm");
const { default: swarm } = await import("./extension");

type Handler = (event: unknown, ctx: unknown) => unknown;
type Held = { name: string; stage: string; owns: string[]; check: string };
type Verdict = { block: boolean; reason: string };
type Command = (args: string, ctx?: unknown) => Promise<unknown> | undefined;
type Harness = {
	fire: (name: string, event: unknown, ctx?: unknown) => Promise<unknown>;
	emit: (name: string, event: unknown) => void;
	sent: string[];
	posted: { message: Record<string, unknown>; options: Record<string, unknown> }[];
	command: Command;
};
type ExecFailure = { stdout: string; stderr: string; code: number };

const run = promisify(execFile);
const verdict = (value: unknown): Verdict => value as Verdict;
const bubblewrap = { code: 0, stderr: "", calls: 0 };

const notices: string[] = [];
const ui = { notify: (text: string) => notices.push(text) };
const MAIN = { agent: { kind: "main", id: "main" }, cwd: project, ui };
const worker = (id: string) => ({ agent: { kind: "sub", id }, cwd: project, ui });

const seat = (name: string, over: Partial<Held> = {}): Held => ({ name, stage: "working", owns: [], check: "", ...over });

const lines = (): { t: number; by: string; e: Record<string, unknown> }[] =>
	readFileSync(tapePath, "utf8")
		.split("\n")
		.filter(row => row.length > 0)
		.map(row => JSON.parse(row));

const calls = (): string[] =>
	readFileSync(callsPath, "utf8")
		.split("\n")
		.filter(row => row.length > 0);

const ops = (): Record<string, unknown>[] =>
	readFileSync(opsPath, "utf8")
		.split("\n")
		.filter(row => row.length > 0)
		.map(row => JSON.parse(row));

const until = async (check: () => boolean | Promise<boolean>) => {
	const start = Date.now();
	while (!(await check())) {
		if (Date.now() - start > WAIT_MS) throw new Error("timed out");
		await Bun.sleep(POLL_MS);
	}
};

const state = (seats: Held[], over: Record<string, unknown> = {}) =>
	writeFileSync(
		join(dir, "status.json"),
		JSON.stringify({
			open: true,
			phase: "active",
			broke: false,
			lead: {},
			tally: { seats: seats.length, spawning: 0, active: seats.length },
			seats,
			...over,
		}),
	);

const harness = (factory: typeof swarm = swarm): Harness => {
	const handlers = new Map<string, Handler[]>();
	const bus = new Map<string, ((event: unknown) => void)[]>();
	const commands = new Map<string, { handler: Command }>();
	const sent: string[] = [];
	const posted: Harness["posted"] = [];
	const pi = {
		exec: async (command: string, args: string[], options: { cwd?: string }) => {
			if (command === "bwrap") {
				bubblewrap.calls += 1;
				return { stdout: "", stderr: bubblewrap.stderr, code: bubblewrap.code };
			}
			try {
				const { stdout, stderr } = await run(command, args, { cwd: options.cwd });
				return { stdout, stderr, code: 0 };
			} catch (error) {
				const { stdout, stderr, code } = error as ExecFailure;
				return { stdout, stderr, code };
			}
		},
		on: (name: string, handler: Handler) => handlers.set(name, [...(handlers.get(name) ?? []), handler]),
		registerCommand: (name: string, spec: { handler: Command }) => commands.set(name, spec),
		events: { on: (name: string, handler: (event: unknown) => void) => bus.set(name, [...(bus.get(name) ?? []), handler]) },
		sendUserMessage: (text: string) => sent.push(text),
		sendMessage: (message: Record<string, unknown>, options: Record<string, unknown>) => posted.push({ message, options }),
	};
	factory(pi as never);
	const fire = async (name: string, event: unknown, ctx: unknown = MAIN) => {
		let result: unknown;
		for (const handler of handlers.get(name) ?? []) result = (await handler(event, ctx)) ?? result;
		return result;
	};
	const emit = (name: string, event: unknown) => {
		for (const handler of bus.get(name) ?? []) handler(event);
	};
	return { fire, emit, sent, posted, command: (args, ctx = MAIN) => commands.get("swarm")?.handler(args, ctx) };
};

let current: Harness | undefined;
let instances = 0;

const fresh = async (): Promise<Harness> => harness((await import(`./extension?instance${instances++}`)).default);

const begin = async (seats: Held[], over: Record<string, unknown> = {}) => {
	await current?.fire("session_shutdown", {});
	writeFileSync(tapePath, "");
	writeFileSync(join(dir, "tape.path"), tapePath);
	Object.assign(bubblewrap, { code: 0, stderr: "", calls: 0 });
	writeFileSync(callsPath, "");
	writeFileSync(join(dir, "spawn.code"), "0");
	writeFileSync(join(dir, "done.code"), "0");
	writeFileSync(join(dir, "done.err"), "");
	writeFileSync(join(dir, "done.sleep"), "0");
	delete process.env.SWARM_OPS;
	notices.length = 0;
	state(seats, over);
	current = harness();
	await current.fire("session_start", {});
	return current;
};

const start = async (h: Harness, name: string, task = "Do the work.", key = name) => {
	const id = `call-${name}`;
	const input = { context: "c", tasks: [{ name, agent: "task", task }] };
	await h.fire("tool_call", { toolName: "task", toolCallId: id, input });
	return h.fire("before_subagent_spawn", { agent: "task", spawnKey: key, parentToolCallId: id, itemIndex: 0 });
};

const said = (text: string, usage: Record<string, unknown>) => ({
	type: "message_end",
	message: { role: "assistant", content: [{ type: "text", text }], usage },
});

afterEach(async () => {
	await current?.fire("session_shutdown", {});
	current = undefined;
	delete process.env.SWARM_JAIL;
	process.env.XDG_RUNTIME_DIR = runtime;
});

test("the task call gets each seat's standing brief, and the Board keeps the coordinator's own words", async () => {
	const h = await begin([seat("lexer"), seat("parser")]);
	const input = {
		context: "c",
		tasks: [
			{ name: "lexer", agent: "task", task: "Add Span." },
			{ name: "helper", agent: "task", task: "Look around." },
		],
	};
	const revised = await h.fire("tool_call", { toolName: "task", toolCallId: "call-1", input });
	expect(revised).toEqual({
		input: {
			context: "c",
			tasks: [
				{ name: "lexer", agent: "task", task: "Add Span.\n\nBrief for lexer" },
				{ name: "helper", agent: "task", task: "Look around." },
			],
		},
	});
	await h.fire("before_subagent_spawn", { agent: "task", spawnKey: "lexer", parentToolCallId: "call-1", itemIndex: 0 });
	expect(lines().filter(line => line.e.post)).toEqual([
		expect.objectContaining({ by: "coordinator", e: { post: { to: "lexer", body: "Add Span." } } }),
	]);
});

test("a task call is left alone when no swarm with seats is open", async () => {
	const h = await begin([], { open: false });
	const input = { context: "c", tasks: [{ name: "lexer", agent: "task", task: "Add Span." }] };
	expect(await h.fire("tool_call", { toolName: "task", toolCallId: "call-1", input })).toBeUndefined();
	expect(calls().some(call => call.includes(" brief "))).toBe(false);
});

test("a worker's notes carry what it has used so far, and its done carries the total", async () => {
	const h = await begin([seat("lexer")]);
	await start(h, "lexer");
	h.emit(CHILD, { id: "lexer", event: said("Reading.", { input: 100, output: 20, cacheRead: 5, cacheWrite: 1, cost: { total: 0.001 } }) });
	h.emit(CHILD, { id: "lexer", event: { type: "tool_execution_start", toolName: "edit", args: { path: "src/lexer.rs" } } });
	h.emit(CHILD, { id: "lexer", event: said("All 13 tests pass.", { input: 50, output: 10, cost: { total: 0.0005 } }) });
	h.emit(LIFECYCLE, { id: "lexer", status: "completed" });
	await until(() => lines().some(line => line.by === "lexer" && line.e.done));
	const mine = lines().filter(line => line.by === "lexer");
	expect(mine.map(line => Object.keys(line.e)[0])).toEqual(["note", "post", "done"]);
	expect(mine[0].e).toEqual({
		note: {
			text: "edit src/lexer.rs",
			tool: "edit",
			usage: { input: 100, output: 20, cache_read: 5, cache_write: 1, micros: 1000 },
		},
	});
	expect(mine[2].e).toEqual({
		done: {
			summary: "All 13 tests pass.",
			usage: { input: 150, output: 30, cache_read: 5, cache_write: 1, micros: 1500 },
		},
	});
});

test("a failed worker's fail carries its usage", async () => {
	const h = await begin([seat("lexer")]);
	await start(h, "lexer");
	h.emit(CHILD, { id: "lexer", event: said("Stuck.", { input: 7, output: 3, cost: { total: 0.00002 } }) });
	h.emit(LIFECYCLE, { id: "lexer", status: "failed" });
	await until(() => lines().some(line => line.e.fail));
	expect(lines().find(line => line.e.fail)?.e).toEqual({
		fail: { error: "Stuck.", usage: { input: 7, output: 3, cache_read: 0, cache_write: 0, micros: 20 } },
	});
});

test("a seat with a check is finished by swarm done, run in the project with the usage", async () => {
	const h = await begin([seat("lexer", { check: "cargo test" })]);
	await start(h, "lexer");
	h.emit(CHILD, { id: "lexer", event: said("All 13 tests pass.\nmore", { input: 50, output: 10, cost: { total: 0.0005 } }) });
	h.emit(LIFECYCLE, { id: "lexer", status: "completed" });
	await until(() => calls().some(call => call.includes(" done ")));
	await Bun.sleep(SETTLE_MS);
	const usage = '{"input":50,"output":10,"cache_read":0,"cache_write":0,"micros":500}';
	expect(calls().find(call => call.includes(" done "))).toBe(
		`${realpathSync(project)} done --tape ${tapePath} --usage ${usage} -- lexer All 13 tests pass.`,
	);
	expect(lines().map(line => Object.keys(line.e)[0])).toEqual(["post", "post"]);
});

test("a check that fails becomes a fail line with the command's output", async () => {
	const h = await begin([seat("lexer", { check: "cargo test" })]);
	await start(h, "lexer");
	writeFileSync(join(dir, "done.code"), "4");
	writeFileSync(join(dir, "done.err"), "check failed (exit 101)\nthread 'lexer' panicked\n");
	h.emit(CHILD, { id: "lexer", event: said("Done.", { input: 5, cost: { total: 0.001 } }) });
	h.emit(LIFECYCLE, { id: "lexer", status: "completed" });
	await until(() => lines().some(line => line.e.fail));
	expect(lines().find(line => line.e.fail)?.e).toEqual({
		fail: {
			error: "check failed (exit 101)\nthread 'lexer' panicked",
			usage: { input: 5, output: 0, cache_read: 0, cache_write: 0, micros: 1000 },
		},
	});
});

test("any other failure of swarm done becomes a fail that says the result was not recorded", async () => {
	const h = await begin([seat("lexer", { check: "cargo test" })]);
	await start(h, "lexer");
	writeFileSync(join(dir, "done.code"), "2");
	writeFileSync(join(dir, "done.err"), "the tape rejected the line\n");
	h.emit(LIFECYCLE, { id: "lexer", status: "completed" });
	await until(() => lines().some(line => line.e.fail));
	expect(lines().find(line => line.e.fail)?.e.fail).toEqual({
		error: "The result could not be recorded. the tape rejected the line",
		usage: { input: 0, output: 0, cache_read: 0, cache_write: 0, micros: 0 },
	});
});

test("a spawn waits for the check of a seat that has just finished", async () => {
	const h = await begin([seat("lexer", { check: "cargo test" }), seat("parser", { stage: "cast" })]);
	await start(h, "lexer");
	writeFileSync(join(dir, "done.sleep"), "0.3");
	h.emit(LIFECYCLE, { id: "lexer", status: "completed" });
	await start(h, "parser");
	const order = calls().filter(call => call.includes("recorded ") || call.includes(" spawn "));
	expect(order.map(call => (call.startsWith("recorded ") ? "recorded" : "spawn"))).toEqual(["spawn", "recorded", "spawn"]);
});

const PLANNED = { toolName: "bash", input: { command: "swarm plan --new" } };

const edits = (h: Harness) => (id: string, path: string, tool = "edit") =>
	h.fire("tool_call", { toolName: tool, input: { path } }, worker(id)).then(verdict);

test("a subagent of a seat is held to that seat's paths in a process that never spawned it, by the record of its spawn", async () => {
	const h = await begin([seat("lexer", { owns: ["src/lexer.rs"] }), seat("parser", { owns: ["src/parser/"] })]);
	await start(h, "lexer");
	const edit = edits(await fresh());
	expect((await edit("lexer", "src/parser/mod.rs")).reason).toContain("outside the paths the seat `lexer` owns");
	expect(await edit("lexer", "src/lexer.rs")).toBeUndefined();
	expect((await edit("lexer.helper", "src/parser/mod.rs")).block).toBe(true);
	expect((await edit("lexer.helper.deeper", "src/parser/mod.rs")).block).toBe(true);
	expect(await edit("lexer.helper", "src/lexer.rs")).toBeUndefined();
});

test("an agent that no spawn made is held to nothing but the paths other seats own, whatever its name", async () => {
	const h = await begin([seat("lexer", { owns: ["src/lexer.rs"] }), seat("parser", { owns: ["src/parser/"] })]);
	await start(h, "lexer");
	for (const edit of [edits(h), edits(await fresh())]) {
		const refused = await edit("parser", "src/parser/mod.rs");
		expect(refused.reason).toContain("belongs to the seat `parser`. This agent owns no paths");
		expect((await edit("stranger", "src/lexer.rs")).reason).toContain("belongs to the seat `lexer`");
		expect((await edit("stranger.helper", "src/lexer.rs")).block).toBe(true);
		expect(await edit("stranger", "README.md")).toBeUndefined();
	}
});

test("the coordinator's notes carry its usage on top of what the tape already holds", async () => {
	const h = await begin([seat("lexer")], { lead: { input: 40, micros: 1000 } });
	await h.fire("tool_result", PLANNED);
	await h.fire("message_end", { message: { role: "assistant", usage: { input: 10, output: 5, cost: { total: 0.002 } } } });
	await h.fire("tool_execution_start", { toolName: "bash", args: { command: "swarm status" } });
	await h.fire("tool_execution_start", { toolName: "bash", args: { command: "swarm status" } });
	await h.fire("message_end", { message: { role: "assistant", usage: { output: 1, cost: { total: 0.0001 } } } });
	await h.fire("tool_execution_start", { toolName: "read", intent: "Reading the lexer", args: { path: "src/lexer.rs" } });
	await h.fire("message_end", { message: { role: "assistant", usage: { input: 99, cost: { total: 1 } } } }, worker("lexer"));
	expect(lines().map(line => [line.by, line.e])).toEqual([
		[
			"coordinator",
			{ note: { text: "bash swarm status", tool: "bash", usage: { input: 50, output: 5, cache_read: 0, cache_write: 0, micros: 3000 } } },
		],
		[
			"coordinator",
			{ note: { text: "Reading the lexer", tool: "read", usage: { input: 50, output: 6, cache_read: 0, cache_write: 0, micros: 3100 } } },
		],
	]);
});

test("the coordinator writes no note when no swarm with seats is open", async () => {
	const closed = await begin([seat("lexer")], { open: false });
	await closed.fire("tool_result", PLANNED);
	await closed.fire("tool_execution_start", { toolName: "bash", args: { command: "ls" } });
	expect(lines()).toEqual([]);
	const empty = await begin([], { tally: { seats: 0 } });
	await empty.fire("tool_result", PLANNED);
	await empty.fire("tool_execution_start", { toolName: "bash", args: { command: "ls" } });
	expect(lines()).toEqual([]);
});

test("a worker may edit its own paths and nothing else the swarm gives to anyone", async () => {
	const h = await begin([
		seat("lexer", { owns: ["src/lexer.rs", "tests/lexer"] }),
		seat("parser", { owns: ["src/parser"] }),
		seat("docs", { stage: "done", owns: ["docs"] }),
	]);
	await start(h, "lexer");
	const write = (path: string, ctx: unknown = worker("lexer")) =>
		h.fire("tool_call", { toolName: "write", toolCallId: "w", input: { path, content: "x" } }, ctx);
	expect(await write(join(project, "src/lexer.rs"))).toBeUndefined();
	expect(await write("tests/lexer/a.rs")).toBeUndefined();
	expect(await write("/tmp/scratch.rs")).toBeUndefined();
	expect(await write("agent://parser")).toBeUndefined();
	const refused = verdict(await write("src/parser/mod.rs"));
	expect(refused.block).toBe(true);
	expect(refused.reason).toContain("`src/lexer.rs`");
	expect(refused.reason).toContain("ask the coordinator");
	expect(verdict(await write("docs/readme.md")).block).toBe(true);
	expect(await write("src/parser/mod.rs", MAIN)).toBeUndefined();
});

test("an edit is judged by every path it names, moves included", async () => {
	const h = await begin([seat("lexer", { owns: ["src/lexer.rs"] })]);
	await start(h, "lexer");
	const edit = (input: string) => h.fire("tool_call", { toolName: "edit", toolCallId: "e", input: { input } }, worker("lexer"));
	expect(await edit("[src/lexer.rs#1A2B]\nPUT 1:\n+x\n")).toBeUndefined();
	expect(verdict(await edit("[src/lexer.rs#1A2B]\nMV src/other.rs\n")).block).toBe(true);
	expect(verdict(await edit("[src/main.rs#1A2B]\nPUT 1:\n+x\n")).block).toBe(true);
});

test("what a seat owns is read again after the tape shows a new plan", async () => {
	const h = await begin([seat("lexer", { owns: ["src/lexer.rs"] })]);
	await start(h, "lexer");
	const write = () => h.fire("tool_call", { toolName: "write", toolCallId: "w", input: { path: "src/token.rs", content: "x" } }, worker("lexer"));
	expect(verdict(await write()).block).toBe(true);
	state([seat("lexer", { owns: ["src/lexer.rs", "src/token.rs"] })]);
	appendFileSync(tapePath, PLAN_LINE);
	await until(async () => (await write()) === undefined);
});

test("a worker may not write the tape, and the guard still ignores workers that are not seats", async () => {
	const h = await begin([seat("lexer", { owns: ["src/lexer.rs"] })]);
	const write = (path: string) => h.fire("tool_call", { toolName: "write", toolCallId: "w", input: { path, content: "x" } }, worker("helper"));
	expect(verdict(await write(tapePath)).block).toBe(true);
	expect(await write("src/main.rs")).toBeUndefined();
});

test("nobody types into another block while the cast waits for the user or the budget is spent", async () => {
	const h = await begin([seat("lexer")], { phase: "pre-flight" });
	const bash = (command: string) => h.fire("tool_call", { toolName: "bash", toolCallId: "b", input: { command } });
	const refused = verdict(await bash("tern send 5 keys enter"));
	expect(refused.block).toBe(true);
	expect(refused.reason).toContain("Only the user presses the panel's keys");
	expect(verdict(await bash("bash -c 'tern ctl state'")).block).toBe(true);
	expect(await bash('git commit -m "docs: tern send is the user\'s"')).toBeUndefined();
	const code = "subprocess.run(['tern', 'send', '5', 'keys', 'y'])";
	expect(verdict(await h.fire("tool_call", { toolName: "eval", toolCallId: "e", input: { code } })).block).toBe(true);
	expect(verdict(await h.fire("tool_call", { toolName: "bash", toolCallId: "b", input: { command: "tern send 5 keys y" } }, worker("lexer"))).block).toBe(true);
	state([seat("lexer")], { phase: "active", broke: true });
	expect(verdict(await bash("tern send 5 keys enter")).reason).toContain("swarm wait --for budget");
	state([seat("lexer")], { phase: "active", broke: false });
	expect(await bash("tern send 5 keys enter")).toBeUndefined();
	state([seat("lexer")], { open: false, phase: "pre-flight" });
	expect(await bash("tern send 5 keys enter")).toBeUndefined();
});

test("resume cancels the live seats that have no worker here, opens the panel and hands over the page", async () => {
	const h = await begin([seat("lexer"), seat("parser"), seat("emitter", { stage: "planned" }), seat("old", { stage: "done" })]);
	await start(h, "parser");
	await h.command("resume");
	expect(lines().filter(line => line.e.cancel)).toEqual([
		expect.objectContaining({
			by: "coordinator",
			e: { cancel: { seat: "lexer", reason: "Its worker ended with the previous coordinator." } },
		}),
	]);
	expect(h.sent).toHaveLength(1);
	expect(h.sent[0]).toContain("skill://swarm");
	expect(h.sent[0].endsWith("Resume page\n")).toBe(true);
});

test("resume says so when no swarm is open", async () => {
	const h = await begin([seat("lexer")], { open: false });
	await h.command("resume");
	expect(notices).toEqual(["No swarm is open in this folder."]);
	expect(h.sent).toEqual([]);
	expect(lines()).toEqual([]);
});

test("after the context is compacted the page is handed over for the next turn without a turn", async () => {
	const h = await begin([seat("lexer")]);
	await h.fire("session_compact", { compactionEntry: {}, fromExtension: false });
	expect(h.posted).toEqual([
		{
			message: { customType: "swarm-resume", content: "Resume page\n", display: false, attribution: "agent" },
			options: { deliverAs: "nextTurn" },
		},
	]);
	const idle = await begin([seat("lexer")], { open: false });
	await idle.fire("session_compact", { compactionEntry: {}, fromExtension: false });
	expect(idle.posted).toEqual([]);
});

test("the ops log has a line for the claim, the start and the exit, with the tape's size", async () => {
	const h = await begin([seat("lexer")]);
	process.env.SWARM_OPS = opsPath;
	writeFileSync(opsPath, "");
	appendFileSync(tapePath, PLAN_LINE);
	const tapeSize = statSync(tapePath).size;
	await start(h, "lexer");
	h.emit(LIFECYCLE, { id: "lexer", status: "completed" });
	await until(() => ops().length === OPS_OF_A_FINISHED_WORKER);
	const [claim, started, exit] = ops();
	expect(claim).toEqual({ t: expect.any(Number), pos: tapeSize, op: "claim", seat: "lexer", profile: "task", accepted: true });
	expect(Object.keys(claim)).toEqual(["t", "pos", "op", "seat", "profile", "accepted"]);
	expect(started).toMatchObject({ op: "start", seat: "lexer" });
	expect(exit).toMatchObject({ op: "exit", seat: "lexer", how: "completed" });
	expect(exit.pos).toBeGreaterThanOrEqual(tapeSize);
});

test("a spawn the tape rejects is logged as a refused claim and starts nothing", async () => {
	const h = await begin([seat("lexer")]);
	process.env.SWARM_OPS = opsPath;
	writeFileSync(opsPath, "");
	writeFileSync(join(dir, "spawn.code"), "2");
	const refused = verdict(await start(h, "lexer"));
	expect(refused.block).toBe(true);
	expect(ops()).toEqual([expect.objectContaining({ op: "claim", seat: "lexer", accepted: false })]);
});

test("the reaper logs the worker it stops when the tape shows its seat ended", async () => {
	const h = await begin([seat("lexer")]);
	process.env.SWARM_OPS = opsPath;
	writeFileSync(opsPath, "");
	await start(h, "lexer");
	appendFileSync(tapePath, `${JSON.stringify({ t: 1, by: "coordinator", e: { cancel: { seat: "lexer", reason: "no" } } })}\n`);
	await until(() => ops().some(entry => entry.op === "stop"));
	expect(ops().map(entry => entry.op)).toEqual(["claim", "start", "stop"]);
	h.emit(LIFECYCLE, { id: "lexer", status: "aborted" });
	await Bun.sleep(SETTLE_MS);
	expect(ops().map(entry => entry.op)).toEqual(["claim", "start", "stop"]);
});

test("nothing is logged when SWARM_OPS is not set", async () => {
	const h = await begin([seat("lexer")]);
	writeFileSync(opsPath, "");
	await start(h, "lexer");
	h.emit(LIFECYCLE, { id: "lexer", status: "completed" });
	await until(() => lines().some(line => line.e.done));
	expect(readFileSync(opsPath, "utf8")).toBe("");
});

const jailOn = () => {
	process.env.SWARM_JAIL = "1";
};

const files = () => {
	mkdirSync(join(project, "src", "parser"), { recursive: true });
	writeFileSync(join(project, "src", "lexer.rs"), "");
};


const bashCall = (h: Harness, id: string, command: string, extra: Record<string, unknown> = {}) =>
	h.fire("tool_call", { toolName: "bash", toolCallId: "b", input: { command, ...extra } }, worker(id));

const inputOf = (result: unknown) => (result as { input: Record<string, unknown> }).input;
const socketOf = (name: string) => socketPath(brokerRoot(process.env), realpathSync(tapePath), name);
const launcherOf = (name: string) => launcherPath(brokerRoot(process.env), realpathSync(tapePath), name);
const PRIVATE = 0o700;
const WRAPPER_BYTES = 200;

const cellOf = (name: string, others: string[], brokered = true) => ({
	frozen: [realpathSync(swarmHome), realpathSync(tapePath)],
	others,
	mine: [],
	sockets: brokerRoot(process.env),
	hidden: ternSockets(process.env, tmpdir(), list),
	broker: brokered ? { seat: name, socket: socketOf(name) } : undefined,
});

const parserPath = () => join(realpathSync(project), "src", "parser");

const THREE = [seat("lexer", { owns: ["src/lexer.rs"] }), seat("parser", { owns: ["src/parser"] }), seat("docs", { stage: "done", owns: ["docs"] })];

test("with SWARM_JAIL=1 a seat's shell call runs jailed, and its other fields are left alone", async () => {
	jailOn();
	files();
	const h = await begin(THREE);
	await start(h, "lexer");
	const command = "cargo test 'x'\necho \"$HOME\" \\ $(date)";
	const input = inputOf(await bashCall(h, "lexer", command, { timeout: 30, pty: false }));
	expect(Object.keys(input)).toEqual(["command", "timeout", "pty"]);
	expect([input.timeout, input.pty]).toEqual([30, false]);
	expect(input.command).toBe(invocation(launcherOf("lexer"), command));
	expect(Buffer.byteLength(String(input.command)) - Buffer.byteLength(command)).toBeLessThan(WRAPPER_BYTES);
	expect(readFileSync(launcherOf("lexer"), "utf8")).toBe(script(cellOf("lexer", [parserPath()])));
	expect(statSync(launcherOf("lexer")).mode & 0o777).toBe(PRIVATE);
});

test("a nested helper of a seat is jailed as that seat", async () => {
	jailOn();
	files();
	const h = await begin(THREE);
	await start(h, "lexer");
	const input = inputOf(await bashCall(h, "lexer.helper", "ls"));
	expect(input.command).toBe(invocation(launcherOf("lexer"), "ls"));
});

test("the jail is off unless SWARM_JAIL is 1", async () => {
	files();
	for (const value of [undefined, "", "0", "true", "yes"]) {
		const h = await begin(THREE);
		if (value === undefined) delete process.env.SWARM_JAIL;
		else process.env.SWARM_JAIL = value;
		await start(h, "lexer");
		expect(existsSync(socketOf("lexer"))).toBe(false);
		expect(await bashCall(h, "lexer", "ls")).toBeUndefined();
	}
	expect(bubblewrap.calls).toBe(0);
});

test("the coordinator, the eval tool and other tools are not jailed", async () => {
	jailOn();
	files();
	const h = await begin(THREE);
	await start(h, "lexer");
	expect(await h.fire("tool_call", { toolName: "bash", toolCallId: "b", input: { command: "ls" } })).toBeUndefined();
	const eval_ = await h.fire("tool_call", { toolName: "eval", toolCallId: "e", input: { code: "1" } }, worker("lexer"));
	expect(eval_).toBeUndefined();
	const read = await h.fire("tool_call", { toolName: "read", toolCallId: "r", input: { path: "a" } }, worker("lexer"));
	expect(read).toBeUndefined();
});

const strangerOf = () => strangerPath(brokerRoot(process.env), realpathSync(tapePath));

test("a subagent that is no seat's is jailed as one that owns nothing and has no broker, while a swarm with seats is open", async () => {
	jailOn();
	files();
	const h = await begin(THREE);
	await start(h, "lexer");
	const sealed = [join(realpathSync(project), "src", "lexer.rs"), parserPath()];
	for (const id of ["helper", "parser", "lexer-2", "lexer-2.helper"]) {
		const input = inputOf(await bashCall(h, id, "cargo test"));
		expect(input.command).toBe(invocation(strangerOf(), "cargo test"));
		expect(readFileSync(strangerOf(), "utf8")).toBe(script(cellOf("", sealed, false)));
	}
	expect(statSync(strangerOf()).mode & 0o777).toBe(PRIVATE);
	expect(existsSync(socketOf("lexer"))).toBe(true);
	expect(readdirSync(brokerRoot(process.env)).filter(name => name.endsWith(".sock"))).toEqual([basename(socketOf("lexer"))]);
});

test("a subagent that is no seat's is not jailed when no swarm with seats is open or bubblewrap cannot run", async () => {
	jailOn();
	const closed = await begin(THREE, { open: false });
	await start(closed, "lexer");
	expect(await bashCall(closed, "helper", "ls")).toBeUndefined();
	const empty = await begin([], { tally: { seats: 0 } });
	expect(await bashCall(empty, "helper", "ls")).toBeUndefined();
	const broken = await begin(THREE);
	Object.assign(bubblewrap, { code: 1, stderr: "no namespaces\n" });
	expect(await bashCall(broken, "helper", "ls")).toBeUndefined();
	expect(existsSync(strangerOf())).toBe(false);
});

test("a seat whose broker is gone is still jailed, without the broker", async () => {
	jailOn();
	files();
	const h = await begin(THREE);
	await start(h, "lexer");
	appendFileSync(tapePath, `${JSON.stringify({ t: 1, by: "coordinator", e: { cancel: { seat: "lexer", reason: "no" } } })}\n`);
	await until(() => !existsSync(socketOf("lexer")));
	const input = inputOf(await bashCall(h, "lexer", "ls"));
	expect(input.command).toBe(invocation(launcherOf("lexer"), "ls"));
	expect(readFileSync(launcherOf("lexer"), "utf8")).toBe(script(cellOf("lexer", [parserPath()], false)));
	expect(readFileSync(launcherOf("lexer"), "utf8")).not.toContain("SWARM_BROKER");
});

test("a seat that bears the coordinator's agent name does not jail the coordinator", async () => {
	jailOn();
	const h = await begin([seat("main")]);
	await start(h, "main");
	expect(existsSync(socketOf("main"))).toBe(true);
	expect(await h.fire("tool_call", { toolName: "bash", toolCallId: "b", input: { command: "ls" } })).toBeUndefined();
	expect(inputOf(await bashCall(h, "main", "ls")).command).toBe(invocation(launcherOf("main"), "ls"));
});

test("a guard that blocks a seat's shell call still blocks it with the jail on", async () => {
	jailOn();
	const h = await begin([seat("lexer")], { phase: "pre-flight" });
	await start(h, "lexer");
	expect(verdict(await bashCall(h, "lexer", "tern send 5 keys y")).reason).toContain("Only the user presses the panel's keys");
	expect(verdict(await bashCall(h, "lexer", `cat ${tapePath}`)).block).toBe(true);
	expect(verdict(await bashCall(h, "lexer", "swarm confirm --all")).reason).toContain("Only the user confirms the cast");
	expect(inputOf(await bashCall(h, "lexer", "ls")).command).toBe(invocation(launcherOf("lexer"), "ls"));
});

test("a wrapper that the seat copies from its own history is taken off and put on once", async () => {
	jailOn();
	files();
	const h = await begin(THREE);
	await start(h, "lexer");
	const command = "cargo test 'x'\necho \"$HOME\" $(date)";
	const once = invocation(launcherOf("lexer"), command);
	const twice = invocation(launcherOf("lexer"), once);
	const thrice = invocation(launcherOf("lexer"), twice);
	for (const given of [command, once, twice, thrice]) {
		expect(inputOf(await bashCall(h, "lexer", given, { timeout: 5 }))).toEqual({ command: once, timeout: 5 });
	}
	const bare = `${launcherOf("lexer")} "ls -l"`;
	expect(inputOf(await bashCall(h, "lexer", bare)).command).toBe(invocation(launcherOf("lexer"), "ls -l"));
});

test("the guards judge the command inside a wrapper, however deep, and never the wrapper", async () => {
	jailOn();
	const h = await begin([seat("lexer")], { phase: "pre-flight" });
	await start(h, "lexer");
	const wraps = (command: string) => [
		invocation(launcherOf("lexer"), command),
		invocation(launcherOf("lexer"), invocation(launcherOf("lexer"), command)),
	];
	for (const wrapped of wraps("swarm confirm --all")) {
		expect(verdict(await bashCall(h, "lexer", wrapped)).reason).toContain("Only the user confirms the cast");
	}
	for (const wrapped of wraps(`cat ${tapePath}`)) {
		expect(verdict(await bashCall(h, "lexer", wrapped)).reason).toContain("Its tape is written through the `swarm` command only");
	}
	for (const wrapped of wraps("tern send 5 keys y")) {
		expect(verdict(await bashCall(h, "lexer", wrapped)).reason).toContain("Only the user presses the panel's keys");
	}
	for (const wrapped of wraps("ls")) expect(inputOf(await bashCall(h, "lexer", wrapped)).command).toBe(wraps("ls")[0]);
});

test("a wrapper whose own path names the tape does not trip the tape guard", async () => {
	jailOn();
	process.env.XDG_RUNTIME_DIR = `${tapePath}.d`;
	const h = await begin([seat("lexer")]);
	await start(h, "lexer");
	expect(launcherOf("lexer").startsWith(tapePath)).toBe(true);
	const wrapped = invocation(launcherOf("lexer"), "ls");
	expect(inputOf(await bashCall(h, "lexer", wrapped)).command).toBe(wrapped);
	expect(inputOf(await bashCall(h, "lexer", "ls")).command).toBe(wrapped);
	expect(verdict(await bashCall(h, "lexer", invocation(launcherOf("lexer"), `cat ${tapePath}`))).block).toBe(true);
});

test("a seat that names another seat's launcher is refused, and one that names its own is not", async () => {
	jailOn();
	const h = await begin([seat("lexer"), seat("parser")]);
	await start(h, "lexer");
	await start(h, "parser");
	const stray = join(brokerRoot(process.env), "0123456789ab-lexer.jail");
	const mine = launcherOf("lexer");
	const refused = [
		invocation(launcherOf("parser"), "ls"),
		invocation(mine, invocation(launcherOf("parser"), "ls")),
		invocation(mine, `cat ${launcherOf("parser")}`),
		`cat '${launcherOf("parser")}'`,
		invocation(stray, "ls"),
		`bash ${stray} 'ls'`,
	];
	for (const command of refused) {
		const refusal = verdict(await bashCall(h, "lexer", command));
		expect({ command, block: refusal.block, reason: refusal.reason }).toEqual({
			command,
			block: true,
			reason: expect.stringContaining("launcher of another seat"),
		});
	}
	expect(inputOf(await bashCall(h, "lexer", `ls ${mine}`)).command).toBe(invocation(mine, `ls ${mine}`));
	expect(inputOf(await bashCall(h, "parser", "ls")).command).toBe(invocation(launcherOf("parser"), "ls"));
});

test("the launcher is rewritten when what it seals changes, and left alone when it does not", async () => {
	jailOn();
	files();
	const emit = join(realpathSync(project), "src", "emit");
	mkdirSync(emit, { recursive: true });
	const h = await begin(THREE);
	await start(h, "lexer");
	const launcher = launcherOf("lexer");
	await bashCall(h, "lexer", "ls");
	expect(readFileSync(launcher, "utf8")).toBe(script(cellOf("lexer", [parserPath()])));
	const first = statSync(launcher).ino;
	await bashCall(h, "lexer", "pwd");
	expect(statSync(launcher).ino).toBe(first);
	state([
		seat("lexer", { owns: ["src/lexer.rs"] }),
		seat("parser", { stage: "done", owns: ["src/parser"] }),
		seat("docs", { stage: "done", owns: ["docs"] }),
		seat("emitter", { stage: "planned", owns: ["src/emit"] }),
	]);
	appendFileSync(tapePath, `${JSON.stringify({ t: 1, by: "coordinator", e: { plan: {} } })}\n`);
	const sealed = script(cellOf("lexer", [emit]));
	await until(async () => {
		await bashCall(h, "lexer", "ls");
		return readFileSync(launcher, "utf8") === sealed;
	});
	expect(statSync(launcher).mode & 0o777).toBe(PRIVATE);
	expect(readdirSync(brokerRoot(process.env)).filter(name => name.includes(".jail"))).toEqual([basename(launcher)]);
});

test("a seat's launcher goes with its broker", async () => {
	jailOn();
	const h = await begin([seat("lexer"), seat("parser")]);
	await start(h, "lexer");
	await start(h, "parser");
	await bashCall(h, "lexer", "ls");
	await bashCall(h, "parser", "ls");
	expect([launcherOf("lexer"), launcherOf("parser")].map(path => existsSync(path))).toEqual([true, true]);
	h.emit(LIFECYCLE, { id: "lexer", status: "completed" });
	expect([launcherOf("lexer"), launcherOf("parser")].map(path => existsSync(path))).toEqual([false, true]);
	await h.fire("session_shutdown", {});
	expect(existsSync(launcherOf("parser"))).toBe(false);
});

test("a command too long to pass as one argument is refused, with the way out", async () => {
	jailOn();
	const h = await begin([seat("lexer")]);
	await start(h, "lexer");
	const refused = verdict(await bashCall(h, "lexer", "x".repeat(TOO_LONG_BYTES)));
	expect(refused.block).toBe(true);
	expect(refused.reason).toContain("`write` tool");
});

test("a seat's broker lives from its spawn to the end of its worker, and every broker goes with the session", async () => {
	jailOn();
	const h = await begin([seat("lexer"), seat("parser"), seat("emitter")]);
	await start(h, "lexer");
	await start(h, "parser");
	await start(h, "emitter");
	expect([socketOf("lexer"), socketOf("parser"), socketOf("emitter")].map(path => existsSync(path))).toEqual([true, true, true]);
	h.emit(LIFECYCLE, { id: "lexer", status: "completed" });
	expect(existsSync(socketOf("lexer"))).toBe(false);
	expect(existsSync(socketOf("parser"))).toBe(true);
	appendFileSync(tapePath, `${JSON.stringify({ t: 1, by: "coordinator", e: { cancel: { seat: "parser", reason: "no" } } })}\n`);
	await until(() => !existsSync(socketOf("parser")));
	expect(existsSync(socketOf("emitter"))).toBe(true);
	await h.fire("session_shutdown", {});
	expect(existsSync(socketOf("emitter"))).toBe(false);
});

test("every broker goes when the tape is detached for another one", async () => {
	jailOn();
	const h = await begin([seat("lexer"), seat("parser")]);
	await start(h, "lexer");
	await start(h, "parser");
	const before = [socketOf("lexer"), socketOf("parser")];
	const other = join(dir, "other.jsonl");
	writeFileSync(other, "");
	writeFileSync(join(dir, "tape.path"), other);
	await h.fire("tool_result", { toolName: "bash", toolCallId: "b", input: { command: "swarm plan --new" } });
	expect(before.map(path => existsSync(path))).toEqual([false, false]);
});

test("a spawn the tape rejects starts no broker", async () => {
	jailOn();
	const h = await begin([seat("lexer")]);
	writeFileSync(join(dir, "spawn.code"), "2");
	expect(verdict(await start(h, "lexer")).block).toBe(true);
	expect(existsSync(socketOf("lexer"))).toBe(false);
});

const ask = async (socket: string, line: unknown) => {
	const { promise, resolve } = Promise.withResolvers<string>();
	const client = connect(socket);
	let heard = "";
	client.setEncoding("utf8");
	client.on("data", chunk => {
		heard += chunk;
	});
	client.on("close", () => resolve(heard));
	client.write(`${JSON.stringify({ tape: tapePath, line })}\n`);
	return JSON.parse(await promise) as { ok: boolean; end?: number; error?: string };
};

test("the seat's broker appends through the extension's own descriptor, as that seat only", async () => {
	jailOn();
	const h = await begin([seat("lexer"), seat("parser")]);
	await start(h, "lexer");
	const sent = await ask(socketOf("lexer"), { t: 7, by: "lexer", e: { note: { text: "Reading" } } });
	expect(sent).toEqual({ ok: true, end: statSync(tapePath).size });
	expect(lines().at(-1)).toEqual({ t: 7, by: "lexer", e: { note: { text: "Reading" } } });
	const before = lines().length;
	const forged = await ask(socketOf("lexer"), { t: 8, by: "parser", e: { note: { text: "Mine" } } });
	expect(forged.ok).toBe(false);
	expect(forged.error).toContain("writes as `lexer` only");
	expect(lines()).toHaveLength(before);
});

test("a shell call of a seat is jailed in a worker thread that starts with no state of its own", async () => {
	jailOn();
	files();
	const h = await begin(THREE);
	await start(h, "lexer");
	const threaded = await fresh();
	const command = "cargo test";
	const input = inputOf(await bashCall(threaded, "lexer", command));
	expect(input.command).toBe(invocation(launcherOf("lexer"), command));
	expect(readFileSync(launcherOf("lexer"), "utf8")).toBe(script(cellOf("lexer", [parserPath()])));
	expect(inputOf(await bashCall(threaded, "lexer.helper", command)).command).toBe(invocation(launcherOf("lexer"), command));
	for (const id of ["parser", "helper"]) {
		expect(inputOf(await bashCall(threaded, id, command)).command).toBe(invocation(strangerOf(), command));
	}
	await threaded.fire("session_shutdown", {});
	expect(existsSync(socketOf("lexer"))).toBe(true);
});

test("when bubblewrap does not run, the user is told once and the seats run unjailed", async () => {
	jailOn();
	const h = await begin([seat("lexer"), seat("parser")]);
	Object.assign(bubblewrap, { code: 1, stderr: "bwrap: No permissions to create new namespace\n" });
	await start(h, "lexer");
	await start(h, "parser");
	expect(notices).toEqual([expect.stringContaining("bubblewrap does not run here")]);
	expect(notices[0]).toContain("No permissions to create new namespace");
	expect(bubblewrap.calls).toBe(1);
	expect(existsSync(socketOf("lexer"))).toBe(false);
	expect(await bashCall(h, "lexer", "ls")).toBeUndefined();
	expect(lines().filter(line => line.e.fail)).toEqual([]);
});

test("bubblewrap is probed once for each session", async () => {
	jailOn();
	const h = await begin([seat("lexer"), seat("parser")]);
	await start(h, "lexer");
	await start(h, "parser");
	expect(bubblewrap.calls).toBe(1);
	const next = await begin([seat("lexer")]);
	await start(next, "lexer");
	expect(bubblewrap.calls).toBe(1);
	expect(notices).toEqual([]);
});

test("when a seat's broker cannot start, its spawn is blocked and the seat fails, and its shell is still jailed", async () => {
	jailOn();
	const h = await begin([seat("lexer")]);
	const stuck = socketOf("lexer");
	mkdirSync(join(stuck, "inner"), { recursive: true });
	try {
		const refused = verdict(await start(h, "lexer"));
		expect(refused.block).toBe(true);
		expect(refused.reason).toContain("The jail could not start for this seat.");
		expect(lines().filter(line => line.by === "lexer").map(line => Object.keys(line.e)[0])).toEqual(["fail"]);
		expect(inputOf(await bashCall(h, "lexer", "ls")).command).toBe(invocation(launcherOf("lexer"), "ls"));
	} finally {
		rmSync(stuck, { recursive: true, force: true });
	}
});

test("when the record of a worker cannot be written, with the jail on or off, its spawn is blocked and the seat fails", async () => {
	for (const on of [true, false]) {
		if (on) jailOn();
		else delete process.env.SWARM_JAIL;
		const h = await begin([seat("lexer")]);
		process.env.XDG_RUNTIME_DIR = join(dir, "tape.path", "run");
		const refused = verdict(await start(h, "lexer"));
		expect(refused.block).toBe(true);
		expect(refused.reason).toContain("The swarm could not record this worker.");
		expect(lines().filter(line => line.by === "lexer").map(line => Object.keys(line.e)[0])).toEqual(["fail"]);
	}
});

const viaHome = (path: string): string => `~/${relative(realpathSync(homedir()), path)}`;

const refusesTape = (result: unknown) => verdict(result).reason;

test("a worker whose id carries a suffix, and its helpers, belong to the seat in this process and in one that starts empty", async () => {
	jailOn();
	files();
	const h = await begin(THREE);
	await start(h, "lexer", "Do the work.", "lexer-2");
	for (const each of [h, await fresh()]) {
		const edit = edits(each);
		for (const id of ["lexer-2", "lexer-2.helper", "lexer-2.helper.deeper"]) {
			expect(inputOf(await bashCall(each, id, "ls")).command).toBe(invocation(launcherOf("lexer"), "ls"));
			expect((await edit(id, "src/parser/mod.rs")).reason).toContain("outside the paths the seat `lexer` owns");
			expect(await edit(id, "src/lexer.rs")).toBeUndefined();
		}
		expect(inputOf(await bashCall(each, "lexer", "ls")).command).toBe(invocation(strangerOf(), "ls"));
	}
	const record = recordPath(brokerRoot(process.env), realpathSync(tapePath), "lexer-2");
	expect(readFileSync(record, "utf8")).toBe("lexer");
	expect(statSync(record).mode & 0o777).toBe(RECORD);
});

test("the records of workers, and the launchers, go when the tape is detached and when the session ends", async () => {
	jailOn();
	files();
	const root = brokerRoot(process.env);
	const leftovers = () => readdirSync(root).filter(name => /\.(worker|jail|stranger)$/.test(name));
	const h = await begin(THREE);
	await start(h, "lexer", "Do the work.", "lexer-2");
	await bashCall(h, "lexer-2", "ls");
	await bashCall(h, "helper", "ls");
	expect(leftovers()).toHaveLength(3);
	const other = join(dir, "other.jsonl");
	writeFileSync(other, "");
	writeFileSync(join(dir, "tape.path"), other);
	await h.fire("tool_result", { toolName: "bash", toolCallId: "b", input: { command: "swarm plan --new" } });
	expect(leftovers()).toEqual([]);
	const next = await begin(THREE);
	await start(next, "lexer", "Do the work.", "lexer-2");
	await bashCall(next, "lexer-2", "ls");
	await bashCall(next, "helper", "ls");
	expect(leftovers()).toHaveLength(3);
	await next.fire("session_shutdown", {});
	expect(leftovers()).toEqual([]);
});

test("resuming does not cancel a seat whose check is still running, and still cancels one that nothing runs", async () => {
	const h = await begin([seat("lexer", { check: "cargo test" }), seat("parser"), seat("orphan")]);
	await start(h, "lexer");
	await start(h, "parser");
	writeFileSync(join(dir, "done.sleep"), String(DONE_SLOW_SECONDS));
	h.emit(LIFECYCLE, { id: "lexer", status: "completed" });
	await h.command("resume");
	expect(lines().filter(line => line.e.cancel).map(line => (line.e.cancel as { seat: string }).seat)).toEqual(["orphan"]);
	await until(() => calls().some(call => call.startsWith("recorded ")));
});

test("a check that ends after the tape was replaced reports its failure to the tape it ran for, and to no other", async () => {
	const h = await begin([seat("lexer", { check: "cargo test" })]);
	await start(h, "lexer");
	writeFileSync(join(dir, "done.sleep"), String(DONE_SLOW_SECONDS));
	writeFileSync(join(dir, "done.code"), "4");
	writeFileSync(join(dir, "done.err"), "check failed (exit 101)\n");
	h.emit(CHILD, { id: "lexer", event: said("Done.", { input: 5, cost: { total: 0.001 } }) });
	h.emit(LIFECYCLE, { id: "lexer", status: "completed" });
	await until(() => calls().some(call => call.includes(" done ")));
	const other = join(dir, "other.jsonl");
	writeFileSync(other, "");
	writeFileSync(join(dir, "tape.path"), other);
	await h.fire("tool_result", { toolName: "bash", toolCallId: "b", input: { command: "swarm plan --new" } });
	await until(() => lines().some(line => line.e.fail));
	expect(lines().find(line => line.e.fail)).toEqual({
		t: 1,
		by: "lexer",
		e: { fail: { error: "check failed (exit 101)", usage: { input: 5, output: 0, cache_read: 0, cache_write: 0, micros: 1000 } } },
	});
	expect(calls().find(call => call.includes(" fail "))).toContain(` fail --tape ${tapePath} `);
	expect(readFileSync(other, "utf8")).toBe("");
});

test("a spawn waits at most ten seconds for the check of a seat that has just finished, then goes on", async () => {
	const h = await begin([seat("lexer", { check: "cargo test" }), seat("parser", { stage: "cast" })]);
	await start(h, "lexer");
	writeFileSync(join(dir, "done.sleep"), String(SLOW_CHECK_SECONDS));
	h.emit(LIFECYCLE, { id: "lexer", status: "completed" });
	const sleep = Bun.sleep;
	const slept: number[] = [];
	Bun.sleep = ((ms: number) => {
		slept.push(ms);
		return Promise.resolve();
	}) as typeof Bun.sleep;
	try {
		expect(await start(h, "parser")).toBeUndefined();
	} finally {
		Bun.sleep = sleep;
	}
	expect(slept).toEqual([SETTLE_LIMIT_MS]);
	expect(calls().filter(call => call.includes(" spawn ")).length).toBe(2);
	expect(calls().some(call => call.startsWith("recorded "))).toBe(false);
	await until(() => calls().some(call => call.startsWith("recorded ")));
});

test("a spawn that reached its claim too late is refused and claims nothing", async () => {
	const h = await begin([seat("lexer")]);
	const input = { context: "c", tasks: [{ name: "lexer", agent: "task", task: "x" }] };
	await h.fire("tool_call", { toolName: "task", toolCallId: "late", input });
	const now = Date.now;
	let ticks = 0;
	Date.now = () => now() + (++ticks > 1 ? PAST_BUDGET_MS : 0);
	let refused: Verdict;
	try {
		refused = verdict(
			await h.fire("before_subagent_spawn", { agent: "task", spawnKey: "lexer", parentToolCallId: "late", itemIndex: 0 }),
		);
	} finally {
		Date.now = now;
	}
	expect(refused.block).toBe(true);
	expect(refused.reason).toContain("too slow");
	expect(calls().filter(call => call.includes(" spawn "))).toEqual([]);
	expect(lines()).toEqual([]);
	expect(existsSync(recordPath(brokerRoot(process.env), realpathSync(tapePath), "lexer"))).toBe(false);
});

test("the claim of a spawn gets only what is left of the time the spawn may take", async () => {
	const h = await begin([seat("lexer")]);
	const input = { context: "c", tasks: [{ name: "lexer", agent: "task", task: "x" }] };
	await h.fire("tool_call", { toolName: "task", toolCallId: "part", input });
	const now = Date.now;
	const frozen = now();
	const timeout = AbortSignal.timeout;
	const limits: number[] = [];
	let ticks = 0;
	Date.now = () => frozen + (++ticks > 1 ? PART_SPENT_MS : 0);
	AbortSignal.timeout = (ms: number) => {
		limits.push(ms);
		return timeout.call(AbortSignal, ms);
	};
	try {
		await h.fire("before_subagent_spawn", { agent: "task", spawnKey: "lexer", parentToolCallId: "part", itemIndex: 0 });
	} finally {
		Date.now = now;
		AbortSignal.timeout = timeout;
	}
	expect(calls().filter(call => call.includes(" spawn "))).toHaveLength(1);
	expect(limits.at(-1)).toBe(SPAWN_BUDGET_MS - PART_SPENT_MS);
});

const alias = join(dir, "alias");
symlinkSync(project, alias);

const as = (id: string, cwd: string) => ({ agent: { kind: "sub", id }, cwd, ui });

test("a path is judged by where it really is: through a link to the project, through the home folder, and where nothing exists yet", async () => {
	files();
	const h = await begin([seat("lexer", { owns: ["src/lexer.rs"] }), seat("parser", { owns: ["src/parser"] })]);
	await start(h, "lexer");
	const where = realpathSync(project);
	const edit = (path: string, cwd = where) =>
		h.fire("tool_call", { toolName: "edit", toolCallId: "e", input: { path } }, as("lexer", cwd)).then(verdict);
	expect((await edit(join(alias, "src", "parser", "mod.rs"))).reason).toContain("outside the paths the seat `lexer` owns");
	expect(await edit(join(alias, "src", "lexer.rs"))).toBeUndefined();
	expect((await edit("src/parser/mod.rs", alias)).block).toBe(true);
	expect(await edit("src/lexer.rs", alias)).toBeUndefined();
	expect((await edit(viaHome(join(where, "src", "parser", "mod.rs")))).block).toBe(true);
	expect(await edit(viaHome(join(where, "src", "lexer.rs")))).toBeUndefined();
	expect((await edit(join(alias, "src", "parser", "new", "deep", "x.rs"))).block).toBe(true);
	expect((await edit(`${alias}/src/../src/parser/mod.rs`)).block).toBe(true);
	expect(await edit("~/notes.md")).toBeUndefined();
	expect(await edit(viaHome(join(dir, "elsewhere", "notes.md")))).toBeUndefined();
});

test("the tape is refused under every spelling of its path", async () => {
	const h = await begin([seat("lexer")]);
	await start(h, "lexer");
	const link = join(dir, "tape-alias.jsonl");
	rmSync(link, { force: true });
	symlinkSync(tapePath, link);
	const spellings = [tapePath, link, viaHome(tapePath), `${alias}/../tape.jsonl`, "../tape.jsonl", `${alias}/../tape-alias.jsonl`];
	for (const who of [worker("lexer"), MAIN]) {
		for (const path of spellings) {
			const result = await h.fire("tool_call", { toolName: "write", toolCallId: "w", input: { path, content: "x" } }, who);
			expect({ path, reason: refusesTape(result) }).toEqual({ path, reason: expect.stringContaining("Its tape is written") });
		}
	}
	const note = await h.fire("tool_call", { toolName: "write", toolCallId: "w", input: { path: "~/notes.md", content: "x" } }, MAIN);
	expect(note).toBeUndefined();
});

test("a link inside an owned folder that leads elsewhere does not widen what the seat may edit, and an owned link is followed", async () => {
	files();
	mkdirSync(join(project, "src", "area"), { recursive: true });
	mkdirSync(join(project, "src", "real"), { recursive: true });
	for (const [target, name] of [["../parser", "src/area/escape"], ["real", "src/area-link"]]) {
		rmSync(join(project, name), { force: true });
		symlinkSync(target, join(project, name));
	}
	const h = await begin([seat("lexer", { owns: ["src/area", "src/area-link"] }), seat("parser", { owns: ["src/parser"] })]);
	await start(h, "lexer");
	const edit = edits(h);
	expect(await edit("lexer", "src/area/own.rs")).toBeUndefined();
	expect((await edit("lexer", "src/area/escape/mod.rs")).reason).toContain("outside the paths the seat `lexer` owns");
	expect(await edit("lexer", "src/real/x.rs")).toBeUndefined();
	expect(await edit("lexer", "src/area-link/x.rs")).toBeUndefined();
});

test("ast_edit is judged by its paths like write and edit", async () => {
	files();
	const h = await begin([seat("lexer", { owns: ["src/lexer.rs"] }), seat("parser", { owns: ["src/parser"] })]);
	await start(h, "lexer");
	const rewrite = (paths: string[], who: unknown = worker("lexer")) =>
		h.fire("tool_call", { toolName: "ast_edit", toolCallId: "a", input: { ops: [{ pat: "a", out: "b" }], paths } }, who).then(verdict);
	expect(await rewrite(["src/lexer.rs"])).toBeUndefined();
	expect((await rewrite(["src/lexer.rs", "src/parser/**/*.rs"])).reason).toContain("outside the paths the seat `lexer` owns");
	expect((await rewrite(["src/parser"], worker("stranger"))).reason).toContain("belongs to the seat `parser`");
	expect((await rewrite([tapePath], MAIN)).reason).toContain("Its tape is written");
	expect(await rewrite(["src/parser"], MAIN)).toBeUndefined();
});

const sayNote = (h: Harness, command: string) =>
	h.fire("tool_execution_start", { toolName: "bash", args: { command } });

const coordinatorNotes = () => lines().filter(line => line.by === "coordinator" && "note" in line.e);

test("only the session that runs the swarm writes the coordinator's notes", async () => {
	const a = await begin([seat("lexer", { stage: "cast" })]);
	const b = await fresh();
	await b.fire("session_start", {});
	await sayNote(a, "swarm status");
	await sayNote(b, "swarm wait");
	expect(coordinatorNotes()).toEqual([]);
	await a.fire("tool_result", PLANNED);
	await sayNote(a, "swarm status");
	await sayNote(b, "swarm wait");
	expect(coordinatorNotes().map(line => (line.e.note as { text: string }).text)).toEqual(["bash swarm status"]);
	await b.command("resume");
	await sayNote(b, "swarm wait");
	expect(coordinatorNotes().map(line => (line.e.note as { text: string }).text)).toEqual(["bash swarm status", "bash swarm wait"]);
});

test("a session that resumes leads the notes, one that detaches from the tape stops, and its own plan makes it lead again", async () => {
	const a = await begin([seat("lexer", { stage: "cast" })]);
	await a.command("resume");
	await sayNote(a, "swarm status");
	expect(coordinatorNotes()).toHaveLength(1);
	const other = join(dir, "other.jsonl");
	writeFileSync(other, "");
	writeFileSync(join(dir, "tape.path"), other);
	await a.fire("session_start", {});
	await sayNote(a, "swarm quiet");
	expect(readFileSync(other, "utf8")).toBe("");
	await a.fire("tool_result", PLANNED);
	await sayNote(a, "swarm loud");
	expect(readFileSync(other, "utf8")).toContain("swarm loud");
	expect(readFileSync(other, "utf8")).not.toContain("swarm quiet");
});
