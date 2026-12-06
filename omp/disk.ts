import { randomBytes } from "node:crypto";
import { chmodSync, readdirSync, readFileSync, realpathSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { isAbsolute, resolve } from "node:path";
import type { Entry } from "./jail";

export const real = (path: string): string | undefined => {
	try {
		return realpathSync(path);
	} catch {
		return undefined;
	}
};

export const list = (dir: string): Entry[] => {
	try {
		return readdirSync(dir, { withFileTypes: true }).map(entry => ({
			name: entry.name,
			socket: entry.isSocket(),
			directory: entry.isDirectory(),
		}));
	} catch {
		return [];
	}
};

const HOME_PREFIX = /^~(?=\/|$)/;
const TRAILING_SEPARATORS = /(?<=.)\/+$/;
const SEPARATOR = "/";
const PRIVATE_EXECUTABLE = 0o700;
const SUFFIX_BYTES = 6;

export const contents = (path: string): string | undefined => {
	try {
		return readFileSync(path, "utf8");
	} catch {
		return undefined;
	}
};

export const install = (path: string, content: string) => {
	if (contents(path) === content) return;
	const staging = `${path}.${randomBytes(SUFFIX_BYTES).toString("hex")}`;
	writeFileSync(staging, content, { mode: PRIVATE_EXECUTABLE });
	chmodSync(staging, PRIVATE_EXECUTABLE);
	renameSync(staging, path);
};

export const remove = (path: string) => {
	try {
		rmSync(path, { force: true });
	} catch {
		return;
	}
};

const settled = (path: string): string => {
	const tail: string[] = [];
	let head = path;
	for (;;) {
		try {
			return resolve(realpathSync.native(head), ...tail);
		} catch {
			const cut = head.lastIndexOf(SEPARATOR);
			if (cut < 0) return resolve(path);
			tail.unshift(head.slice(cut + 1));
			head = cut === 0 ? SEPARATOR : head.slice(0, cut);
		}
	}
};

export const canonical = (path: string, cwd: string): string => {
	const expanded = path.replace(HOME_PREFIX, homedir());
	const absolute = isAbsolute(expanded) ? expanded : `${cwd}${SEPARATOR}${expanded}`;
	return settled(absolute.replace(TRAILING_SEPARATORS, ""));
};
