import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { sample } from "./sample";

writeFileSync(join(import.meta.dir, "lines.fixture.jsonl"), sample());
