import { readdirSync, realpathSync } from "node:fs";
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
