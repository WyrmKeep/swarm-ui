import { afterAll, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join, relative } from "node:path";
import { canonical } from "./disk";

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "swarm-disk-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const real = join(scratch, "real");
const other = join(scratch, "other");
mkdirSync(join(real, "inner", "deep"), { recursive: true });
mkdirSync(other);
writeFileSync(join(real, "file.txt"), "");
symlinkSync(real, join(scratch, "alias"));
symlinkSync(join(real, "inner", "deep"), join(real, "shortcut"));
symlinkSync(other, join(real, "inner", "out"));

test("a path is made absolute against the working directory and stripped of dots and trailing slashes", () => {
	expect(canonical("inner/deep/", real)).toBe(join(real, "inner", "deep"));
	expect(canonical("./inner//deep/../deep", real)).toBe(join(real, "inner", "deep"));
	expect(canonical(join(real, "inner"), "/nowhere")).toBe(join(real, "inner"));
	expect(canonical("/", real)).toBe("/");
});

test("links are followed wherever they sit in the path, and the working directory may be one", () => {
	expect(canonical(join(scratch, "alias", "inner"), "/")).toBe(join(real, "inner"));
	expect(canonical("inner", join(scratch, "alias"))).toBe(join(real, "inner"));
	expect(canonical("shortcut/x.rs", real)).toBe(join(real, "inner", "deep", "x.rs"));
	expect(canonical("inner/out/x.rs", real)).toBe(join(other, "x.rs"));
});

test("a dot-dot after a link goes to the parent of where the link leads, as the system does", () => {
	expect(canonical("shortcut/../y.rs", real)).toBe(join(real, "inner", "y.rs"));
	expect(canonical("inner/out/../y.rs", real)).toBe(join(scratch, "y.rs"));
});

test("a path that does not exist yet is judged by its nearest existing ancestor and the rest", () => {
	expect(canonical("shortcut/new/deeper/x.rs", real)).toBe(join(real, "inner", "deep", "new", "deeper", "x.rs"));
	expect(canonical(join(scratch, "alias", "missing", "..", "x.rs"), "/")).toBe(join(real, "x.rs"));
	expect(canonical("/no/such/place", "/")).toBe("/no/such/place");
});

test("a path below a file is kept as written below that file", () => {
	expect(canonical("file.txt/inner", real)).toBe(join(real, "file.txt", "inner"));
});

test("a leading ~ is the home folder, as omp spells it, and only a leading one", () => {
	const home = realpathSync(homedir());
	expect(canonical("~", real)).toBe(home);
	expect(canonical("~/", real)).toBe(home);
	expect(canonical("~/some/where/new.md", real)).toBe(join(home, "some", "where", "new.md"));
	expect(canonical(`~/${relative(home, real)}/inner`, "/")).toBe(join(real, "inner"));
	expect(canonical("~other/x", real)).toBe(join(real, "~other", "x"));
	expect(canonical("inner/~/x", real)).toBe(join(real, "inner", "~", "x"));
});
