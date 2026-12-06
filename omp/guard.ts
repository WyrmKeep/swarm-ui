const QUOTING = /\\\r?\n|["'`\\]/g;
const CONFIRM = /\bswarm\b(?:[\s,]+--?[\w-]*(?:[\s,=]+(?!confirm\b)[^\s,-]\S*)?)*[\s,]+confirm\b/;
const TAPE_FLAG = /--tape[\s,=]+\S+/g;

const flat = (command: string): string => command.replace(QUOTING, "");

export const confirms = (command: string): boolean => CONFIRM.test(flat(command));

export const reaches = (command: string, tape: string): boolean =>
	tape.length > 0 && flat(command).replace(TAPE_FLAG, "").includes(tape);
