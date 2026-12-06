import { createHash } from "node:crypto";
import { chmodSync, lstatSync, mkdirSync, realpathSync, rmSync } from "node:fs";
import { createServer, type Socket } from "node:net";
import { tmpdir, userInfo } from "node:os";
import { join } from "node:path";
import { encode, type Line } from "./lines";

export type Append = (bytes: Buffer) => number;
export type Reply = { ok: true; end: number } | { ok: false; error: string };
export type Broker = { seat: string; socket: string; launcher: string; close: () => void };

const SEAT_NAME = "[A-Za-z0-9_-]{1,32}";
const SEAT = new RegExp(`^${SEAT_NAME}$`);
const SOCKET_SUFFIX = ".sock";
const LAUNCHER_SUFFIX = ".jail";
const STRANGER_SUFFIX = ".stranger";
const WORKER_SUFFIX = ".worker";
const REGEXP_SPECIALS = /[.*+?^${}()|[\]\\]/g;
const DIRECTORY = "swarm-broker";
const PRIVATE_DIRECTORY = 0o700;
const KEY_CHARACTERS = 12;
const REQUEST_LIMIT = 1 << 20;
const PATIENCE_MS = 5000;
const NEWLINE = 0x0a;

const refuse = (error: string): Reply => ({ ok: false, error });

const record = (value: unknown): value is Record<string, unknown> =>
	typeof value === "object" && value !== null && !Array.isArray(value);

const isLine = (value: unknown): value is Line =>
	record(value) &&
	typeof value.t === "number" &&
	Number.isFinite(value.t) &&
	typeof value.by === "string" &&
	record(value.e);

export const isSeat = (name: string): boolean => SEAT.test(name);

export const brokerRoot = (env: Record<string, string | undefined>): string =>
	env.XDG_RUNTIME_DIR ? join(env.XDG_RUNTIME_DIR, DIRECTORY) : join(tmpdir(), `${DIRECTORY}-${userInfo().uid}`);

const digest = (text: string): string => createHash("sha256").update(text).digest("hex").slice(0, KEY_CHARACTERS);

const named = (root: string, tape: string, seat: string, suffix: string): string => {
	if (!isSeat(seat)) throw new Error(`\`${seat}\` is not a seat name.`);
	return join(root, `${digest(tape)}-${seat}${suffix}`);
};

export const socketPath = (root: string, tape: string, seat: string): string => named(root, tape, seat, SOCKET_SUFFIX);

export const launcherPath = (root: string, tape: string, seat: string): string =>
	named(root, tape, seat, LAUNCHER_SUFFIX);

export const strangerPath = (root: string, tape: string): string => join(root, `${digest(tape)}${STRANGER_SUFFIX}`);

export const recordPath = (root: string, tape: string, worker: string): string =>
	join(root, `${digest(tape)}-${digest(worker)}${WORKER_SUFFIX}`);

export const launchersIn = (text: string, root: string): string[] => {
	const escaped = root.replace(REGEXP_SPECIALS, "\\$&");
	const launcher = new RegExp(`${escaped}/[0-9a-f]{${KEY_CHARACTERS}}-${SEAT_NAME}\\${LAUNCHER_SUFFIX}`, "g");
	return text.match(launcher) ?? [];
};

export const answer = (raw: string, tape: string, seat: string, append: Append): Reply => {
	let ask: unknown;
	try {
		ask = JSON.parse(raw);
	} catch {
		return refuse("The request is not JSON. Send one line of JSON with `tape` and `line`.");
	}
	if (!record(ask) || typeof ask.tape !== "string") {
		return refuse("The request is an object with `tape` (a path) and `line` (an object).");
	}
	let asked: string;
	try {
		asked = realpathSync(ask.tape);
	} catch {
		return refuse(`There is no tape at \`${ask.tape}\`.`);
	}
	if (asked !== tape) return refuse(`This socket appends to its own swarm's tape only, not to \`${ask.tape}\`.`);
	const line: unknown = ask.line;
	if (!isLine(line)) return refuse("A line is an object with `t` (a number), `by` (a name) and `e` (an object).");
	if (line.by !== seat) return refuse(`This socket writes as \`${seat}\` only. The line is by \`${line.by}\`.`);
	try {
		return { ok: true, end: append(Buffer.from(encode({ t: line.t, by: line.by, e: line.e }))) };
	} catch (error) {
		return refuse(`The tape could not be written: ${error instanceof Error ? error.message : String(error)}`);
	}
};

const meet = (client: Socket, waiting: Set<Socket>, reply: (raw: string) => Reply) => {
	let heard = Buffer.alloc(0);
	let settled = false;
	const settle = (verdict: Reply) => {
		settled = true;
		waiting.delete(client);
		client.end(`${JSON.stringify(verdict)}\n`);
	};
	waiting.add(client);
	client.setTimeout(PATIENCE_MS, () => client.destroy());
	client.on("error", () => client.destroy());
	client.on("close", () => waiting.delete(client));
	client.on("data", (chunk: Buffer) => {
		if (settled) return;
		heard = Buffer.concat([heard, chunk]);
		const end = heard.indexOf(NEWLINE);
		if (end >= 0) return settle(reply(heard.subarray(0, end).toString("utf8")));
		if (heard.length > REQUEST_LIMIT) settle(refuse(`The request is longer than ${REQUEST_LIMIT} bytes.`));
	});
	client.on("end", () => {
		if (settled) return;
		if (heard.length > 0) return settle(reply(heard.toString("utf8")));
		client.end();
	});
};

export const prepare = (root: string) => {
	mkdirSync(root, { recursive: true, mode: PRIVATE_DIRECTORY });
	const found = lstatSync(root);
	if (!found.isDirectory() || found.uid !== userInfo().uid)
		throw new Error(`\`${root}\` is not this user's directory.`);
	chmodSync(root, PRIVATE_DIRECTORY);
};

export const serve = async (root: string, tape: string, seat: string, append: Append): Promise<Broker> => {
	prepare(root);
	const socket = socketPath(root, tape, seat);
	const launcher = launcherPath(root, tape, seat);
	rmSync(socket, { force: true });
	const waiting = new Set<Socket>();
	const server = createServer(client => meet(client, waiting, raw => answer(raw, tape, seat, append)));
	const close = () => {
		server.close();
		for (const client of waiting) client.destroy();
		waiting.clear();
		rmSync(socket, { force: true });
		rmSync(launcher, { force: true });
	};
	const { promise, resolve, reject } = Promise.withResolvers<Broker>();
	server.on("error", error => {
		close();
		reject(error);
	});
	server.listen(socket, () => resolve({ seat, socket, launcher, close }));
	return promise;
};
