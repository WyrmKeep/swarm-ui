import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { ended, type Holding } from "./guard";

export type Env = Record<string, string | undefined>;
export type Real = (path: string) => string | undefined;
export type Entry = { name: string; socket: boolean; directory: boolean };
export type Listing = (dir: string) => Entry[];
export type Cell = {
	seat: string;
	cwd: string;
	frozen: string[];
	others: string[];
	mine: string[];
	sockets: string;
	socket: string;
	hidden: string[];
};

export const BWRAP = "bwrap";
export const BROKER_VARIABLE = "SWARM_BROKER";
export const SEAT_VARIABLE = "SWARM_SEAT";
const SHELL = "bash";
const NULL_DEVICE = "/dev/null";
const PAGE_BYTES = 4096;
const ARGUMENT_PAGES = 32;
const ARGUMENT_BYTES = PAGE_BYTES * ARGUMENT_PAGES - 1;
const STATE_HOME = ".local/state/swarm";
const TERN_VARIABLES = ["TERN_PANE_SOCKET", "TERN_DAEMON_SOCKET", "TERN_WINDOW_SOCKET"];
const TERN_NAME = /^(?:so\.stencil\.)?tern\b/;
const QUOTE = /'/g;
const ESCAPED_QUOTE = "'\\''";

const ISOLATION = ["--die-with-parent", "--new-session", "--unshare-pid", "--dev-bind", "/", "/", "--proc", "/proc"];

export const PROBE = [...ISOLATION, "true"];

const quote = (word: string): string => `'${word.replace(QUOTE, ESCAPED_QUOTE)}'`;

export const fits = (command: string): boolean => Buffer.byteLength(command) <= ARGUMENT_BYTES;

export const argv = (command: string, cell: Cell): string[] => [
	BWRAP,
	...ISOLATION,
	...cell.frozen.flatMap(path => ["--ro-bind", path, path]),
	...cell.others.flatMap(path => ["--ro-bind-try", path, path]),
	...cell.mine.flatMap(path => ["--bind-try", path, path]),
	"--tmpfs",
	cell.sockets,
	"--bind",
	cell.socket,
	cell.socket,
	...cell.hidden.flatMap(path => ["--ro-bind", NULL_DEVICE, path]),
	"--setenv",
	BROKER_VARIABLE,
	cell.socket,
	"--setenv",
	SEAT_VARIABLE,
	cell.seat,
	"--chdir",
	cell.cwd,
	"--",
	SHELL,
	"-c",
	command,
];

export const jailed = (command: string, cell: Cell): string => argv(command, cell).map(quote).join(" ");

export const swarmHome = (env: Env): string => {
	if (env.SWARM_HOME) return env.SWARM_HOME;
	if (env.XDG_STATE_HOME) return join(env.XDG_STATE_HOME, "swarm");
	return join(env.HOME ?? "", STATE_HOME);
};

const inside = (parent: string, child: string): boolean => {
	const found = relative(parent, child);
	return found === "" || (found !== ".." && !found.startsWith(`..${sep}`) && !isAbsolute(found));
};

const present = (found: string | undefined): found is string => found !== undefined;

const owned = (seats: Holding[], project: string, real: Real, wanted: (held: Holding) => boolean): string[] => [
	...new Set(
		seats
			.filter(wanted)
			.flatMap(held => held.owns ?? [])
			.map(path => real(resolve(project, path)))
			.filter(present),
	),
];

export const shares = (
	seat: string,
	project: string,
	seats: Holding[],
	real: Real,
): { others: string[]; mine: string[] } => {
	const own = owned(seats, project, real, held => held.name === seat);
	const others = owned(seats, project, real, held => held.name !== seat && !ended(held.stage)).filter(
		path => !own.some(kept => inside(kept, path)),
	);
	return { others, mine: own.filter(path => others.some(other => inside(other, path))) };
};

const socketsIn = (dir: string, list: Listing): string[] =>
	list(dir)
		.filter(entry => entry.socket)
		.map(entry => join(dir, entry.name));

const ternIn = (dir: string, list: Listing): string[] =>
	list(dir)
		.filter(entry => TERN_NAME.test(entry.name))
		.flatMap(entry =>
			entry.socket ? [join(dir, entry.name)] : entry.directory ? socketsIn(join(dir, entry.name), list) : [],
		);

export const ternSockets = (env: Env, tmp: string, list: Listing): string[] => {
	const given = TERN_VARIABLES.map(name => env[name] ?? "")
		.filter(path => isAbsolute(path))
		.filter(path => socketsIn(dirname(path), list).includes(path));
	const runtime = env.XDG_RUNTIME_DIR ? ternIn(env.XDG_RUNTIME_DIR, list) : [];
	return [...new Set([...given, ...runtime, ...ternIn(tmp, list)])];
};
