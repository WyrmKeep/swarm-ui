export const COORDINATOR = "coordinator";
export const USER = "user";
export const POST_LIMIT = 12000;

export type Line = { t: number; by: string; e: Record<string, unknown> };

const line = (by: string, e: Record<string, unknown>, t = Date.now()): Line => ({ t, by, e });

export const clip = (text: string, limit = POST_LIMIT): string =>
	text.length > limit ? `${text.slice(0, limit)}\n\n[cut at ${limit} characters]` : text;

const LABEL = /^(?:#{1,6}\s.*|\*\*[^*]+\*\*:?|.*:)$/;
const BULLET = /^(?:[-*+]|\d+[.)])\s+/;

const said = (text: string): string[] =>
	text
		.split("\n")
		.map(row => row.trim())
		.filter(row => row.length > 0);

export const headline = (text: string): string => said(text)[0] ?? "";

export const gist = (text: string): string => {
	const rows = said(text);
	return (rows.find(row => !LABEL.test(row)) ?? rows[0] ?? "").replace(BULLET, "");
};

export const note = (seat: string, text: string, tool = "", t?: number): Line =>
	line(seat, { note: tool ? { text, tool } : { text } }, t);

export const post = (from: string, to: string, body: string, t?: number): Line =>
	line(from, { post: { to, body: clip(body) } }, t);

export const done = (seat: string, summary: string, t?: number): Line =>
	line(seat, { done: { summary: gist(summary) } }, t);

export const fail = (seat: string, error: string, t?: number): Line =>
	line(seat, { fail: { error: clip(error) } }, t);

export const cancel = (seat: string, reason: string, t?: number): Line =>
	line(COORDINATOR, { cancel: { seat, reason } }, t);

export const encode = (entry: Line): string => `${JSON.stringify(entry)}\n`;
