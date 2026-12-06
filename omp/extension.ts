import type { ExtensionAPI } from "@oh-my-pi/pi-coding-agent";
import { closeSync, existsSync, openSync, readSync, statSync, watch, writeSync, type FSWatcher } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { confirms, reaches } from "./guard";
import { cancel, COORDINATOR, done, encode, fail, headline, type Line, note, post, USER } from "./lines";

const ROOT = dirname(import.meta.dir);
const BUILT = join(ROOT, "target", "release", "swarm");
const BIN = process.env.SWARM_BIN ?? (existsSync(BUILT) ? BUILT : "swarm");
const MAIN = "main";
const DEFAULT_PROFILE = "task";
const TASK_TOOL = "task";
const SHELL_TOOLS: Record<string, true> = { bash: true, eval: true };
const FILE_TOOLS: Record<string, true> = { write: true, edit: true };
const LEADERS: Record<string, true> = { [USER]: true, [COORDINATOR]: true };
const ENDINGS: Record<string, true> = { completed: true, failed: true, aborted: true };
const OVER: Record<string, true> = { done: true, failed: true, cancelled: true };
const TELLING = ["path", "command", "pattern", "query", "url", "code"];
const NOTE_LIMIT = 80;
const BRIEFS_KEPT = 32;
const PLAN = /\bswarm\b[^\n;&|]*\bplan\b/;
const PEER = /^agent:\/\/([^/\s]+)/;
const PANEL = /(?:^|\/)swarm ui(?: --still)?$/;
const HASHLINE = /^\[(.+)#[0-9A-Fa-f]+\]$/;
const LIFECYCLE = "task:subagent:lifecycle";
const CHILD_EVENT = "task:subagent:event";
const ONLY_THE_USER =
	"Only the user confirms the cast. They do it in the Swarm panel, or by running `swarm confirm` themselves. Run `swarm wait --for cast` and wait.";
const NOT_THE_TAPE = "Read the swarm with `swarm status`. Its tape is written through the `swarm` command only.";
const STILL_WORKING =
	"Seats are still working on the swarm in this folder. Wait for them or close it from the panel (Shift+C), then ask again.";
const SUPERSEDED = "A new swarm was asked for.";
const RUNS_ONCE =
	"has ended, and a seat runs once. For more work, send the plan again with a new seat, offer a profile for it and wait for the cast.";
const ALREADY_OPEN = "The Swarm panel is already open in this tab.";

type Item = { name?: string; agent?: string; task?: string; assignment?: string };
type Running = { seat: string; said: string; doing: string };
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
type ChildCall = { type?: string; toolName?: string; intent?: unknown; args?: Record<string, unknown> };
type ChildEvent = { id?: string; event?: ChildCall & { message?: { role?: string; content?: unknown } } };
type Lifecycle = { id?: string; status?: string };
type Standing = {
	open?: boolean;
	tally?: { seats?: number; spawning?: number; active?: number };
	seats?: { name?: string; stage?: string }[];
};
type Listed = { sessions?: { tabs?: { blocks?: { id?: number; command?: string; live?: boolean }[] }[] }[] };

const tape = { path: "", fd: -1, read: 0, rest: "", watcher: undefined as FSWatcher | undefined };
const briefs = new Map<string, Item[]>();
const jobs = new Map<string, Running>();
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

const touchesTape = (target: string, cwd: string): boolean => {
	if (!tape.path || !target) return false;
	const plain = HASHLINE.exec(target)?.[1] ?? target;
	return resolve(cwd, plain) === tape.path;
};

const detach = () => {
	try {
		tape.watcher?.close();
		if (tape.fd >= 0) closeSync(tape.fd);
	} catch {
		tape.fd = -1;
	}
	Object.assign(tape, { path: "", fd: -1, read: 0, rest: "", watcher: undefined });
	jobs.clear();
};

const append = (entry: Line) => {
	if (tape.fd < 0) return;
	try {
		writeSync(tape.fd, encode(entry));
	} catch {
		detach();
	}
};

const stop = (seat: string) => {
	for (const [job, running] of jobs) {
		if (running.seat !== seat) continue;
		jobs.delete(job);
		host?.cancelAsyncJob?.(job);
	}
};

const reap = (line: Line) => {
	const cancelled = (line.e.cancel as { seat?: string } | undefined)?.seat;
	if (cancelled && LEADERS[line.by]) stop(cancelled);
	if (line.e.done || line.e.fail) stop(line.by);
	if (line.e.close && LEADERS[line.by]) for (const running of [...jobs.values()]) stop(running.seat);
};

const drain = () => {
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
				reap(JSON.parse(row) as Line);
			} catch {
				continue;
			}
		}
	} catch {
		detach();
	}
};

export default function swarm(pi: ExtensionAPI) {
	const run = async (args: string[]) => {
		try {
			const result = await pi.exec(BIN, args, {});
			return { code: result.code ?? 1, out: String(result.stdout ?? ""), err: String(result.stderr ?? "") };
		} catch (error) {
			return { code: 1, out: "", err: String(error) };
		}
	};

	const attach = async () => {
		const found = (await run(["path"])).out.trim();
		if (!found || found === tape.path || !existsSync(found)) return;
		detach();
		try {
			tape.fd = openSync(found, "a+");
			tape.path = found;
			tape.read = statSync(found).size;
			tape.watcher = watch(found, drain);
			tape.watcher.on("error", detach);
		} catch {
			detach();
		}
	};

	const standing = async (): Promise<Standing | undefined> => {
		if (tape.fd < 0) return undefined;
		try {
			return JSON.parse((await run(["status", "--json", "--tape", tape.path])).out) as Standing;
		} catch {
			return undefined;
		}
	};

	const open = async () => (await standing())?.open === true;

	const cast = async () => {
		const now = await standing();
		return now?.open === true && (now.tally?.seats ?? 0) > 0;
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
		append(post(USER, COORDINATOR, goal));
		return true;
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
					append(note(running.seat, doing));
				}
				return;
			}
			if (inner.type !== "message_end" || inner.message?.role !== "assistant") return;
			const said = text(inner.message.content).trim();
			if (said) running.said = said;
		});

		bus.on(LIFECYCLE, raw => {
			const event = raw as Lifecycle;
			const running = jobs.get(event?.id ?? "");
			if (!running || !event.id || !ENDINGS[event.status ?? ""]) return;
			jobs.delete(event.id);
			if (event.status === "completed") {
				if (running.said) append(post(running.seat, COORDINATOR, running.said));
				append(done(running.seat, running.said || "Finished."));
			} else if (event.status === "failed") {
				append(fail(running.seat, running.said || "The worker failed."));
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
			if (goal === "status") return ctx.ui.notify((await run(["status"])).out.trim() || "No swarm here yet.", "info");
			if (!(await ask(goal, ctx))) return;
			await panel(ctx, false);
			pi.sendUserMessage(
				`Run a swarm for this task. Read skill://swarm first and follow it: plan, offer, wait for my confirmation in the panel, then start the seats.\n\nTask: ${goal}`,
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
		if (ctx.agent?.kind === MAIN) detach();
	});

	pi.on("tool_result", async (event: ToolEvent, ctx: Host) => {
		if (ctx.agent?.kind !== MAIN) return;
		const command = String(event.input?.command ?? event.input?.code ?? "");
		if (SHELL_TOOLS[event.toolName ?? ""] && PLAN.test(command)) await attach();
	});

	pi.on("tool_call", async (event: ToolEvent, ctx: Host) => {
		const input = event.input ?? {};
		const tool = event.toolName ?? "";
		if (tool === TASK_TOOL && ctx.agent?.kind === MAIN) {
			briefs.set(event.toolCallId ?? "", (Array.isArray(input.tasks) ? input.tasks : [input]) as Item[]);
			if (briefs.size > BRIEFS_KEPT) briefs.delete(briefs.keys().next().value as string);
			return;
		}
		const command = String(input.command ?? input.code ?? "");
		if (SHELL_TOOLS[tool] && confirms(command) && (await open())) return { block: true, reason: ONLY_THE_USER };
		if (SHELL_TOOLS[tool] && reaches(command, tape.path)) return { block: true, reason: NOT_THE_TAPE };
		const target = String(input.path ?? "");
		if (FILE_TOOLS[tool] && touchesTape(target, ctx.cwd ?? ".")) return { block: true, reason: NOT_THE_TAPE };
		const peer = PEER.exec(target)?.[1];
		const now = tool === "write" && peer ? await standing() : undefined;
		if (peer && now?.open) {
			const name = jobs.get(peer)?.seat ?? peer;
			const seat = now.seats?.find(known => known.name === name);
			if (seat && OVER[seat.stage ?? ""]) return { block: true, reason: `The seat \`${name}\` ${RUNS_ONCE}` };
			const from = ctx.agent?.kind === MAIN ? COORDINATOR : (jobs.get(ctx.agent?.id ?? "")?.seat ?? "");
			const to = seat?.name ?? COORDINATOR;
			if (from && from !== to) append(post(from, to, String(input.content ?? "")));
		}
	});

	pi.on("before_subagent_spawn", async (event: SpawnEvent, ctx: Host) => {
		if (ctx.agent?.kind !== MAIN || !(await cast())) return;
		const item = briefs.get(event.parentToolCallId ?? "")?.[event.itemIndex ?? 0] ?? {};
		const seat = String(item.name ?? "");
		const agent = typeof event.agent === "string" ? event.agent : event.agent?.name;
		const profile = String(agent ?? item.agent ?? DEFAULT_PROFILE);
		const model = String(event.patterns?.[0] ?? event.modelRole ?? "");
		const claim = await run(["spawn", "--tape", tape.path, "--", seat, profile, model]);
		if (claim.code !== 0) {
			return {
				block: true,
				reason: `The swarm tape did not accept this spawn (${claim.err.trim() || "no reason given"}). While a swarm is open, every task is a planned seat on the profile the user confirmed: name the task after its seat and use that agent. \`swarm status\` shows the cast.`,
			};
		}
		jobs.set(String(event.spawnKey ?? seat), { seat, said: "", doing: "" });
		append(post(COORDINATOR, seat, String(item.assignment ?? item.task ?? "")));
	});
}
