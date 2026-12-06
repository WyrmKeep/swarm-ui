export type Item = { name?: string; agent?: string; task?: string; assignment?: string; steps?: string[] };

const GAP = "\n\n";

export const itemsOf = (input: Record<string, unknown>): Item[] =>
	(Array.isArray(input.tasks) ? input.tasks : [input]) as Item[];

const extend = (item: Item, brief: string): Item => {
	if (Array.isArray(item.steps) && typeof item.steps[0] === "string") {
		return { ...item, steps: [`${item.steps[0]}${GAP}${brief}`, ...item.steps.slice(1)] };
	}
	if (typeof item.task === "string") return { ...item, task: `${item.task}${GAP}${brief}` };
	return item;
};

export const briefed = (input: Record<string, unknown>, briefs: Map<string, string>): Record<string, unknown> | undefined => {
	const items = itemsOf(input);
	const revised = items.map(item => {
		const brief = briefs.get(item?.name ?? "");
		return brief ? extend(item, brief) : item;
	});
	if (revised.every((item, at) => item === items[at])) return undefined;
	return Array.isArray(input.tasks) ? { ...input, tasks: revised } : revised[0];
};
