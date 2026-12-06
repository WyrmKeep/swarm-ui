import type { ExtensionAPI } from "@oh-my-pi/pi-coding-agent";
import {
	appendFileSync,
	closeSync,
	existsSync,
	fstatSync,
	openSync,
	readSync,
	realpathSync,
	statSync,
	watch,
	writeFileSync,
	writeSync,
	type FSWatcher,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { briefed, type Item, itemsOf } from "./brief";
import {
	type Broker,
	brokerRoot,
	isSeat,
	launcherPath,
	launchersIn,
	prepare,
	recordPath,
	serve,
	socketPath,
	strangerPath,
} from "./broker";
import { canonical, contents, install, list, real, remove } from "./disk";
import { confirms, flat, type Holding, reaches, targets, trespass, typesFromCode, typesFromShell } from "./guard";
import { BWRAP, type Channel, fits, invocation, PROBE, script, shares, swarmHome, ternSockets, unwrap } from "./jail";
import {
	cancel,
	clip,
	COORDINATOR,
	done,
	encode,
	fail,
	fromOmp,
	fromTape,
	gist,
	headline,
	type Line,
	note,
	NO_USAGE,
	plus,
	post,
	type Spent,
	type Usage,
	USER,
} from "./lines";

const ROOT = dirname(import.meta.dir);
const BUILT = join(ROOT, "target", "release", "swarm");
const BIN = process.env.SWARM_BIN ?? (existsSync(BUILT) ? BUILT : "swarm");
const MAIN = "main";
const DEFAULT_PROFILE = "task";
const TASK_TOOL = "task";
const BASH_TOOL = "bash";
const SHELL_TOOLS: Record<string, true> = { bash: true, eval: true };
const FILE_TOOLS: Record<string, true> = { write: true, edit: true, ast_edit: true };
const LEADERS: Record<string, true> = { [USER]: true, [COORDINATOR]: true };
const ENDINGS: Record<string, true> = { completed: true, failed: true, aborted: true };
const LIVE: Record<string, true> = { spawning: true, working: true };
const STATE_LINES = ["plan", "done", "fail", "cancel", "close"];
const TELLING = ["path", "command", "pattern", "query", "url", "code"];
const NOTE_LIMIT = 80;
const BRIEFS_KEPT = 32;
const CHECK_FAILED = 4;
const SETTLE_MS = 10_000;
const SPAWN_BUDGET_MS = 20_000;
const RECORD_MODE = 0o600;
const SEEK_MS = 30_000;
const SCAN_MS = 5_000;
const PREFLIGHT = "pre-flight";
const RESUME_TYPE = "swarm-resume";
const PLAN = /\bswarm\b[^\n;&|]*\bplan\b/;
const PEER = /^agent:\/\/([^/\s]+)/;
const PANEL = /(?:^|\/)swarm ui(?: --still)?$/;
const LIFECYCLE = "task:subagent:lifecycle";
const CHILD_EVENT = "task:subagent:event";
const ONLY_THE_USER =
	"Only the user confirms the cast. They do it in the Swarm panel, or by running `swarm confirm` themselves. Run `swarm wait --for cast` and wait.";
const NOT_THE_TAPE = "Read the swarm with `swarm status`. Its tape is written through the `swarm` command only.";
const PANEL_KEYS =
	"Only the user presses the panel's keys, and a decision is waiting for them in the Swarm panel. Do not type into another Tern block.";
const WAIT_FOR_CAST = "Run `swarm wait --for cast` and wait.";
const WAIT_FOR_BUDGET = "The budget is spent. Run `swarm wait --for budget` and wait.";
const STILL_WORKING =
	"Seats are still working on the swarm in this folder. Wait for them or close it from the panel (Shift+C), then ask again.";
const SUPERSEDED = "A new swarm was asked for.";
const RUNS_ONCE =
	"has ended, and a seat runs once. For more work, send the plan again with a new seat, offer a profile for it and wait for the cast.";
const ALREADY_OPEN = "The Swarm panel is already open in this tab.";
const NOTHING_OPEN = "No swarm is open in this folder.";
const ORPHANED = "Its worker ended with the previous coordinator.";
const NOT_RECORDED = "The result could not be recorded.";
const FINISHED = "Finished.";
const CARRY_ON =
	"A swarm is open in this folder and you are its coordinator now. Read skill://swarm and carry on from where it stands.";
const JAIL = "SWARM_JAIL";
const JAIL_ON = "1";
const NO_JAIL = "SWARM_JAIL=1 is set, but bubblewrap does not run here, so seats run without the jail.";
const NOT_JAILED = "The jail could not start for this seat.";
const TOO_LONG =
	"The jail passes a shell command as one argument, and Linux caps one argument at 128 KiB. Write the long text to a file with the `write` tool and run the file.";
const NO_RECORD = "The swarm could not record this worker.";
const TOO_SLOW =
	"The swarm was too slow to answer, so this spawn was not claimed and nothing started. Run the task again.";
const NOT_YOURS =
	"That names the launcher of another seat. Write the command itself: the jail is put around every shell command of yours for you.";

type Running = { seat: string; said: string; doing: string; spent: Usage; checked: boolean };
type Sealed = { seat?: string; root: string; broker?: Channel; launcher: string; tape: string };
type Bus = { on(name: string, handler: (event: unknown) => void): unknown };
type Host = {
	agent?: { kind?: string; id?: string };
	cwd?: string;
	ui: { notify(text: string, level: string): void };
	cancelAsyncJob?(job: string): boolean;
};
type ToolEvent = { toolName?: string; toolCallId?: string; input?: Record<string, unknown> };
type SpawnEvent = {
	agent?: string | { name?: string };
	patterns?: string[];
	modelRole?: string;
	spawnKey?: string;
	parentToolCallId?: string;
	itemIndex?: number;
};
type Spoken = { role?: string; content?: unknown; usage?: Spent };
type ChildCall = { type?: string; toolName?: string; intent?: unknown; args?: Record<string, unknown> };
type ChildEvent = { id?: string; event?: ChildCall & { message?: Spoken } };
type Lifecycle = { id?: string; status?: string };
type Held = Holding & { check?: string };
type Standing = {
	open?: boolean;
	phase?: string;
	broke?: boolean;
	lead?: Partial<Usage>;
	tally?: { seats?: number; spawning?: number; active?: number };
	seats?: Held[];
};
type Listed = { sessions?: { tabs?: { blocks?: { id?: number; command?: string; live?: boolean }[] }[] }[] };

const tape = { path: "", fd: -1, read: 0, rest: "", watcher: undefined as FSWatcher | undefined };
const briefs = new Map<string, Item[]>();
const jobs = new Map<string, Running>();
const seated = new Map<string, string>();
const closing = new Map<string, Promise<void>>();
const brokers = new Map<string, Broker>();
const written = new Map<string, string>();
const recorded = new Map<string, string>();
const jail = { probed: undefined as Promise<boolean> | undefined };
const scanned = { at: 0, found: [] as string[] };
const lead = { spent: NO_USAGE, doing: "", sought: 0, runs: false };
const snapshot = {
	now: undefined as Standing | undefined,
	reading: Promise.resolve(undefined) as Promise<Standing | undefined>,
};
let host: Host | undefined;
let wired: Bus | undefined;

const describe = (call: ChildCall): string => {
	if (typeof call.intent === "string" && call.intent.trim()) return call.intent.trim();
	const told = TELLING.map(key => call.args?.[key]).find(value => typeof value === "string" && value.length > 0);
	return [call.toolName ?? "", typeof told === "string" ? headline(told).slice(0, NOTE_LIMIT) : ""].join(" ").trim();
};

const text = (content: unknown): string =>
	typeof content === "string"
		? content
		: Array.isArray(content)
			? content
					.map(part => (part && typeof part === "object" && part.type === "text" ? String(part.text ?? "") : ""))
					.join("")
			: "";

const realTape = (): string => real(tape.path) ?? tape.path;

const touchesTape = (target: string, cwd: string): boolean =>
	tape.path.length > 0 && canonical(target, cwd) === realTape();

const reachesTape = (command: string): boolean =>
	reaches(command, tape.path) || (tape.path.length > 0 && reaches(command, realTape()));

const sees = (now: Standing | undefined): boolean => now?.open === true && (now.tally?.seats ?? 0) > 0;

const log = (entry: Record<string, unknown>) => {
	const file = process.env.SWARM_OPS;
	if (!file) return;
	try {
		appendFileSync(file, `${JSON.stringify({ t: Date.now(), pos: statSync(tape.path).size, ...entry })}\n`);
	} catch {
		return;
	}
};

const forget = () => {
	const where = real(tape.path);
	const root = brokerRoot(process.env);
	for (const [path, seat] of written) {
		remove(path);
		if (where !== undefined) remove(launcherPath(root, where, seat));
	}
	if (where !== undefined) remove(strangerPath(root, where));
	written.clear();
	recorded.clear();
};

const detach = () => {
	forget();
	try {
		tape.watcher?.close();
		if (tape.fd >= 0) closeSync(tape.fd);
	} catch {
		tape.fd = -1;
	}
	Object.assign(tape, { path: "", fd: -1, read: 0, rest: "", watcher: undefined });
	Object.assign(lead, { spent: NO_USAGE, doing: "", runs: false });
	snapshot.now = undefined;
	jobs.clear();
	for (const broker of brokers.values()) broker.close();
	brokers.clear();
};

const append = (entry: Line) => {
	if (tape.fd < 0) return;
	try {
		writeSync(tape.fd, encode(entry));
	} catch {
		detach();
	}
};

const put = (bytes: Buffer): number => {
	if (tape.fd < 0) throw new Error("The swarm is not open here.");
	if (writeSync(tape.fd, bytes) !== bytes.length) throw new Error("The tape took only part of the line.");
	return fstatSync(tape.fd).size;
};

const unshelter = (seat: string) => {
	brokers.get(seat)?.close();
	brokers.delete(seat);
};

const rootOf = (id: string): string => id.split(".")[0];

const seatOf = (id: string): string | undefined => {
	const running = jobs.get(id) ?? jobs.get(rootOf(id));
	if (running) return running.seat;
	const where = real(tape.path);
	if (where === undefined) return undefined;
	const root = brokerRoot(process.env);
	for (const worker of [id, rootOf(id)]) {
		const path = recordPath(root, where, worker);
		const known = recorded.get(path);
		if (known !== undefined) return known;
		const seat = contents(path)?.trim();
		if (seat !== undefined && isSeat(seat)) {
			recorded.set(path, seat);
			return seat;
		}
	}
	return undefined;
};

const hiddenSockets = (): string[] => {
	if (Date.now() - scanned.at > SCAN_MS) {
		Object.assign(scanned, { at: Date.now(), found: ternSockets(process.env, tmpdir(), list) });
	}
	return scanned.found.filter(path => existsSync(path));
};

const stop = (seat: string) => {
	unshelter(seat);
	for (const [job, running] of jobs) {
		if (running.seat !== seat) continue;
		jobs.delete(job);
		host?.cancelAsyncJob?.(job);
		log({ op: "stop", seat });
	}
};

const reap = (line: Line) => {
	const cancelled = (line.e.cancel as { seat?: string } | undefined)?.seat;
	if (cancelled && LEADERS[line.by]) stop(cancelled);
	if (line.e.done || line.e.fail) stop(line.by);
	if (line.e.close && LEADERS[line.by]) for (const running of [...jobs.values()]) stop(running.seat);
};

const drain = (each: (line: Line) => void) => {
	try {
		const size = statSync(tape.path).size;
		if (size <= tape.read) return;
		const chunk = Buffer.alloc(size - tape.read);
		readSync(tape.fd, chunk, 0, chunk.length, tape.read);
		tape.read = size;
		const rows = (tape.rest + chunk.toString("utf8")).split("\n");
		tape.rest = rows.pop() ?? "";
		for (const row of rows) {
			try {
				each(JSON.parse(row) as Line);
			} catch {
				continue;
			}
		}
	} catch {
		detach();
	}
};

export default function swarm(pi: ExtensionAPI) {
	const run = async (args: string[], cwd?: string, limit?: number) => {
		try {
			const result = await pi.exec(BIN, args, {
				...(cwd ? { cwd } : {}),
				...(limit === undefined ? {} : { signal: AbortSignal.timeout(limit) }),
			});
			return { code: result.code ?? 1, out: String(result.stdout ?? ""), err: String(result.stderr ?? "") };
		} catch (error) {
			return { code: 1, out: "", err: String(error) };
		}
	};

	const seek = async () => {
		if (host || Date.now() - lead.sought <= SEEK_MS) return;
		lead.sought = Date.now();
		await attach();
	};

	const bubblewrap = async () => {
		try {
			const result = await pi.exec(BWRAP, PROBE, {});
			return { code: result.code ?? 1, err: String(result.stderr ?? "") };
		} catch (error) {
			return { code: 1, err: String(error) };
		}
	};

	const jailing = (): Promise<boolean> => {
		if (process.env[JAIL] !== JAIL_ON) return Promise.resolve(false);
		jail.probed ??= bubblewrap().then(probe => {
			if (probe.code !== 0) host?.ui.notify(`${NO_JAIL} ${probe.err.trim()}`, "warning");
			return probe.code === 0;
		});
		return jail.probed;
	};

	const sealOf = async (id: string, input: Record<string, unknown>): Promise<Sealed | undefined> => {
		const where = real(tape.path);
		if (process.env[JAIL] !== JAIL_ON || typeof input.command !== "string" || where === undefined) return undefined;
		const seat = seatOf(id);
		const root = brokerRoot(process.env);
		const socket = seat === undefined ? undefined : socketPath(root, where, seat);
		if (seat !== undefined && socket !== undefined && existsSync(socket)) {
			return { seat, root, broker: { seat, socket }, launcher: launcherPath(root, where, seat), tape: where };
		}
		await snapshot.reading;
		if (!sees(snapshot.now) || !(await jailing())) return undefined;
		const launcher = seat === undefined ? strangerPath(root, where) : launcherPath(root, where, seat);
		return { seat, root, launcher, tape: where };
	};

	const cage = async (sealed: Sealed, command: string, input: Record<string, unknown>, ctx: Host) => {
		if (!fits(command)) return { block: true, reason: TOO_LONG };
		await snapshot.reading;
		const cwd = ctx.cwd ?? process.cwd();
		const home = real(swarmHome(process.env));
		const cell = {
			frozen: home === undefined ? [sealed.tape] : [home, sealed.tape],
			...shares(sealed.seat ?? "", cwd, snapshot.now?.seats ?? [], real),
			sockets: sealed.root,
			hidden: hiddenSockets(),
			broker: sealed.broker,
		};
		try {
			install(sealed.launcher, script(cell));
		} catch (error) {
			return { block: true, reason: `${NOT_JAILED} ${String(error)}` };
		}
		return { input: { ...input, command: invocation(sealed.launcher, command) } };
	};

	const standing = async (): Promise<Standing | undefined> => {
		if (tape.fd < 0) return undefined;
		try {
			return JSON.parse((await run(["status", "--json", "--tape", tape.path])).out) as Standing;
		} catch {
			return undefined;
		}
	};

	const refresh = (): Promise<Standing | undefined> => {
		const reading = snapshot.reading.then(standing).then(now => {
			snapshot.now = now;
			return now;
		});
		snapshot.reading = reading;
		return reading;
	};

	const open = async () => (await standing())?.open === true;

	const waiting = async (): Promise<string | undefined> => {
		const now = await standing();
		if (now?.open !== true) return undefined;
		if (now.phase === PREFLIGHT) return `${PANEL_KEYS} ${WAIT_FOR_CAST}`;
		return now.broke === true ? `${PANEL_KEYS} ${WAIT_FOR_BUDGET}` : undefined;
	};

	const heard = (line: Line) => {
		reap(line);
		if (STATE_LINES.some(word => word in line.e)) refresh();
	};

	const attach = async () => {
		const found = (await run(["path"])).out.trim();
		if (!found || found === tape.path || !existsSync(found)) return;
		detach();
		try {
			tape.fd = openSync(found, "a+");
			tape.path = found;
			tape.read = statSync(found).size;
			tape.watcher = watch(found, () => drain(heard));
			tape.watcher.on("error", detach);
		} catch {
			detach();
			return;
		}
		lead.spent = fromTape((await refresh())?.lead);
	};

	const shown = async (pane: string): Promise<boolean> => {
		try {
			const listed = JSON.parse(String((await pi.exec("tern", ["ls", "--json"], {})).stdout ?? "")) as Listed;
			const tabs = (listed.sessions ?? []).flatMap(session => session.tabs ?? []);
			const mine = tabs.find(tab => (tab.blocks ?? []).some(block => String(block.id) === pane));
			return (mine?.blocks ?? []).some(block => block.live !== false && PANEL.test(block.command ?? ""));
		} catch {
			return false;
		}
	};

	const panel = async (ctx: Host, asked: boolean) => {
		const pane = process.env.TERN_PANE;
		if (!pane) return ctx.ui.notify(`Run \`${BIN} ui\` in another pane to watch the swarm.`, "info");
		if (await shown(pane)) return asked ? ctx.ui.notify(ALREADY_OPEN, "info") : undefined;
		const opened = await pi.exec("tern", ["split", pane, "right", "--cwd", ctx.cwd, "--", BIN, "ui"], {});
		if (opened.code !== 0) ctx.ui.notify(`Could not open the panel: ${String(opened.stderr ?? "").trim()}`, "warning");
	};

	const ask = async (goal: string, ctx: Host): Promise<boolean> => {
		await attach();
		const now = await standing();
		const tally = now?.tally ?? {};
		if (now?.open && (tally.spawning ?? 0) + (tally.active ?? 0) > 0) {
			ctx.ui.notify(STILL_WORKING, "warning");
			return false;
		}
		if (now?.open && (tally.seats ?? 0) > 0) await run(["close", "--tape", tape.path, "--", SUPERSEDED]);
		if ((await run(["plan", "--new", "--goal", headline(goal)])).code !== 0) return true;
		await attach();
		lead.runs = tape.fd >= 0;
		append(post(USER, COORDINATOR, goal));
		return true;
	};

	const resume = async (ctx: Host) => {
		await attach();
		const now = await refresh();
		if (now?.open !== true) return ctx.ui.notify(NOTHING_OPEN, "info");
		lead.runs = true;
		const mine = [...jobs.values()].map(running => running.seat);
		for (const held of now.seats ?? []) {
			const gone = LIVE[held.stage ?? ""] && held.name && !mine.includes(held.name) && !closing.has(held.name);
			if (gone && held.name) append(cancel(held.name, ORPHANED));
		}
		await panel(ctx, false);
		const handover = await run(["resume", "--tape", tape.path]);
		if (handover.code !== 0) return ctx.ui.notify(`Could not resume: ${handover.err.trim()}`, "warning");
		pi.sendUserMessage(`${CARRY_ON}\n\n${handover.out}`);
	};

	const orders = async (input: Record<string, unknown>) => {
		const now = await refresh();
		if (!sees(now)) return undefined;
		const seats = (now?.seats ?? []).map(held => held.name);
		const wanted = itemsOf(input)
			.map(item => item?.name ?? "")
			.filter(name => seats.includes(name));
		const found = new Map<string, string>();
		await Promise.all(
			wanted.map(async seat => {
				const brief = await run(["brief", "--tape", tape.path, "--", seat]);
				if (brief.code === 0 && brief.out.trim()) found.set(seat, brief.out.trim());
			}),
		);
		const revised = briefed(input, found);
		return revised ? { input: revised } : undefined;
	};

	const finish = async (running: Running) => {
		const { seat, said, spent } = running;
		const where = tape.path;
		if (said) append(post(seat, COORDINATOR, said));
		const summary = said || FINISHED;
		if (!running.checked) return append(done(seat, summary, spent));
		const args = ["done", "--tape", where, "--usage", JSON.stringify(spent), "--", seat, gist(summary)];
		const recorded = await run(args, host?.cwd);
		if (recorded.code === 0) return;
		const why = recorded.err.trim();
		const error = clip(recorded.code === CHECK_FAILED ? why : `${NOT_RECORDED} ${why}`);
		await run(["fail", "--tape", where, "--usage", JSON.stringify(spent), "--", seat, error]);
	};

	const wire = (bus: Bus) => {
		bus.on(CHILD_EVENT, raw => {
			const event = raw as ChildEvent;
			const running = jobs.get(event?.id ?? "");
			const inner = event?.event;
			if (!running || !inner) return;
			if (inner.type === "tool_execution_start") {
				const doing = describe(inner);
				if (doing && doing !== running.doing) {
					running.doing = doing;
					append(note(running.seat, doing, inner.toolName ?? "", running.spent));
				}
				return;
			}
			if (inner.type !== "message_end" || inner.message?.role !== "assistant") return;
			running.spent = plus(running.spent, fromOmp(inner.message.usage));
			const said = text(inner.message.content).trim();
			if (said) running.said = said;
		});

		bus.on(LIFECYCLE, raw => {
			const event = raw as Lifecycle;
			const running = jobs.get(event?.id ?? "");
			if (!running || !event.id || !ENDINGS[event.status ?? ""]) return;
			jobs.delete(event.id);
			unshelter(running.seat);
			log({ op: "exit", seat: running.seat, how: event.status });
			if (event.status === "completed") {
				const settled = finish(running)
					.catch(() => undefined)
					.finally(() => closing.delete(running.seat));
				closing.set(running.seat, settled);
			} else if (event.status === "failed") {
				append(fail(running.seat, running.said || "The worker failed.", running.spent));
			} else {
				append(cancel(running.seat, "The worker was stopped."));
			}
		});
	};

	pi.registerCommand("swarm", {
		description: "Run a swarm on this task, with a live panel and a pre-flight for models",
		handler: async (args: string, ctx: Host) => {
			const goal = args.trim();
			if (goal === "ui" || goal === "") return panel(ctx, true);
			if (goal === "resume") return resume(ctx);
			if (goal === "status") return ctx.ui.notify((await run(["status"])).out.trim() || "No swarm here yet.", "info");
			if (!(await ask(goal, ctx))) return;
			await panel(ctx, false);
			pi.sendUserMessage(
				`Run this task as a swarm if it is worth one. Read skill://swarm first and follow it from its step 0. If the task is not worth a swarm, say why, close the tape and do the work yourself. If it is: plan, offer, wait for my confirmation in the panel, then start the seats.\n\nTask: ${goal}`,
			);
		},
	});

	pi.on("session_start", async (_event: unknown, ctx: Host) => {
		if (ctx.agent?.kind !== MAIN) return;
		host = ctx;
		const bus = pi.events as unknown as Bus;
		if (wired !== bus) {
			wired = bus;
			wire(bus);
		}
		await attach();
	});

	pi.on("session_shutdown", (_event: unknown, ctx: Host) => {
		if (ctx.agent?.kind !== MAIN) return;
		detach();
		seated.clear();
		jail.probed = undefined;
	});

	pi.on("session_compact", async (_event: unknown, ctx: Host) => {
		if (ctx.agent?.kind !== MAIN || !sees(await refresh())) return;
		const handover = await run(["resume", "--tape", tape.path]);
		if (handover.code !== 0 || !handover.out.trim()) return;
		pi.sendMessage(
			{ customType: RESUME_TYPE, content: handover.out, display: false, attribution: "agent" },
			{ deliverAs: "nextTurn" },
		);
	});

	pi.on("message_end", (event: { message?: Spoken }, ctx: Host) => {
		if (ctx.agent?.kind !== MAIN || event.message?.role !== "assistant") return;
		lead.spent = plus(lead.spent, fromOmp(event.message.usage));
	});

	pi.on("tool_execution_start", (event: ChildCall, ctx: Host) => {
		if (ctx.agent?.kind !== MAIN || !lead.runs || !sees(snapshot.now)) return;
		const doing = describe(event);
		if (!doing || doing === lead.doing) return;
		lead.doing = doing;
		append(note(COORDINATOR, doing, event.toolName ?? "", lead.spent));
	});

	pi.on("tool_result", async (event: ToolEvent, ctx: Host) => {
		if (ctx.agent?.kind !== MAIN) return;
		const command = String(event.input?.command ?? event.input?.code ?? "");
		if (!SHELL_TOOLS[event.toolName ?? ""] || !PLAN.test(command)) return;
		await attach();
		lead.runs = tape.fd >= 0;
	});

	pi.on("tool_call", async (event: ToolEvent, ctx: Host) => {
		const input = event.input ?? {};
		const tool = event.toolName ?? "";
		const main = ctx.agent?.kind === MAIN;
		if (tool === TASK_TOOL && main) {
			briefs.set(event.toolCallId ?? "", itemsOf(input));
			if (briefs.size > BRIEFS_KEPT) briefs.delete(briefs.keys().next().value as string);
			return orders(input);
		}
		if (!main && (SHELL_TOOLS[tool] || FILE_TOOLS[tool])) await seek();
		const id = ctx.agent?.id ?? "";
		const sealed = !main && tool === BASH_TOOL ? await sealOf(id, input) : undefined;
		const given = String(input.command ?? input.code ?? "");
		const command = sealed ? unwrap(given, sealed.launcher) : given;
		if (sealed && launchersIn(flat(command), sealed.root).some(path => path !== sealed.launcher)) {
			return { block: true, reason: NOT_YOURS };
		}
		if (SHELL_TOOLS[tool] && confirms(command) && (await open())) return { block: true, reason: ONLY_THE_USER };
		if (SHELL_TOOLS[tool] && reachesTape(command)) return { block: true, reason: NOT_THE_TAPE };
		if (SHELL_TOOLS[tool] && (tool === "eval" ? typesFromCode(command) : typesFromShell(command))) {
			const reason = await waiting();
			if (reason) return { block: true, reason };
		}
		const aimed = FILE_TOOLS[tool] ? targets(input) : [];
		if (aimed.some(target => touchesTape(target, ctx.cwd ?? "."))) return { block: true, reason: NOT_THE_TAPE };
		if (!main && aimed.length > 0) {
			await snapshot.reading;
			const reason = trespass(seatOf(id), ctx.cwd ?? ".", aimed, snapshot.now?.seats ?? []);
			if (reason) return { block: true, reason };
		}
		if (sealed) return cage(sealed, command, input, ctx);
		const target = String(input.path ?? "");
		const peer = PEER.exec(target)?.[1];
		if (tool === "write" && peer && (await open())) {
			const seat = seated.get(peer);
			if (seat && !jobs.has(peer)) return { block: true, reason: `The seat \`${seat}\` ${RUNS_ONCE}` };
			const from = main ? COORDINATOR : (jobs.get(id)?.seat ?? "");
			const to = seat ?? COORDINATOR;
			if (from && from !== to) append(post(from, to, String(input.content ?? "")));
		}
	});

	pi.on("before_subagent_spawn", async (event: SpawnEvent, ctx: Host) => {
		if (ctx.agent?.kind !== MAIN) return;
		const began = Date.now();
		const left = () => SPAWN_BUDGET_MS - (Date.now() - began);
		const late = () => left() <= 0;
		const now = await refresh();
		if (!sees(now)) return;
		const item = briefs.get(event.parentToolCallId ?? "")?.[event.itemIndex ?? 0] ?? {};
		const seat = String(item.name ?? "");
		const agent = typeof event.agent === "string" ? event.agent : event.agent?.name;
		const profile = String(agent ?? item.agent ?? DEFAULT_PROFILE);
		const model = String(event.patterns?.[0] ?? event.modelRole ?? "");
		if (late()) return { block: true, reason: TOO_SLOW };
		if (closing.size > 0) await Promise.race([Promise.all([...closing.values()]), Bun.sleep(SETTLE_MS)]);
		if (late()) return { block: true, reason: TOO_SLOW };
		const claim = await run(["spawn", "--tape", tape.path, "--", seat, profile, model], undefined, left());
		log({ op: "claim", seat, profile, accepted: claim.code === 0 });
		if (claim.code !== 0) {
			return {
				block: true,
				reason: `The swarm tape did not accept this spawn (${claim.err.trim() || "no reason given"}). While a swarm is open, every task is a planned seat on the profile the user confirmed: name the task after its seat and use that agent. \`swarm status\` shows the cast.`,
			};
		}
		const worker = String(event.spawnKey ?? seat);
		const root = brokerRoot(process.env);
		const where = real(tape.path) ?? tape.path;
		let broke: string | undefined;
		try {
			prepare(root);
			const record = recordPath(root, where, worker);
			writeFileSync(record, seat, { mode: RECORD_MODE });
			written.set(record, seat);
		} catch (error) {
			broke = `${NO_RECORD} ${String(error)}`;
		}
		if (broke === undefined && (await jailing())) {
			try {
				brokers.set(seat, await serve(root, where, seat, put));
			} catch (error) {
				broke = `${NOT_JAILED} ${String(error)}`;
			}
		}
		if (broke !== undefined) {
			append(fail(seat, broke));
			return { block: true, reason: broke };
		}
		const checked = Boolean(now?.seats?.find(held => held.name === seat)?.check);
		jobs.set(worker, { seat, said: "", doing: "", spent: NO_USAGE, checked });
		log({ op: "start", seat });
		seated.set(worker, seat);
		append(post(COORDINATOR, seat, String(item.assignment ?? item.task ?? "")));
	});
}
