import { afterAll, expect, test } from "bun:test";
import {
	chmodSync,
	mkdirSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	realpathSync,
	rmSync,
	statSync,
	writeFileSync,
} from "node:fs";
import { createServer, type Server } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { install } from "./disk";
import type { Holding } from "./guard";
import {
	argv,
	BWRAP,
	type Cell,
	type Entry,
	fits,
	invocation,
	PROBE,
	type Real,
	script,
	shares,
	swarmHome,
	ternSockets,
	unwrap,
} from "./jail";

const EXECUTABLE = 0o755;
const PRIVATE = 0o700;
const WAIT_MS = 3000;
const POLL_MS = 20;
const LONG_COMMAND_BYTES = 100_000;
const SLEEP_SECONDS = 600;
const ARGUMENT_LIMIT = 131_071;

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "swarm-jail-")));
const home = join(scratch, "home");
const project = join(scratch, "project");
const run = join(scratch, "run");
const tern = join(scratch, "tern");
const shim = join(scratch, "shim");
const tape = join(home, "tapes", "t.jsonl");
const mine = join(run, "aaaa-s1.sock");
const launcher = join(run, "aaaa-s1.jail");
const theirs = join(run, "bbbb-s2.sock");
const daemon = join(tern, "daemon.sock");
const connector = join(scratch, "connect.ts");

for (const dir of [join(home, "tapes"), join(project, "src", "parser"), run, tern, shim])
	mkdirSync(dir, { recursive: true });
writeFileSync(tape, "first\n");
writeFileSync(join(project, "src", "lexer.rs"), "lexer\n");
writeFileSync(join(project, "src", "parser", "mod.rs"), "parser\n");
writeFileSync(join(project, "notes.md"), "notes\n");
writeFileSync(join(shim, "bwrap"), '#!/bin/sh\nwhile [ "$1" != -- ]; do shift; done\nshift\nexec "$@"\n');
chmodSync(join(shim, "bwrap"), EXECUTABLE);
writeFileSync(
	connector,
	`import { connect } from "node:net";
const socket = connect(process.argv[2]);
socket.on("connect", () => {
	console.log("connected");
	socket.destroy();
});
socket.on("error", (error: NodeJS.ErrnoException) => console.log(error.code));
`,
);

const servers: Server[] = [];
const listen = (path: string) => {
	const server = createServer(client => client.destroy());
	servers.push(server);
	server.listen(path);
};
for (const path of [mine, theirs, daemon]) listen(path);
afterAll(() => {
	for (const server of servers) server.close();
	rmSync(scratch, { recursive: true, force: true });
});

const cell = (over: Partial<Cell> = {}): Cell => ({
	frozen: [home],
	others: [],
	mine: [],
	sockets: run,
	hidden: [],
	broker: { seat: "s1", socket: mine },
	...over,
});

const owned = (name: string, stage: string, owns: string[]): Holding => ({ name, stage, owns });

const probed = ((): string => {
	try {
		const result = Bun.spawnSync([BWRAP, ...PROBE]);
		return result.exitCode === 0 ? "" : result.stderr.toString().trim() || `exit status ${result.exitCode}`;
	} catch (error) {
		return String(error);
	}
})();
if (probed) console.log(`The tests that need bubblewrap are skipped: ${probed}`);
const withBwrap = test.skipIf(probed !== "");

const execute = (outer: string, command: string, input = "", path = process.env.PATH ?? "", where = project) =>
	Bun.spawnSync([outer, "-c", command], {
		stdin: Buffer.from(input),
		cwd: where,
		env: { ...process.env, PATH: path },
	});

const direct = (command: string, input = "") => execute("bash", command, input);
const launched = (command: string, over: Partial<Cell> = {}) => {
	install(launcher, script(cell(over)));
	return invocation(launcher, command);
};
const shimmed = (outer: string, command: string, input = "") =>
	execute(outer, launched(command), input, `${shim}:${process.env.PATH}`);
const caged = (command: string, over: Partial<Cell> = {}, where = project) =>
	execute("sh", launched(command, over), "", process.env.PATH ?? "", where);

const NASTY = [
	String.raw`printf '%s\n' "it's" 'say "hi"' '$HOME' "\$HOME" 'back\slash' "tab	tab"`,
	"cat <<'EOF'\nit's \"quoted\" $HOME `date` \\n \\\\ $(echo no)\nEOF",
	"X=5\ncat <<EOF\n$((X+1)) \\$X \\\\ `echo tick` \"dq\" 'sq'\nEOF",
	String.raw`printf '%s' 'a'"'"'b'; echo`,
	"echo one\n\n   echo two   \n\n",
	"echo a \\\n b",
	"echo hi # a trailing 'comment",
	'echo "[$#] [$0]"',
	"echo 'unbalanced",
	"echo héllo ✓ 日本",
	"exit 7",
	"false || echo recovered; (exit 3)",
	"echo -n; printf 'no newline'",
	"-n",
];

for (const outer of ["sh", "bash"]) {
	test(`a command survives the jail's quoting under ${outer}, whatever it contains`, () => {
		for (const command of NASTY) {
			const expected = direct(command);
			const got = shimmed(outer, command);
			expect({ command, out: got.stdout.toString(), code: got.exitCode }).toEqual({
				command,
				out: expected.stdout.toString(),
				code: expected.exitCode,
			});
		}
	});
}

const LAUNCHER = "/run/user/1000/swarm-broker/0123456789ab-lexer.jail";
const WRAPPER_BYTES = 200;

test("the wrapper is the launcher and the command as one quoted word, nothing more", () => {
	for (const command of NASTY) {
		const wrapped = invocation(LAUNCHER, command);
		expect(wrapped.startsWith(`'${LAUNCHER}' '`)).toBe(true);
		expect(wrapped.endsWith("'")).toBe(true);
		expect(wrapped).not.toContain("bwrap");
		expect(Buffer.byteLength(wrapped) - Buffer.byteLength(command)).toBeLessThan(WRAPPER_BYTES);
	}
	expect(invocation(LAUNCHER, "echo hi")).toBe(`'${LAUNCHER}' 'echo hi'`);
});

test("the launcher holds every bubblewrap argument, quoted, and takes the command as its first argument", () => {
	const text = script(cell({ others: ["/p/it's here"], hidden: ["/run/x.sock"] }));
	const lines = text.split("\n");
	expect(lines[0]).toBe("#!/bin/sh");
	expect(lines).toHaveLength(3);
	expect(lines[1].startsWith("exec 'bwrap' '--die-with-parent'")).toBe(true);
	expect(lines[1].endsWith(` '--' 'bash' '-c' "$1"`)).toBe(true);
	expect(lines[1]).toContain(`'--ro-bind-try' '/p/it'\\''s here' '/p/it'\\''s here'`);
	expect(text).toBe(script(cell({ others: ["/p/it's here"], hidden: ["/run/x.sock"] })));
	expect(text).not.toBe(script(cell({ others: ["/p/it's here"] })));
});

test("a wrapper is taken off once, twice or more, whatever the command holds", () => {
	for (const command of NASTY) {
		const once = invocation(LAUNCHER, command);
		const twice = invocation(LAUNCHER, once);
		const thrice = invocation(LAUNCHER, twice);
		expect(unwrap(command, LAUNCHER)).toBe(command);
		for (const wrapped of [once, twice, thrice]) expect(unwrap(wrapped, LAUNCHER)).toBe(command);
	}
});

test("a command that is only like a wrapper is left as it is", () => {
	const other = "/run/user/1000/swarm-broker/ffffffffffff-parser.jail";
	const refused = [
		"echo hi",
		"",
		`'${LAUNCHER}'`,
		`'${LAUNCHER}' 'a' 'b'`,
		`'${LAUNCHER}' 'a' && echo more`,
		`'${LAUNCHER}' 'a'; echo more`,
		`'${LAUNCHER}' 'a' | cat`,
		`cd /x && '${LAUNCHER}' 'a'`,
		`'${LAUNCHER}' "$(echo a)"`,
		`'${LAUNCHER}' "$HOME"`,
		`'${LAUNCHER}' 'unterminated`,
		`'${LAUNCHER}' $HOME`,
		`'${LAUNCHER}' *`,
		`'${other}' 'a'`,
		`${LAUNCHER}x 'a'`,
		`'${LAUNCHER}' a \\`,
	];
	for (const command of refused) expect(unwrap(command, LAUNCHER)).toBe(command);
});

test("a copy of the wrapper that a model quotes by hand in another way is still read", () => {
	const copies: [string, string][] = [
		[`${LAUNCHER} 'echo hi'`, "echo hi"],
		[`  '${LAUNCHER}'   'echo hi'  \n`, "echo hi"],
		[`'${LAUNCHER}' "echo hi"`, "echo hi"],
		[`'${LAUNCHER}' "say \\"hi\\" \\$HOME \\\\ \\\`x\\\`"`, 'say "hi" $HOME \\ `x`'],
		[`"${LAUNCHER}" echo\\ hi`, "echo hi"],
		[`'${LAUNCHER}' 'it'"'"'s'`, "it's"],
		[`'${LAUNCHER}' 'it'\\''s'`, "it's"],
		[`'${LAUNCHER}' 'a''b'`, "ab"],
		[`'${LAUNCHER}' ''`, ""],
		[`'${LAUNCHER}' 'one\ntwo'`, "one\ntwo"],
		[`'${LAUNCHER}' "back\\slash"`, "back\\slash"],
	];
	for (const [copy, inner] of copies) expect({ copy, inner: unwrap(copy, LAUNCHER) }).toEqual({ copy, inner });
});

test("install writes a launcher only its owner can use, and leaves an unchanged one alone", () => {
	const path = join(scratch, "installed.jail");
	install(path, "#!/bin/sh\ntrue\n");
	expect(statSync(path).mode & 0o777).toBe(PRIVATE);
	expect(readFileSync(path, "utf8")).toBe("#!/bin/sh\ntrue\n");
	const first = statSync(path).ino;
	install(path, "#!/bin/sh\ntrue\n");
	expect(statSync(path).ino).toBe(first);
	install(path, "#!/bin/sh\nfalse\n");
	expect(readFileSync(path, "utf8")).toBe("#!/bin/sh\nfalse\n");
	expect(statSync(path).mode & 0o777).toBe(PRIVATE);
	expect(readdirSync(scratch).filter(name => name.startsWith("installed.jail"))).toEqual(["installed.jail"]);
});

test("a launcher that is replaced while a command runs does not disturb the running one", async () => {
	const path = join(scratch, "swap.jail");
	install(path, "#!/bin/sh\necho first\nsleep 0.3\necho again\n");
	const child = Bun.spawn([path], { stdout: "pipe" });
	await Bun.sleep(100);
	install(path, "#!/bin/sh\necho second\n");
	expect(await new Response(child.stdout).text()).toBe("first\nagain\n");
	expect(Bun.spawnSync([path]).stdout.toString()).toBe("second\n");
});

test("the command's own standard input reaches it", () => {
	expect(shimmed("sh", "cat", "piped 'text'\n").stdout.toString()).toBe("piped 'text'\n");
});

test("a command of a hundred kilobytes goes through, and one past the limit is said not to fit", () => {
	const long = `printf '%s' '${"x".repeat(LONG_COMMAND_BYTES)}' | wc -c`;
	expect(fits(long)).toBe(true);
	expect(shimmed("sh", long).stdout.toString().trim()).toBe(String(LONG_COMMAND_BYTES));
	expect(fits("x".repeat(ARGUMENT_LIMIT))).toBe(true);
	expect(fits("x".repeat(ARGUMENT_LIMIT + 1))).toBe(false);
	expect(fits("é".repeat(ARGUMENT_LIMIT))).toBe(false);
});

test("the command line holds every protection, in an order where later mounts win", () => {
	const words = argv(
		cell({
			frozen: ["/h", "/h/tapes/t.jsonl"],
			others: ["/p/src/parser"],
			mine: ["/p/src/parser/mine.rs"],
			hidden: ["/run/user/1/tern/daemon.sock"],
		}),
	);
	const at = (...group: string[]) =>
		words.findIndex((_, index) => group.every((word, step) => words[index + step] === word));
	expect(words[0]).toBe(BWRAP);
	for (const flag of ["--die-with-parent", "--new-session", "--unshare-pid"]) expect(words).toContain(flag);
	expect(at("--dev-bind", "/", "/")).toBeGreaterThan(-1);
	expect(at("--proc", "/proc")).toBeGreaterThan(at("--unshare-pid"));
	expect(at("--ro-bind", "/h", "/h")).toBeGreaterThan(at("--dev-bind", "/", "/"));
	expect(at("--ro-bind", "/h/tapes/t.jsonl", "/h/tapes/t.jsonl")).toBeGreaterThan(-1);
	expect(at("--ro-bind-try", "/p/src/parser", "/p/src/parser")).toBeGreaterThan(-1);
	expect(at("--bind-try", "/p/src/parser/mine.rs", "/p/src/parser/mine.rs")).toBeGreaterThan(
		at("--ro-bind-try", "/p/src/parser", "/p/src/parser"),
	);
	expect(at("--tmpfs", run)).toBeGreaterThan(-1);
	expect(at("--bind", mine, mine)).toBeGreaterThan(at("--tmpfs", run));
	expect(at("--ro-bind", "/dev/null", "/run/user/1/tern/daemon.sock")).toBeGreaterThan(-1);
	expect(at("--setenv", "SWARM_BROKER", mine)).toBeGreaterThan(-1);
	expect(at("--setenv", "SWARM_SEAT", "s1")).toBeGreaterThan(-1);
	expect(words).not.toContain("--chdir");
	expect(words.slice(-3)).toEqual(["--", "bash", "-c"]);
});

test("nothing is bound for paths the swarm does not hand out", () => {
	const words = argv(cell());
	expect(words).not.toContain("--ro-bind-try");
	expect(words).not.toContain("--bind-try");
	expect(words.filter(word => word === "/dev/null")).toEqual([]);
});

test("the probe asks bubblewrap for the same isolation the jail uses, and no more", () => {
	const words = argv(cell());
	expect(words.slice(1, 1 + PROBE.length - 1)).toEqual(PROBE.slice(0, -1));
	expect(PROBE.at(-1)).toBe("true");
});

test("the swarm home follows the swarm command's own rule", () => {
	expect(swarmHome({ SWARM_HOME: "/s", XDG_STATE_HOME: "/x", HOME: "/h" })).toBe("/s");
	expect(swarmHome({ SWARM_HOME: "", XDG_STATE_HOME: "/x", HOME: "/h" })).toBe("/x/swarm");
	expect(swarmHome({ XDG_STATE_HOME: "", HOME: "/h" })).toBe("/h/.local/state/swarm");
});

const existing =
	(...paths: string[]): Real =>
	path =>
		paths.includes(path) ? path : undefined;

test("paths other seats still hold are read-only, and ended seats, missing paths and this seat's own are not", () => {
	const seats = [
		owned("lexer", "working", ["src/lexer.rs"]),
		owned("parser", "working", ["src/parser", "docs/parser.md"]),
		owned("docs", "done", ["docs"]),
		owned("old", "failed", ["old"]),
		owned("gone", "cancelled", ["gone"]),
		owned("emitter", "planned", ["src/emit"]),
		owned("ghost", "cast", ["src/ghost"]),
	];
	const real = existing("/p/src/lexer.rs", "/p/src/parser", "/p/docs/parser.md", "/p/docs", "/p/old", "/p/src/emit");
	expect(shares("lexer", "/p", seats, real)).toEqual({
		others: ["/p/src/parser", "/p/docs/parser.md", "/p/src/emit"],
		mine: [],
	});
});

test("a path another seat holds is not read-only for the seat that owns a place inside or around it", () => {
	const real = existing("/p/src", "/p/src/b.rs", "/p/docs", "/p/src/a.rs");
	const inner = [owned("a", "working", ["src"]), owned("b", "planned", ["src/b.rs"]), owned("c", "planned", ["docs"])];
	expect(shares("a", "/p", inner, real)).toEqual({ others: ["/p/docs"], mine: [] });
	const outer = [owned("a", "working", ["src/a.rs"]), owned("b", "planned", ["src"])];
	expect(shares("a", "/p", outer, real)).toEqual({ others: ["/p/src"], mine: ["/p/src/a.rs"] });
	expect(shares("b", "/p", outer, real)).toEqual({ others: [], mine: [] });
});

test("a seat that is not in the plan gets every unended seat's paths read-only", () => {
	const seats = [owned("lexer", "working", ["src/lexer.rs"]), owned("docs", "done", ["docs"])];
	expect(shares("stranger", "/p", seats, existing("/p/src/lexer.rs", "/p/docs"))).toEqual({
		others: ["/p/src/lexer.rs"],
		mine: [],
	});
});

test("a path that resolves through a link is bound where it really is", () => {
	const seats = [owned("parser", "working", ["link/parser"])];
	const real: Real = path => (path === "/p/link/parser" ? "/data/parser" : undefined);
	expect(shares("lexer", "/p", seats, real).others).toEqual(["/data/parser"]);
});

const tree = (spec: Record<string, Entry[]>) => (dir: string) => spec[dir] ?? [];
const socketNamed = (name: string): Entry => ({ name, socket: true, directory: false });
const folderNamed = (name: string): Entry => ({ name, socket: false, directory: true });
const fileNamed = (name: string): Entry => ({ name, socket: false, directory: false });

test("Tern's sockets are found by the environment, the runtime folder and the temporary folder", () => {
	const list = tree({
		"/run/user/1": [
			folderNamed("tern"),
			socketNamed("so.stencil.tern-3063d230207c31f7.instance.v2.sock"),
			socketNamed("bus"),
			socketNamed("pipewire-0"),
			fileNamed("so.stencil.tern-3063d230207c31f7.instance.v2.lock"),
			folderNamed("dconf"),
		],
		"/run/user/1/tern": [socketNamed("daemon.sock"), fileNamed("daemon.sock.lock"), folderNamed("daemon.prompt")],
		"/tmp": [
			socketNamed("tern-ui.sock"),
			folderNamed("tern-3428955-0f509945"),
			folderNamed("pattern-sockets"),
			socketNamed("external.sock"),
			fileNamed("tern-notes.txt"),
		],
		"/tmp/tern-3428955-0f509945": [socketNamed("open.sock"), fileNamed("open.log")],
		"/tmp/pattern-sockets": [socketNamed("a.sock")],
		"/elsewhere": [socketNamed("custom.sock"), fileNamed("plain")],
	});
	const found = ternSockets(
		{
			XDG_RUNTIME_DIR: "/run/user/1",
			TERN_PANE_SOCKET: "/run/user/1/tern/daemon.sock",
			TERN_DAEMON_SOCKET: "/elsewhere/custom.sock",
			TERN_WINDOW_SOCKET: "",
		},
		"/tmp",
		list,
	);
	expect(found.sort()).toEqual(
		[
			"/elsewhere/custom.sock",
			"/run/user/1/so.stencil.tern-3063d230207c31f7.instance.v2.sock",
			"/run/user/1/tern/daemon.sock",
			"/tmp/tern-3428955-0f509945/open.sock",
			"/tmp/tern-ui.sock",
		].sort(),
	);
});

test("an environment entry that is not a socket that exists, or not a path, hides nothing", () => {
	const list = tree({ "/elsewhere": [fileNamed("plain")] });
	const env = {
		TERN_PANE_SOCKET: "/elsewhere/plain",
		TERN_DAEMON_SOCKET: "/elsewhere/missing.sock",
		TERN_WINDOW_SOCKET: "3000",
	};
	expect(ternSockets(env, "/tmp", list)).toEqual([]);
});

withBwrap("inside the jail the swarm home cannot be written and the working directory can", () => {
	const said = caged(
		`echo more >> ${tape}; echo "exit $?"; echo new > ${home}/new; echo "exit $?"; echo ok > written.txt`,
	);
	expect(said.stdout.toString()).toBe("exit 1\nexit 1\n");
	expect(said.stderr.toString()).toContain("Read-only file system");
	expect(readFileSync(tape, "utf8")).toBe("first\n");
	expect(readdirSync(home).sort()).toEqual(["tapes"]);
	expect(readFileSync(join(project, "written.txt"), "utf8")).toBe("ok\n");
	expect(readFileSync(tape, "utf8")).toBe("first\n");
});

withBwrap("the tape stays read-only when it lies outside the swarm home", () => {
	const loose = join(scratch, "loose.jsonl");
	writeFileSync(loose, "loose\n");
	const said = caged(`echo more >> ${loose}; echo "exit $?"; cat ${loose}`, { frozen: [home, loose] });
	expect(said.stdout.toString()).toBe("exit 1\nloose\n");
	expect(readFileSync(loose, "utf8")).toBe("loose\n");
	expect(caged(`echo more >> ${loose}`, { frozen: [home] }).exitCode).toBe(0);
});

withBwrap("a path another seat owns is read-only, and a place of this seat's inside it is not", () => {
	const seats = [owned("s1", "working", ["src/parser/own.rs"]), owned("s2", "working", ["src/parser", "src/lexer.rs"])];
	const found = shares("s1", project, seats, existing(join(project, "src/parser"), join(project, "src/lexer.rs")));
	expect(found).toEqual({
		others: [join(project, "src/parser"), join(project, "src/lexer.rs")],
		mine: [],
	});
	const own = join(project, "src", "parser", "own.rs");
	writeFileSync(own, "own\n");
	const open = shares("s1", project, seats, existing(join(project, "src/parser"), join(project, "src/lexer.rs"), own));
	expect(open.mine).toEqual([own]);
	const said = caged(
		[
			"echo x >> src/lexer.rs; echo lexer $?",
			"echo x >> src/parser/mod.rs; echo mod $?",
			"echo x > src/parser/new.rs; echo new $?",
			"echo x >> src/parser/own.rs; echo own $?",
			"echo x >> notes.md; echo notes $?",
		].join("\n"),
		open,
	);
	expect(said.stdout.toString()).toBe("lexer 1\nmod 1\nnew 1\nown 0\nnotes 0\n");
	expect(readFileSync(join(project, "src", "lexer.rs"), "utf8")).toBe("lexer\n");
	expect(readFileSync(join(project, "src", "parser", "mod.rs"), "utf8")).toBe("parser\n");
	expect(readFileSync(own, "utf8")).toBe("own\nx\n");
});

withBwrap("the directory of broker sockets holds this seat's socket and no other", () => {
	const said = caged(`ls ${run}; ${process.execPath} ${connector} ${mine}; ${process.execPath} ${connector} ${theirs}`);
	expect(said.stdout.toString()).toBe("aaaa-s1.sock\nconnected\nENOENT\n");
	expect(readdirSync(run).sort()).toEqual(["aaaa-s1.jail", "aaaa-s1.sock", "bbbb-s2.sock"]);
});

withBwrap("Tern's sockets can be connected to outside the jail and not inside it", () => {
	const outside = Bun.spawnSync([process.execPath, connector, daemon]).stdout.toString().trim();
	expect(outside).toBe("connected");
	const said = caged(`${process.execPath} ${connector} ${daemon}; test -S ${daemon} && echo socket || echo gone`, {
		hidden: [daemon],
	});
	expect(said.stdout.toString()).toBe("ECONNREFUSED\ngone\n");
	expect(Bun.spawnSync([process.execPath, connector, daemon]).stdout.toString().trim()).toBe("connected");
});

test("a cell with no broker binds no socket and names no broker or seat", () => {
	const words = argv(cell({ broker: undefined }));
	expect(words).toContain("--tmpfs");
	expect(words).not.toContain(mine);
	expect(words).not.toContain("SWARM_BROKER");
	expect(words).not.toContain("SWARM_SEAT");
	expect(words).not.toContain("--bind");
});

withBwrap("a jail with no broker leaves the shell no socket to write the tape through, and still seals the rest", () => {
	const said = caged(
		`ls -A ${run}; echo "[$SWARM_BROKER][$SWARM_SEAT]"; echo x >> ${tape}; echo "exit $?"; echo ok > loose.txt`,
		{ broker: undefined },
	);
	expect(said.stdout.toString()).toBe("[][]\nexit 1\n");
	expect(readFileSync(tape, "utf8")).toBe("first\n");
	expect(readFileSync(join(project, "loose.txt"), "utf8")).toBe("ok\n");
});

withBwrap("the jail sets the broker and the seat, and keeps the working directory", () => {
	const said = caged("echo $SWARM_BROKER $SWARM_SEAT; pwd -P", {}, join(project, "src"));
	expect(said.stdout.toString()).toBe(`${mine} s1\n${join(project, "src")}\n`);
});

withBwrap("every awkward command gives the same output and status inside the jail as outside it", () => {
	for (const command of NASTY) {
		const expected = direct(command);
		const got = caged(command);
		expect({ command, out: got.stdout.toString(), code: got.exitCode }).toEqual({
			command,
			out: expected.stdout.toString(),
			code: expected.exitCode,
		});
	}
});

const alive = (marker: string): boolean =>
	readdirSync("/proc")
		.filter(name => /^\d+$/.test(name))
		.some(name => {
			try {
				return readFileSync(join("/proc", name, "cmdline"), "utf8").includes(marker);
			} catch {
				return false;
			}
		});

const until = async (check: () => boolean) => {
	const start = Date.now();
	while (!check()) {
		if (Date.now() - start > WAIT_MS) throw new Error("timed out");
		await Bun.sleep(POLL_MS);
	}
};

withBwrap("everything in the jail ends when bubblewrap's parent does", async () => {
	const marker = `sleep\u0000${SLEEP_SECONDS}.${process.pid}${Date.now() % 1000}`;
	const child = Bun.spawn([...argv(cell()), `sleep ${marker.slice("sleep\u0000".length)} & echo started; wait`], {
		stdout: "pipe",
		stderr: "ignore",
	});
	await child.stdout.getReader().read();
	expect(alive(marker)).toBe(true);
	child.kill("SIGKILL");
	await until(() => !alive(marker));
});
