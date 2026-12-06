import type { ExtensionAPI } from "@oh-my-pi/pi-coding-agent";
import { closeSync, existsSync, openSync, readSync, statSync, watch, writeSync, type FSWatcher } from "node:fs";
import { dirname, join } from "node:path";
import { cancel, COORDINATOR, done, encode, fail, headline, type Line, note, post, USER } from "./lines";

const ROOT = dirname(import.meta.dir);
const BUILT = join(ROOT, "target", "release", "swarm");
const BIN = process.env.SWARM_BIN ?? (existsSync(BUILT) ? BUILT : "swarm");
const REJECTED = 2;
const MAIN = "main";
const DEFAULT_PROFILE = "task";
const TASK_TOOL = "task";
const SHELL_TOOLS = new Set(["bash", "eval"]);
const CONFIRM = /\bswarm\b[^\n;&|]*\bconfirm\b/;
const PLAN = /\bswarm\b[^\n;&|]*\bplan\b/;
const PEER = /^agent:\/\/([^/\s]+)/;
const LIFECYCLE = "task:subagent:lifecycle";
const CHILD_EVENT = "task:subagent:event";
const ENDINGS = new Set(["completed", "failed", "aborted"]);
const TELLING = ["path", "command", "pattern", "query", "url", "code"];
const NOTE_LIMIT = 80;

type Item = { name?: string; agent?: string; task?: string; assignment?: string };
type Running = { profile: string; said: string; doing: string };

const tape = { path: "", fd: -1, read: 0, watcher: undefined as FSWatcher | undefined };
const briefs = new Map<string, Item[]>();
const seats = new Map<string, Running>();
let wired = false;

const describe = (call: { toolName?: string; intent?: unknown; args?: Record<string, unknown> }): string => {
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

export default function swarm(pi: ExtensionAPI) {
	const run = async (args: string[]) => {
		const result = await pi.exec(BIN, args, {});
		return { code: result.code ?? 1, out: String(result.stdout ?? ""), err: String(result.stderr ?? "") };
	};

	const detach = () => {
		tape.watcher?.close();
		if (tape.fd >= 0) closeSync(tape.fd);
		Object.assign(tape, { path: "", fd: -1, read: 0, watcher: undefined });
		seats.clear();
	};

	const attach = async (reap: (line: Line) => void) => {
		const found = (await run(["path"])).out.trim();
		if (!found || found === tape.path || !existsSync(found)) return;
		detach();
		tape.path = found;
		tape.fd = openSync(found, "a+");
		tape.read = statSync(found).size;
		let rest = "";
		tape.watcher = watch(found, () => {
			const size = statSync(found).size;
			if (size <= tape.read) return;
			const chunk = Buffer.alloc(size - tape.read);
			readSync(tape.fd, chunk, 0, chunk.length, tape.read);
			tape.read = size;
			const rows = (rest + chunk.toString("utf8")).split("\n");
			rest = rows.pop() ?? "";
			for (const row of rows) {
				try {
					reap(JSON.parse(row) as Line);
				} catch {
					continue;
				}
			}
		});
	};

	const append = (entry: Line) => {
		if (tape.fd >= 0) writeSync(tape.fd, encode(entry));
	};

	const open = async () => {
		if (tape.fd < 0) return false;
		const status = await run(["status", "--json", "--tape", tape.path]);
		try {
			const phase = JSON.parse(status.out).phase;
			return phase !== "empty" && phase !== "complete";
		} catch {
			return false;
		}
	};

	const panel = async (ctx: any) => {
		const pane = process.env.TERN_PANE;
		if (!pane) return ctx.ui.notify(`Run \`${BIN} ui\` in another pane to watch the swarm.`, "info");
		const opened = await pi.exec("tern", ["split", pane, "right", "--cwd", ctx.cwd, "--", BIN, "ui"], {});
		if (opened.code !== 0) ctx.ui.notify(`Could not open the panel: ${String(opened.stderr ?? "").trim()}`, "warning");
	};

	pi.registerCommand("swarm", {
		description: "Run a swarm on this task, with a live panel and a pre-flight for models",
		handler: async (args: string, ctx: any) => {
			const goal = args.trim();
			if (goal === "ui" || goal === "") return panel(ctx);
			if (goal === "status") return ctx.ui.notify((await run(["status"])).out.trim() || "No swarm here yet.", "info");
			await panel(ctx);
			pi.sendUserMessage(
				`Run a swarm for this task. Read skill://swarm first and follow it: plan, offer, wait for my confirmation in the panel, then start the seats.\n\nTask: ${goal}`,
			);
		},
	});

	pi.on("session_start", async (_event: unknown, ctx: any) => {
		if (ctx.agent?.kind !== MAIN || wired) return;
		wired = true;
		const reap = (line: Line) => {
			const ended = (line.e.cancel as { seat?: string } | undefined)?.seat ?? (line.e.done || line.e.fail ? line.by : "");
			if (ended && seats.delete(ended)) ctx.cancelAsyncJob?.(ended);
			if (line.e.close && (line.by === USER || line.by === COORDINATOR)) {
				for (const seat of seats.keys()) ctx.cancelAsyncJob?.(seat);
				seats.clear();
			}
		};
		await attach(reap);

		pi.events.on(CHILD_EVENT, (event: any) => {
			const seat = seats.get(event?.id);
			const inner = event?.event;
			if (!seat || !inner) return;
			if (inner.type === "tool_execution_start") {
				const doing = describe(inner);
				if (doing && doing !== seat.doing) {
					seat.doing = doing;
					append(note(event.id, doing));
				}
				return;
			}
			if (inner.type !== "message_end" || inner.message?.role !== "assistant") return;
			const said = text(inner.message.content).trim();
			if (said) seat.said = said;
		});

		pi.events.on(LIFECYCLE, (event: any) => {
			const seat = seats.get(event?.id);
			if (!seat || !ENDINGS.has(event.status)) return;
			seats.delete(event.id);
			if (event.status === "completed") {
				if (seat.said) append(post(event.id, COORDINATOR, seat.said));
				append(done(event.id, seat.said || "Finished."));
			} else if (event.status === "failed") {
				append(fail(event.id, seat.said || "The worker failed."));
			} else if (event.status === "aborted") {
				append(cancel(event.id, "The worker was stopped."));
			}
		});

		pi.on("tool_result", async (event: any) => {
			const command = String(event?.input?.command ?? event?.input?.code ?? "");
			if (SHELL_TOOLS.has(event?.toolName) && PLAN.test(command)) await attach(reap);
		});
	});

	pi.on("session_shutdown", (_event: unknown, ctx: any) => {
		if (ctx.agent?.kind === MAIN) {
			detach();
			wired = false;
		}
	});

	pi.on("tool_call", async (event: any, ctx: any) => {
		const input = event?.input ?? {};
		if (event?.toolName === TASK_TOOL && ctx.agent?.kind === MAIN) {
			briefs.set(event.toolCallId, Array.isArray(input.tasks) ? input.tasks : [input]);
			return;
		}
		const command = String(input.command ?? input.code ?? "");
		if (SHELL_TOOLS.has(event?.toolName) && CONFIRM.test(command)) {
			return {
				block: true,
				reason: "Only the user confirms the cast. They do it in the Swarm panel, or by running `swarm confirm` themselves. Run `swarm wait --for cast` and wait.",
			};
		}
		const peer = PEER.exec(String(input.path ?? ""))?.[1];
		if (event?.toolName === "write" && peer && tape.fd >= 0) {
			const from = ctx.agent?.kind === MAIN ? COORDINATOR : String(ctx.agent?.id ?? "");
			append(post(from, seats.has(peer) ? peer : COORDINATOR, String(input.content ?? "")));
		}
	});

	pi.on("before_subagent_spawn", async (event: any, ctx: any) => {
		if (ctx.agent?.kind !== MAIN || !(await open())) return;
		const item = briefs.get(event.parentToolCallId)?.[event.itemIndex ?? 0] ?? {};
		const seat = String(item.name ?? "");
		const agent = typeof event.agent === "string" ? event.agent : event.agent?.name;
		const profile = String(agent ?? item.agent ?? DEFAULT_PROFILE);
		const model = String(event.patterns?.[0] ?? event.modelRole ?? "");
		const claim = await run(["spawn", seat, profile, model, "--tape", tape.path]);
		if (claim.code === REJECTED || claim.code !== 0) {
			return {
				block: true,
				reason: `The swarm tape did not accept this spawn (${claim.err.trim() || "no reason given"}). While a swarm is open, every task is a planned seat on the profile the user confirmed: name the task after its seat and use that agent. \`swarm status\` shows the cast.`,
			};
		}
		seats.set(seat, { profile, said: "", doing: "" });
		append(post(COORDINATOR, seat, String(item.assignment ?? item.task ?? "")));
		return { note: `seat ${seat}, confirmed on ${profile}` };
	});
}
