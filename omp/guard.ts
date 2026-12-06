import { basename, isAbsolute, relative, sep } from "node:path";
import { canonical } from "./disk";

const QUOTING = /\\\r?\n|["'`\\]/g;
const CONFIRM = /\bswarm\b(?:[\s,]+--?[\w-]*(?:[\s,=]+(?!confirm\b)[^\s,-]\S*)?)*[\s,]+confirm\b/;
const TAPE_FLAG = /--tape[\s,=]+\S+/g;
const HASHLINE = /^\[(.+)#[0-9A-Fa-f]+\]$/;
const HEADERS = /^\[(.+?)#[0-9A-Fa-f]+\]/gm;
const MOVES = /^MV[ \t]+(.+?)[ \t]*$/gm;
const WHOLE_QUOTE = /^(["'])(.*)\1$/;
const SCHEME = /^[A-Za-z][A-Za-z0-9+.-]+:[/]{2}/;
const ENDED: Record<string, true> = { done: true, failed: true, cancelled: true };
const ASKING = "Edit only your own paths. If the plan must change, ask the coordinator.";

const CONTINUED = /\\\r?\n/g;
const HEREDOC = /(<<-?[ \t]*(["']?)(\w+)\2[^\n]*)\n([\s\S]*?)\n[ \t]*\3[ \t]*(?=\n|$)/g;
const QUOTED = /'([^']*)'|"((?:\\[\s\S]|[^"\\])*)"/g;
const BREAKS = /&&|\|\||[;&|\n(){}`]/;
const HOLE = /\u0000(\d+)\u0000/g;
const ESCAPED = /\\(.)/g;
const SUBSTITUTION = /\$\(|`/;
const ASSIGNMENT = /^\w+=/;
const FLAG = /^-/;
const DURATION = /^\d+(?:\.\d+)?[smhd]?$/;
const INLINE = /^-[a-z]*[cep]$|^--eval$/;
const TERN_CODE = /\btern\b(?:[\s,]+--?[\w-]*(?:[\s,=]+(?!(?:send|run|ctl)\b)[^\s,-]\S*)?)*[\s,]+(?:send|run|ctl)\b/;
const TERN_VERB = /^(?:send|run|ctl)$/;
const SHELL = /^(?:sh|bash|zsh|dash|ksh)$/;
const INTERPRETER = /^(?:python3?|node|bun|deno|perl|ruby)$/;
const PREFIX =
	/^(?:sudo|doas|env|exec|time|nohup|command|builtin|xargs|timeout|nice|setsid|stdbuf|watch|if|then|else|elif|do|while|until|!)$/;

export type Holding = { name?: string; stage?: string; owns?: string[] };

export const flat = (command: string): string => command.replace(QUOTING, "");

export const confirms = (command: string): boolean => CONFIRM.test(flat(command));

export const ended = (stage: string | undefined): boolean => ENDED[stage ?? ""] === true;

export const reaches = (command: string, tape: string): boolean =>
	tape.length > 0 && flat(command).replace(TAPE_FLAG, "").includes(tape);

export const typesFromCode = (code: string): boolean => TERN_CODE.test(flat(code));

const invokes = (words: string[], bodies: string[]): boolean => {
	const at = words.findIndex(
		word => !(ASSIGNMENT.test(word) || FLAG.test(word) || DURATION.test(word) || PREFIX.test(basename(word))),
	);
	if (at < 0) return false;
	const program = basename(words[at]);
	const args = words.slice(at + 1);
	if (program === "tern") {
		const stop = args.indexOf("--");
		return args.slice(0, stop < 0 ? args.length : stop).some(word => TERN_VERB.test(word));
	}
	const scripts = args.filter((_, index) => INLINE.test(args[index - 1] ?? ""));
	if (SHELL.test(program)) return [...scripts, ...bodies].some(typesFromShell);
	if (program === "eval") return typesFromShell(args.join(" "));
	return INTERPRETER.test(program) && [...scripts, ...bodies].some(typesFromCode);
};

export const typesFromShell = (script: string): boolean => {
	const strings: string[] = [];
	const bodies: string[] = [];
	const nested: string[] = [];
	const bare = script
		.replace(CONTINUED, "")
		.replace(HEREDOC, (_, head: string, _quote: string, _mark: string, body: string) => {
			bodies.push(body);
			return head;
		})
		.replace(QUOTED, (_, single: string | undefined, double: string | undefined) => {
			if (double !== undefined && SUBSTITUTION.test(double)) nested.push(double);
			strings.push(single ?? double ?? "");
			return `\u0000${strings.length - 1}\u0000`;
		});
	const commands = bare.split(BREAKS).map(piece =>
		piece
			.split(/\s+/)
			.filter(word => word.length > 0)
			.map(word => word.replace(HOLE, (_, at: string) => strings[Number(at)]).replace(ESCAPED, "$1")),
	);
	return nested.some(typesFromShell) || commands.some(words => invokes(words, bodies));
};

export const plain = (target: string): string => HASHLINE.exec(target)?.[1] ?? target;

const unquoted = (path: string): string => WHOLE_QUOTE.exec(path)?.[2] ?? path;

const texts = (value: unknown): string[] =>
	typeof value === "string" ? [value] : Array.isArray(value) ? value.filter(item => typeof item === "string") : [];

export const targets = (input: Record<string, unknown>): string[] => {
	const edits = Array.isArray(input.edits) ? (input.edits as Record<string, unknown>[]) : [];
	const script = typeof input.input === "string" ? input.input : "";
	return [
		...texts(input.path),
		...texts(input.paths),
		...texts(input.rename),
		...texts(input.move),
		...edits.flatMap(edit => [...texts(edit.path), ...texts(edit.rename), ...texts(edit.move)]),
		...[...script.matchAll(HEADERS)].map(found => found[1]),
		...[...script.matchAll(MOVES)].map(found => unquoted(found[1])),
	]
		.map(plain)
		.filter(target => target.length > 0 && !SCHEME.test(target));
};

const parts = (path: string, separator = "/"): string[] => path.split(separator).filter(part => part.length > 0);

const within = (root: string, target: string): string[] | undefined => {
	const found = relative(root, target);
	if (found === "" || found === ".." || found.startsWith(`..${sep}`) || isAbsolute(found)) return undefined;
	return parts(found, sep);
};

const covers = (own: string[], target: string[]): boolean =>
	own.length > 0 && own.length <= target.length && own.every((part, at) => part === target[at]);

const listed = (owns: string[]): string => owns.map(path => `\`${path}\``).join(", ");

export const trespass = (
	seat: string | undefined,
	project: string,
	paths: string[],
	seats: Holding[],
): string | undefined => {
	const root = canonical(project, project);
	const place = (owned: string): string[] => within(root, canonical(owned, root)) ?? [];
	const owns = seat === undefined ? [] : (seats.find(held => held.name === seat)?.owns ?? []);
	const who = seat === undefined ? "This agent" : `The seat \`${seat}\``;
	for (const path of paths) {
		const target = within(root, canonical(path, project));
		if (!target) continue;
		const shown = target.join("/");
		if (owns.length > 0) {
			if (owns.some(owned => covers(place(owned), target))) continue;
			return `\`${shown}\` is outside the paths the seat \`${seat}\` owns: ${listed(owns)}. ${ASKING}`;
		}
		const holder = seats.find(
			held =>
				held.name !== seat && !ended(held.stage) && (held.owns ?? []).some(owned => covers(place(owned), target)),
		);
		if (holder) return `\`${shown}\` belongs to the seat \`${holder.name}\`. ${who} owns no paths. ${ASKING}`;
	}
	return undefined;
};
