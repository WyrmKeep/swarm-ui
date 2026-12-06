import { afterAll, afterEach, expect, test } from "bun:test";
import {
	chmodSync,
	closeSync,
	existsSync,
	fstatSync,
	mkdirSync,
	mkdtempSync,
	openSync,
	readFileSync,
	realpathSync,
	rmSync,
	statSync,
	symlinkSync,
	writeFileSync,
	writeSync,
} from "node:fs";
import { connect } from "node:net";
import { tmpdir, userInfo } from "node:os";
import { join } from "node:path";
import { type Broker, brokerRoot, isSeat, launcherPath, launchersIn, serve, socketPath } from "./broker";
import { install } from "./disk";
import { argv, BWRAP, type Cell, invocation, PROBE, script } from "./jail";

const PRIVATE_DIRECTORY = 0o700;
const OPEN_DIRECTORY = 0o755;
const REQUEST_LIMIT = 1 << 20;
const SOCKET_PATH_LIMIT = 104;
const BURST = 20;
const SWARM = join(import.meta.dir, "..", "target", "debug", "swarm");
const AGENT_MARKS = ["AGENT", "CLAUDECODE", "OMPCODE", "AI_AGENT", "SWARM_TAPE", "SWARM_BROKER", "SWARM_SEAT"];
const PLAN = JSON.stringify({
	goal: { title: "Prove the jail" },
	threads: [{ id: "t", title: "One thread" }],
	seats: [
		{ name: "s1", thread: "t", task: "one" },
		{ name: "s2", thread: "t", task: "two" },
	],
});
const profiles = (picks: string[]) =>
	JSON.stringify({
		profiles: [{ name: "old", tools: ["read"] }],
		picks: Object.fromEntries(picks.map(seat => [seat, { profile: "old" }])),
	});

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "swarm-broker-")));
const tape = join(scratch, "tape.jsonl");
const root = join(scratch, "run");
const brokers: Broker[] = [];
const made = [scratch];

type Reply = { ok: boolean; end?: number; error?: string };

const fd = (() => {
	writeFileSync(tape, "");
	return openSync(tape, "a+");
})();

const append = (bytes: Buffer): number => {
	if (writeSync(fd, bytes) !== bytes.length) throw new Error("short write");
	return fstatSync(fd).size;
};

const start = async (seat: string, over: { tape?: string; append?: typeof append } = {}) => {
	const broker = await serve(root, over.tape ?? tape, seat, over.append ?? append);
	brokers.push(broker);
	return broker;
};

afterAll(() => {
	for (const path of made) rmSync(path, { recursive: true, force: true });
});

afterEach(() => {
	for (const broker of brokers.splice(0)) broker.close();
	writeFileSync(tape, "");
});

const exchange = async (socket: string, payload: string, finish = false): Promise<Reply> => {
	const { promise, resolve, reject } = Promise.withResolvers<Reply>();
	const client = connect(socket);
	let heard = "";
	client.setEncoding("utf8");
	client.on("data", chunk => {
		heard += chunk;
	});
	client.on("error", reject);
	client.on("close", () => {
		try {
			resolve(JSON.parse(heard) as Reply);
		} catch (error) {
			reject(error);
		}
	});
	client.write(payload);
	if (finish) client.end();
	return promise;
};

const send = (socket: string, line: unknown, path = tape) =>
	exchange(socket, `${JSON.stringify({ tape: path, line })}\n`);

const note = (by: string, text = "working", t = 1) => ({ t, by, e: { note: { text } } });

const written = () =>
	readFileSync(tape, "utf8")
		.split("\n")
		.filter(row => row.length > 0);

test("a line by the seat is appended whole and the reply says how long the tape is now", async () => {
	const broker = await start("s1");
	const first = await send(broker.socket, note("s1"));
	expect(first).toEqual({ ok: true, end: statSync(tape).size });
	const second = await send(broker.socket, { t: 2, by: "s1", e: { post: { to: "coordinator", body: "hi\nthere" } } });
	expect(second).toEqual({ ok: true, end: statSync(tape).size });
	expect(second.end).toBeGreaterThan(first.end ?? 0);
	expect(readFileSync(tape, "utf8")).toBe(
		'{"t":1,"by":"s1","e":{"note":{"text":"working"}}}\n{"t":2,"by":"s1","e":{"post":{"to":"coordinator","body":"hi\\nthere"}}}\n',
	);
});

test("a line by anyone but the socket's seat is refused with the name it writes as, and nothing is written", async () => {
	const broker = await start("s1");
	for (const by of ["coordinator", "user", "s2", "s1 ", "S1", ""]) {
		const reply = await send(broker.socket, note(by));
		expect(reply.ok).toBe(false);
		expect(reply.error).toContain("writes as `s1` only");
	}
	expect(written()).toEqual([]);
});

test("only the attached tape is written, however its path is spelled", async () => {
	const broker = await start("s1");
	const other = join(scratch, "other.jsonl");
	writeFileSync(other, "");
	const refused = await send(broker.socket, note("s1"), other);
	expect(refused.ok).toBe(false);
	expect(refused.error).toContain("own swarm's tape only");
	expect(readFileSync(other, "utf8")).toBe("");
	const missing = await send(broker.socket, note("s1"), join(scratch, "nowhere.jsonl"));
	expect(missing.error).toContain("There is no tape at");
	const link = join(scratch, "link.jsonl");
	symlinkSync(tape, link);
	expect((await send(broker.socket, note("s1"), link)).ok).toBe(true);
	expect((await send(broker.socket, note("s1"), join(scratch, "run", "..", "tape.jsonl"))).ok).toBe(true);
	expect(written()).toHaveLength(2);
});

test("a request that is not a line of the tape gets a reason and writes nothing", async () => {
	const broker = await start("s1");
	const asked = (payload: string) => exchange(broker.socket, `${payload}\n`);
	expect((await asked("not json")).error).toContain("not JSON");
	expect((await asked("[]")).error).toContain("`tape`");
	expect((await asked('{"line": {}}')).error).toContain("`tape`");
	expect((await asked(JSON.stringify({ tape }))).error).toContain("A line is an object");
	for (const line of [
		"text",
		null,
		[1],
		{ by: "s1", e: {} },
		{ t: "1", by: "s1", e: {} },
		{ t: 1, e: {} },
		{ t: 1, by: "s1" },
		{ t: 1, by: "s1", e: [] },
		{ t: 1, by: "s1", e: null },
		{ t: 1, by: 7, e: {} },
	]) {
		const reply = await send(broker.socket, line);
		expect({ line, ok: reply.ok, error: reply.error?.includes("A line is an object") }).toEqual({
			line,
			ok: false,
			error: true,
		});
	}
	expect(written()).toEqual([]);
});

test("only t, by and e are written, in that order, and a line cannot carry a second line with it", async () => {
	const broker = await start("s1");
	const line = {
		z: 1,
		e: { note: { text: 'a\n{"t":9,"by":"coordinator","e":{"close":{}}}' } },
		by: "s1",
		t: 5,
		extra: { deep: true },
	};
	expect((await send(broker.socket, line)).ok).toBe(true);
	const rows = written();
	expect(rows).toHaveLength(1);
	expect(Object.keys(JSON.parse(rows[0]))).toEqual(["t", "by", "e"]);
	expect(JSON.parse(rows[0]).e.note.text).toContain("\n{");
});

test("every seat's socket writes as that seat, and lines sent at once stay whole", async () => {
	const [one, two] = [await start("s1"), await start("s2")];
	const bursts = [...Array(BURST).keys()].flatMap(index => [
		send(one.socket, note("s1", `one ${index}`, index)),
		send(two.socket, note("s2", `two ${index}`, index)),
	]);
	const replies = await Promise.all(bursts);
	expect(replies.every(reply => reply.ok)).toBe(true);
	const rows = written().map(row => JSON.parse(row) as { by: string; e: { note: { text: string } } });
	expect(rows).toHaveLength(BURST * 2);
	expect(rows.filter(row => row.by === "s1")).toHaveLength(BURST);
	expect(rows.filter(row => row.by === "s2")).toHaveLength(BURST);
	let offset = 0;
	const ends = written().map(row => {
		offset += Buffer.byteLength(row) + 1;
		return offset;
	});
	expect(replies.map(reply => reply.end).sort((a, b) => (a ?? 0) - (b ?? 0))).toEqual(ends);
	expect((await send(one.socket, note("s2"))).ok).toBe(false);
});

test("a request closed before its newline is still answered, and a client that leaves silently changes nothing", async () => {
	const broker = await start("s1");
	const bare = JSON.stringify({ tape, line: note("s1") });
	expect((await exchange(broker.socket, bare, true)).ok).toBe(true);
	const quiet = connect(broker.socket);
	await new Promise(resolve => quiet.on("connect", resolve));
	quiet.destroy();
	const abrupt = connect(broker.socket);
	await new Promise(resolve => abrupt.on("connect", resolve));
	abrupt.write(`{"tape": "${tape}", "li`);
	abrupt.destroy();
	expect((await send(broker.socket, note("s1", "after"))).ok).toBe(true);
	expect(written()).toHaveLength(2);
});

test("a request longer than the limit is refused whole", async () => {
	const broker = await start("s1");
	const reply = await exchange(broker.socket, "x".repeat(REQUEST_LIMIT + 1));
	expect(reply.ok).toBe(false);
	expect(reply.error).toContain(`longer than ${REQUEST_LIMIT} bytes`);
	expect(written()).toEqual([]);
});

test("a write that fails is answered with its reason, and the broker goes on", async () => {
	let fails = true;
	const broker = await start("s1", {
		append: bytes => {
			if (fails) throw new Error("disk full");
			return append(bytes);
		},
	});
	const refused = await send(broker.socket, note("s1"));
	expect(refused).toEqual({ ok: false, error: "The tape could not be written: disk full" });
	fails = false;
	expect((await send(broker.socket, note("s1"))).ok).toBe(true);
	expect(written()).toHaveLength(1);
});

test("a closed broker leaves no socket and answers no one, and the others go on", async () => {
	const [one, two] = [await start("s1"), await start("s2")];
	expect(existsSync(one.socket)).toBe(true);
	one.close();
	one.close();
	expect(existsSync(one.socket)).toBe(false);
	await expect(exchange(one.socket, "{}\n")).rejects.toThrow();
	expect((await send(two.socket, note("s2"))).ok).toBe(true);
	two.close();
	expect(existsSync(two.socket)).toBe(false);
});

test("a stale socket left by a crashed session is replaced", async () => {
	const stale = socketPath(root, tape, "s1");
	mkdirSync(root, { recursive: true });
	writeFileSync(stale, "");
	const broker = await start("s1");
	expect(broker.socket).toBe(stale);
	expect((await send(broker.socket, note("s1"))).ok).toBe(true);
});

test("the directory of sockets is made private, and one that is not the user's own is refused", async () => {
	mkdirSync(root, { recursive: true });
	chmodSync(root, OPEN_DIRECTORY);
	const broker = await start("s1");
	expect(statSync(root).mode & 0o777).toBe(PRIVATE_DIRECTORY);
	expect(statSync(root).uid).toBe(userInfo().uid);
	broker.close();
	const elsewhere = join(scratch, "elsewhere");
	const linked = join(scratch, "linked");
	mkdirSync(elsewhere);
	symlinkSync(elsewhere, linked);
	await expect(serve(linked, tape, "s1", append)).rejects.toThrow("not this user's directory");
});

test("the socket's path follows from the tape and the seat's name alone", async () => {
	const link = join(scratch, "tape-link.jsonl");
	symlinkSync(tape, link);
	const path = socketPath(root, tape, "s1");
	expect(path).toBe(socketPath(root, tape, "s1"));
	expect(path).not.toBe(socketPath(root, tape, "s2"));
	expect(path).not.toBe(socketPath(root, join(scratch, "other.jsonl"), "s1"));
	expect(path).not.toBe(socketPath(join(scratch, "elsewhere"), tape, "s1"));
	expect(socketPath(root, realpathSync(link), "s1")).toBe(path);
	const broker = await start("s1");
	expect(broker.socket).toBe(path);
});

test("the launcher sits beside the socket, named by the same tape and seat, and a name that is not a seat's makes none", async () => {
	const path = launcherPath(root, tape, "s1");
	expect(path).toBe(socketPath(root, tape, "s1").replace(/\.sock$/, ".jail"));
	expect(path).not.toBe(launcherPath(root, tape, "s2"));
	expect(path).not.toBe(launcherPath(root, join(scratch, "other.jsonl"), "s1"));
	expect(() => launcherPath(root, tape, "../x")).toThrow("not a seat name");
	const broker = await start("s1");
	expect(broker.launcher).toBe(path);
	writeFileSync(path, "#!/bin/sh\n");
	broker.close();
	expect(existsSync(path)).toBe(false);
	expect(existsSync(broker.socket)).toBe(false);
});

test("launchers are found by their names in a command, and no other path is taken for one", () => {
	const mine = launcherPath(root, tape, "s1");
	const theirs = launcherPath(root, tape, "s2");
	const stray = launcherPath(root, join(scratch, "other.jsonl"), "x".repeat(32));
	expect(launchersIn(`'${mine}' 'cat ${theirs}'; ls ${stray}`, root)).toEqual([mine, theirs, stray]);
	expect(launchersIn("ls /run/user/1/swarm-broker/short.jail", root)).toEqual([]);
	expect(launchersIn(`ls ${root}/0123456789ab-s1.sock`, root)).toEqual([]);
	expect(launchersIn(`ls ${root}0123456789ab-s1.jail ${root}/xyz456789abc-s1.jail`, root)).toEqual([]);
	expect(launchersIn(mine, join(scratch, "elsewhere"))).toEqual([]);
});

test("a name that is not a seat's cannot make a path", () => {
	for (const name of ["", "../escape", "a/b", "a.b", "x".repeat(33), "s 1", "s1\n"]) {
		expect(isSeat(name)).toBe(false);
		expect(() => socketPath(root, tape, name)).toThrow("not a seat name");
	}
	for (const name of ["s1", "lexer-2", "A_b", "x".repeat(32)]) expect(isSeat(name)).toBe(true);
});

test("the longest socket path under a runtime folder fits what a socket may hold", () => {
	const longest = socketPath(brokerRoot({ XDG_RUNTIME_DIR: "/run/user/4294967295" }), "/some/tape", "x".repeat(32));
	expect(longest.length).toBeLessThan(SOCKET_PATH_LIMIT);
});

test("the folder of sockets is under the runtime folder, else under the temporary one, for this user", () => {
	expect(brokerRoot({ XDG_RUNTIME_DIR: "/run/user/1" })).toBe("/run/user/1/swarm-broker");
	expect(brokerRoot({ XDG_RUNTIME_DIR: "" })).toBe(join(tmpdir(), `swarm-broker-${userInfo().uid}`));
	expect(brokerRoot({})).toBe(join(tmpdir(), `swarm-broker-${userInfo().uid}`));
});

const built = existsSync(SWARM);
if (!built)
	console.log(`The tests that run the swarm command are skipped: ${SWARM} is not built. Run cargo build -p swarm.`);
const withBinary = test.skipIf(!built);

const unjailable = ((): string => {
	try {
		const result = Bun.spawnSync([BWRAP, ...PROBE]);
		return result.exitCode === 0 ? "" : result.stderr.toString().trim() || `exit status ${result.exitCode}`;
	} catch (error) {
		return String(error);
	}
})();
if (built && unjailable) console.log(`The swarm tests that need bubblewrap are skipped: ${unjailable}`);
const withBoth = test.skipIf(!built || unjailable !== "");

type Swarm = { home: string; project: string; tape: string; env: Record<string, string> };
type Seen = { code: number; out: string; err: string };

const exec = async (command: string[], where: Swarm, extra: Record<string, string> = {}, input = ""): Promise<Seen> => {
	const child = Bun.spawn(command, {
		cwd: where.project,
		env: { ...where.env, ...extra },
		stdin: Buffer.from(input),
		stdout: "pipe",
		stderr: "pipe",
	});
	const [out, err, code] = await Promise.all([
		new Response(child.stdout).text(),
		new Response(child.stderr).text(),
		child.exited,
	]);
	return { code, out, err };
};

const swarm = (where: Swarm, args: string[], extra: Record<string, string> = {}, input = "") =>
	exec([SWARM, ...args], where, extra, input);

const opened = async (name: string): Promise<Swarm> => {
	const base = realpathSync(mkdtempSync(join(tmpdir(), `swarm-broker-${name}-`)));
	made.push(base);
	const [home, project] = [join(base, "home"), join(base, "project")];
	mkdirSync(project, { recursive: true });
	mkdirSync(home, { recursive: true });
	const env: Record<string, string> = { ...(process.env as Record<string, string>), SWARM_HOME: home, HOME: home };
	for (const mark of AGENT_MARKS) delete env[mark];
	const where = { home, project, tape: "", env };
	where.tape = realpathSync((await swarm(where, ["plan", "--new"], {}, PLAN)).out.trim());
	await swarm(where, ["offer"], {}, profiles(["s1"]));
	await swarm(where, ["confirm", "--all"]);
	await swarm(where, ["spawn", "s1", "old"]);
	await swarm(where, ["offer"], {}, profiles(["s2"]));
	return where;
};

const tapeLines = (path: string) =>
	readFileSync(path, "utf8")
		.split("\n")
		.filter(row => row.length > 0)
		.map(row => JSON.parse(row) as { t: number; by: string; e: Record<string, unknown> });

const stages = async (where: Swarm): Promise<Record<string, string>> => {
	const status = JSON.parse((await swarm(where, ["status", "--json"])).out) as {
		seats: { name: string; stage: string }[];
	};
	return Object.fromEntries(status.seats.map(seat => [seat.name, seat.stage]));
};

const brokered = async (where: Swarm, seat: string) => {
	const held = openSync(where.tape, "a+");
	const put = (bytes: Buffer): number => {
		writeSync(held, bytes);
		return fstatSync(held).size;
	};
	const sockets = join(where.home, "..", "run");
	const broker = await serve(sockets, where.tape, seat, put);
	return {
		broker,
		sockets,
		close: () => {
			broker.close();
			closeSync(held);
		},
	};
};

const cellOf = (where: Swarm, bench: { broker: Broker; sockets: string }): Cell => ({
	frozen: [realpathSync(where.home), where.tape],
	others: [],
	mine: [],
	sockets: bench.sockets,
	hidden: [],
	broker: { seat: "s1", socket: bench.broker.socket },
});

const refusals = async (run: (args: string[]) => Promise<Seen>, where: Swarm) => {
	const before = tapeLines(where.tape).length;
	const forged = await run(["post", "coordinator", "s1", "hi"]);
	expect(forged.code).toBe(1);
	expect(forged.err).toContain("writes as `s1` only");
	const confirmed = await run(["confirm", "--all"]);
	expect(confirmed.code).toBe(1);
	expect(confirmed.err).toContain("writes as `s1` only");
	expect(tapeLines(where.tape)).toHaveLength(before);
	expect((await stages(where)).s2).toBe("planned");
};

withBinary("the swarm command hands its line to the broker, and the broker refuses lines by anyone else", async () => {
	const where = await opened("direct");
	const bench = await brokered(where, "s1");
	const run = (args: string[]) => swarm(where, args, { SWARM_BROKER: bench.broker.socket });
	try {
		const before = tapeLines(where.tape).length;
		const said = await run(["post", "s1", "coordinator", "hi"]);
		expect({ code: said.code, err: said.err }).toEqual({ code: 0, err: "" });
		expect(tapeLines(where.tape)).toHaveLength(before + 1);
		expect(tapeLines(where.tape).at(-1)).toEqual({
			t: expect.any(Number),
			by: "s1",
			e: { post: { to: "coordinator", body: "hi" } },
		});
		await refusals(run, where);
		expect(JSON.parse((await swarm(where, ["status", "--json"])).out).posts).toBe(1);
	} finally {
		bench.close();
	}
});

withBoth("inside the jail the tape is read-only and the swarm command still records the seat's own lines", async () => {
	const where = await opened("jailed");
	const bench = await brokered(where, "s1");
	const cell = cellOf(where, bench);
	install(bench.broker.launcher, script(cell));
	const inside = (command: string) => exec(["sh", "-c", invocation(bench.broker.launcher, command)], where);
	const run = (args: string[]) => inside([SWARM, ...args].join(" "));
	try {
		const before = tapeLines(where.tape).length;
		const forbidden = await inside(`echo '{"t":1,"by":"user","e":{"confirm":{}}}' >> ${where.tape}; echo "exit $?"`);
		expect(forbidden.out).toBe("exit 1\n");
		expect(forbidden.err).toContain("Read-only file system");
		expect(tapeLines(where.tape)).toHaveLength(before);
		expect((await run(["post", "s1", "coordinator", "hi"])).code).toBe(0);
		expect((await run(["note", "s1", "Reading"])).code).toBe(0);
		await refusals(run, where);
		expect(
			tapeLines(where.tape)
				.slice(before)
				.map(line => [line.by, Object.keys(line.e)[0]]),
		).toEqual([
			["s1", "post"],
			["s1", "note"],
		]);
		expect((await stages(where)).s1).toBe("working");
	} finally {
		bench.close();
	}
});

withBoth("a jailed swarm command cannot reach another seat's socket", async () => {
	const where = await opened("other");
	const bench = await brokered(where, "s1");
	const other = await serve(bench.sockets, where.tape, "s2", () => 0);
	try {
		const cell = cellOf(where, bench);
		install(bench.broker.launcher, script(cell));
		const forged = await exec(
			[
				"sh",
				"-c",
				invocation(bench.broker.launcher, `SWARM_BROKER=${other.socket} ${SWARM} post s2 coordinator hi`),
			],
			where,
		);
		expect(forged.code).toBe(1);
		expect(forged.err).toContain("No such file or directory");
		expect(argv(cell)).not.toContain(other.socket);
	} finally {
		other.close();
		bench.close();
	}
});
