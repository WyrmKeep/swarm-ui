import { expect, test } from "bun:test";
import { confirms, reaches } from "./guard";

const TAPE = "/home/me/.local/state/swarm/tapes/1-flashcards.jsonl";
const PLAN_THAT_WAS_BLOCKED = `swarm plan --new <<'JSON'
{"goal": {"title": "Flashcard study site in plain web code"},
 "threads": [{"id": "screens", "title": "Screens to manage and study"}],
 "seats": [{"name": "ui-kit", "thread": "screens", "task": "js/ui.js toasts, confirm and form dialogs"}]}
JSON`;

test("a plan that only mentions the word is not a confirm", () => {
	expect(confirms(PLAN_THAT_WAS_BLOCKED)).toBe(false);
	expect(confirms("swarm help | grep confirm")).toBe(false);
	expect(confirms("git commit -m 'swarm-ui: confirm dialog copy'")).toBe(false);
	expect(confirms("report_issue 'the swarm guard said only the user confirms the cast'")).toBe(false);
});

test("every spelling of the confirm command is one", () => {
	expect(confirms("swarm confirm --all")).toBe(true);
	expect(confirms("cd /tmp && /usr/local/bin/swarm confirm a=fast")).toBe(true);
	expect(confirms(`swarm --tape ${TAPE} confirm --all`)).toBe(true);
	expect(confirms('sw""arm con\'\'firm --all')).toBe(true);
	expect(confirms("swarm \\\nconfirm --all")).toBe(true);
	expect(confirms('subprocess.run(["swarm", "confirm", "--all"])')).toBe(true);
});

test("flags ahead of the word do not hide it", () => {
	expect(confirms("swarm --all confirm")).toBe(true);
	expect(confirms("swarm --json confirm --all")).toBe(true);
	expect(confirms("swarm --by user confirm --all")).toBe(true);
	expect(confirms("swarm -- confirm a=fast")).toBe(true);
	expect(confirms(`swarm --tape=${TAPE} confirm --all`)).toBe(true);
	expect(confirms("swarm --json status; echo confirm")).toBe(false);
	expect(confirms("swarm --stall 5 status | grep confirm")).toBe(false);
	expect(confirms("swarm --all confirmation")).toBe(false);
});

test("the tape is named only as the value of --tape", () => {
	expect(reaches(`swarm status --tape ${TAPE}`, TAPE)).toBe(false);
	expect(reaches(`swarm wait --for cast --tape "${TAPE}"`, TAPE)).toBe(false);
	expect(reaches("swarm status", TAPE)).toBe(false);
	expect(reaches("cat anything", "")).toBe(false);
});

test("any other mention of the tape file is a reach for it", () => {
	expect(reaches(`echo '{"t":1,"by":"user","e":{}}' >> ${TAPE}`, TAPE)).toBe(true);
	expect(reaches(`swarm status --tape ${TAPE}; cat "${TAPE}"`, TAPE)).toBe(true);
});
