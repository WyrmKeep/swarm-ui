export const COORDINATOR = "coordinator";
export const USER = "user";
export const POST_LIMIT = 12000;
export const MICROS_PER_DOLLAR = 1_000_000;

export type Line = { t: number; by: string; e: Record<string, unknown> };
export type Usage = { input: number; output: number; cache_read: number; cache_write: number; micros: number };
export type Checked = { exit: number; ms: number };
export type Spent = { input?: number; output?: number; cacheRead?: number; cacheWrite?: number; cost?: { total?: number } };

export const NO_USAGE: Usage = { input: 0, output: 0, cache_read: 0, cache_write: 0, micros: 0 };

const line = (by: string, e: Record<string, unknown>, t = Date.now()): Line => ({ t, by, e });

const present = (key: string, value: unknown): Record<string, unknown> => (value ? { [key]: value } : {});

const count = (value: unknown): number => (typeof value === "number" && Number.isFinite(value) ? value : 0);

export const fromOmp = (spent: Spent | undefined): Usage => ({
	input: count(spent?.input),
	output: count(spent?.output),
	cache_read: count(spent?.cacheRead),
	cache_write: count(spent?.cacheWrite),
	micros: Math.round(count(spent?.cost?.total) * MICROS_PER_DOLLAR),
});

export const fromTape = (usage: Partial<Usage> | undefined): Usage => ({
	input: count(usage?.input),
	output: count(usage?.output),
	cache_read: count(usage?.cache_read),
	cache_write: count(usage?.cache_write),
	micros: count(usage?.micros),
});

export const plus = (a: Usage, b: Usage): Usage => ({
	input: a.input + b.input,
	output: a.output + b.output,
	cache_read: a.cache_read + b.cache_read,
	cache_write: a.cache_write + b.cache_write,
	micros: a.micros + b.micros,
});

export const clip = (text: string, limit = POST_LIMIT): string =>
	text.length > limit ? `${text.slice(0, limit)}\n\n[cut at ${limit} characters]` : text;

const LABEL = /^(?:#{1,6}\s.*|\*\*[^*]+\*\*:?|.*:)$/;
const BULLET = /^(?:[-*+]|\d+[.)])\s+/;
const SIGN_OFF =
	/^(?:(?:all|assignment|task|work|implementation|everything)?\s*(?:is\s+)?(?:done|complete|completed|finished)[.!]*\s*)+$/i;

const said = (text: string): string[] =>
	text
		.split("\n")
		.map(row => row.trim())
		.filter(row => row.length > 0);

export const headline = (text: string): string => said(text)[0] ?? "";

export const gist = (text: string): string => {
	const rows = said(text).filter(row => !LABEL.test(row));
	return (rows.find(row => !SIGN_OFF.test(row)) ?? rows[0] ?? said(text)[0] ?? "").replace(BULLET, "");
};

export const note = (seat: string, text: string, tool = "", usage?: Usage, t?: number): Line =>
	line(seat, { note: { text, ...present("tool", tool), ...present("usage", usage) } }, t);

export const post = (from: string, to: string, body: string, t?: number): Line =>
	line(from, { post: { to, body: clip(body) } }, t);

export const decide = (by: string, key: string, text: string, t?: number): Line =>
	line(by, { decide: { key, text } }, t);

export const done = (seat: string, summary: string, usage?: Usage, check?: Checked, t?: number): Line =>
	line(seat, { done: { summary: gist(summary), ...present("check", check), ...present("usage", usage) } }, t);

export const fail = (seat: string, error: string, usage?: Usage, t?: number): Line =>
	line(seat, { fail: { error: clip(error), ...present("usage", usage) } }, t);

export const cancel = (seat: string, reason: string, t?: number): Line =>
	line(COORDINATOR, { cancel: { seat, reason } }, t);

export const encode = (entry: Line): string => `${JSON.stringify(entry)}\n`;
