import json
import re
import shutil
import sys
from pathlib import Path

USER = "user"
COORDINATOR = "coordinator"
NAME_LIMIT = 32
NAME = re.compile(r"[A-Za-z0-9_-]+")
SAFE = re.compile(r"[A-Za-z0-9_.-]+")
TLC_INT_LIMIT = 2**31 - 1
RESYNC = '{"t":'
SHOWN_WIDTH = 150
MODULE = "TraceRun"
SPEC_FILES = ("Swarm.tla", "SwarmTrace.tla")
LINE_KEYS = {"t", "by", "e"}
USAGE_KEYS = {"input", "output", "cache_read", "cache_write", "micros"}
OP_NAMES = {"claim", "start", "exit", "stop"}
EXIT_HOWS = {"completed", "failed", "aborted"}
FINISHERS = {"completed": {"done", "fail"}, "failed": {"fail"}}
INVARIANTS = (
    "Homes",
    "TagShape",
    "Conservation",
    "ClosedHasNoLiveSeat",
    "Consent",
    "OneAcceptedSpawnPerSeat",
    "SpawnCountMatchesRuns",
    "AtMostOneProcessPerSeat",
    "ProcessBackedBySpawn",
    "Order",
    "Apart",
    "Proof",
)
PROPERTIES = (
    "LifeOnlyMovesForward",
    "EndedStaysEnded",
    "StartedSeatsNeverLeave",
    "SeatCountsConserved",
    "OnlyTheTableMoves",
    "ConfirmsOnlyByUser",
    "SpawnsOnlyByCoordinator",
    "ProcessesNeverTouchTheFold",
    "StartedSeatsKeepTheirTerms",
    "BudgetGate",
    "BudgetOnlyByUser",
    "UsageOnlyByItsOwner",
    "OnlyGoodDecisions",
)


class Misfit(Exception):
    pass


class Skipped(Exception):
    pass


class Refused(Exception):
    pass


class Tape:
    def __init__(self, number, end, raw, value):
        self.number = number
        self.end = end
        self.raw = raw
        self.by = value["by"]
        self.kind, self.body = next(iter(value["e"].items()))
        self.claim = None
        self.finish = None
        self.event = None


class Op:
    def __init__(self, number, raw, value):
        self.number = number
        self.raw = raw
        self.value = value
        self.name = value["op"]
        self.seat = value["seat"]
        self.pos = value["pos"]


def named(name):
    return len(name) <= NAME_LIMIT and NAME.fullmatch(name) is not None


def is_seat_name(name):
    return named(name) and name not in (USER, COORDINATOR)


def safe(text):
    return text if SAFE.fullmatch(text) else "~" + text.encode().hex()


def quote(text):
    return json.dumps(text)


def tla_set(items):
    return "{" + ", ".join(sorted(items)) + "}"


def plain_parts(path):
    if path.startswith("/"):
        return None
    parts = tuple(part for part in path.split("/") if part)
    if not parts or any(part in (".", "..") for part in parts):
        return None
    return parts


def overlap(one, other):
    return one[: len(other)] == other[: len(one)]


def whole_int(value):
    if type(value) is not int or value < 0:
        raise TypeError(value)
    return value


def whole_text(value):
    if not isinstance(value, str):
        raise TypeError(value)
    return value


def seat_ref(name):
    if not is_seat_name(whole_text(name)):
        raise Refused(name)
    return name


def micros_of(usage):
    if usage is None:
        return None
    if not set(usage) <= USAGE_KEYS:
        raise TypeError(usage)
    for key in usage:
        whole_int(usage[key])
    return usage.get("micros", 0)


def tools_of(profile):
    tools = profile.get("tools")
    return None if tools is None else frozenset(whole_text(tool) for tool in tools)


def plan_event(body):
    title = whole_text(body["goal"]["title"])
    threads = [whole_text(thread["id"]) for thread in body.get("threads", [])]
    whole_text(body["goal"].get("line", ""))
    seats = {}
    faulty = not title.strip() or len(set(threads)) != len(threads)
    faulty = faulty or not all(named(thread) for thread in threads)
    names = [whole_text(seat["name"]) for seat in body.get("seats", [])]
    faulty = faulty or len(set(names)) != len(names)
    faulty = faulty or not all(is_seat_name(name) for name in names)
    for seat in body.get("seats", []):
        whole_text(seat["task"])
        owns = [plain_parts(whole_text(path)) for path in seat.get("owns", [])]
        faulty = faulty or any(parts is None for parts in owns)
        seats[seat["name"]] = {
            "thread": whole_text(seat["thread"]),
            "needs": frozenset(whole_text(tool) for tool in seat.get("needs", [])),
            "after": [whole_text(name) for name in seat.get("after", [])],
            "owns": frozenset(parts for parts in owns if parts is not None),
            "check": bool(whole_text(seat.get("check", ""))),
        }
    if faulty:
        raise Refused(title)
    return {"kind": "plan", "threads": threads, "seats": seats}


def offer_event(body):
    profiles = {}
    names = [whole_text(profile["name"]) for profile in body["profiles"]]
    for profile in body["profiles"]:
        profiles[profile["name"]] = tools_of(profile)
    picks = {seat_ref(seat): whole_text(pick["profile"]) for seat, pick in body.get("picks", {}).items()}
    if len(set(names)) != len(names):
        raise Refused(names)
    return {"kind": "offer", "profiles": profiles, "picks": picks}


def confirm_event(body):
    cast = {seat_ref(seat): whole_text(profile) for seat, profile in body.get("cast", {}).items()}
    budget = body.get("budget")
    return {"kind": "confirm", "cast": cast, "budget": None if budget is None else whole_int(budget)}


def spawn_event(body):
    whole_text(body.get("model", ""))
    return {"kind": "spawn", "seat": seat_ref(body["seat"]), "profile": whole_text(body["profile"])}


def note_event(body):
    whole_text(body["text"])
    return {"kind": "note", "usage": micros_of(body.get("usage"))}


def post_event(body):
    whole_text(body["body"])
    to = whole_text(body["to"])
    if to not in (USER, COORDINATOR):
        seat_ref(to)
    return {"kind": "post", "to": to}


def decide_event(body):
    key = whole_text(body["key"])
    return {
        "kind": "decide",
        "key": key if named(key) else None,
        "blank": not whole_text(body["text"]).strip(),
    }


def done_event(body):
    whole_text(body.get("summary", ""))
    check = body.get("check")
    proved = False
    if check is not None:
        if not set(check) <= {"exit", "ms"}:
            raise TypeError(check)
        whole_int(check.get("ms", 0))
        if type(check["exit"]) is not int:
            raise TypeError(check)
        proved = check["exit"] == 0
    return {"kind": "done", "proved": proved, "usage": micros_of(body.get("usage"))}


def fail_event(body):
    whole_text(body.get("error", ""))
    return {"kind": "fail", "usage": micros_of(body.get("usage"))}


def cancel_event(body):
    whole_text(body.get("reason", ""))
    return {"kind": "cancel", "seat": seat_ref(body["seat"])}


def close_event(body):
    whole_text(body.get("outcome", ""))
    return {"kind": "close"}


HANDLERS = {
    "plan": plan_event,
    "offer": offer_event,
    "confirm": confirm_event,
    "spawn": spawn_event,
    "note": note_event,
    "post": post_event,
    "decide": decide_event,
    "done": done_event,
    "fail": fail_event,
    "cancel": cancel_event,
    "close": close_event,
}


def translate(line):
    handler = HANDLERS.get(line.kind)
    if handler is None:
        raise Skipped(line.kind)
    by = line.by
    try:
        if not isinstance(by, str):
            raise TypeError(by)
        if by not in (USER, COORDINATOR) and not is_seat_name(by):
            line.by = USER
            raise Refused(by)
        return handler(line.body)
    except Refused:
        return {"kind": "badplan"}
    except (KeyError, TypeError, AttributeError, ValueError):
        raise Skipped(line.kind) from None


def parse_text(text):
    starts = [0] + [hit.start() for hit in re.finditer(re.escape(RESYNC), text) if hit.start() > 0]
    for at in starts:
        try:
            value = json.loads(text[at:])
        except ValueError:
            continue
        if (
            isinstance(value, dict)
            and set(value) == LINE_KEYS
            and type(value["t"]) is int
            and isinstance(value["e"], dict)
            and len(value["e"]) == 1
        ):
            return value
    return None


def read_tape(path):
    data = Path(path).read_bytes()
    lines = []
    start = 0
    for number, raw in enumerate(data.split(b"\n"), 1):
        end = min(start + len(raw) + 1, len(data))
        start += len(raw) + 1
        if not raw:
            continue
        text = raw.decode("utf-8", errors="replace")
        value = parse_text(text)
        if value is None:
            print(f"skipped tape line {number}: it does not parse", file=sys.stderr)
            continue
        line = Tape(number, end, text.strip(), value)
        try:
            line.event = translate(line)
        except Skipped:
            print(f"skipped tape line {number}: it is not an event", file=sys.stderr)
            continue
        lines.append(line)
    return lines, len(data)


def read_ops(path, tape_size):
    ops = []
    last = 0
    for number, raw in enumerate(Path(path).read_text().splitlines(), 1):
        if not raw.strip():
            continue
        where = f"ops line {number}"
        try:
            value = json.loads(raw)
            name = value["op"]
            ok = (
                name in OP_NAMES
                and type(value["pos"]) is int
                and is_seat_name(whole_text(value["seat"]))
            )
            if name == "claim":
                ok = ok and isinstance(value["profile"], str) and type(value["accepted"]) is bool
            if name == "exit":
                ok = ok and value["how"] in EXIT_HOWS
        except (ValueError, KeyError, TypeError):
            ok = False
        if not ok:
            raise Misfit(f"{where} is not an op of the log format: {raw.strip()}")
        if value["pos"] < last:
            raise Misfit(f"{where}: pos {value['pos']} is before the pos of the op above it")
        if value["pos"] > tape_size:
            raise Misfit(f"{where}: pos {value['pos']} is past the end of the tape, {tape_size} bytes")
        last = value["pos"]
        ops.append(Op(number, raw.strip(), value))
    return ops


def merge(lines, ops):
    items = []
    taken = 0
    for op in ops:
        while taken < len(lines) and lines[taken].end <= op.pos:
            items.append(lines[taken])
            taken += 1
        items.append(op)
    items.extend(lines[taken:])
    return items


def claims_spawn(line, op):
    return (
        isinstance(line, Tape)
        and line.claim is None
        and line.by == COORDINATOR
        and line.kind == "spawn"
        and line.event["kind"] == "spawn"
        and line.event["seat"] == op.seat
        and line.event["profile"] == op.value["profile"]
    )


def finishes(line, op):
    return (
        isinstance(line, Tape)
        and line.by == op.seat
        and line.kind in FINISHERS[op.value["how"]]
        and line.event["kind"] == line.kind
    )


def fuse(items):
    spent = set()
    claimed = 0
    for at, item in enumerate(items):
        if not isinstance(item, Op):
            continue
        if item.name == "claim":
            claimed += 1
            line = next((line for line in items[:at] if claims_spawn(line, item)), None)
            if line is None:
                raise Misfit(
                    f"ops line {item.number}: claim of {item.seat} on {item.value['profile']} "
                    "has no spawn line before it"
                )
            line.claim = (f"d{claimed}", item)
            spent.add(at)
        if item.name == "exit" and item.value["how"] in FINISHERS:
            for later in items[at + 1 :]:
                if isinstance(later, Op) and later.seat == item.seat:
                    break
                if finishes(later, item):
                    later.finish = item
                    spent.add(at)
                    break
    return spent, claimed


class Tables:
    def __init__(self):
        self.seats = set()
        self.offered = {}
        self.referenced = set()
        self.threads = set()
        self.keys = set()
        self.needs = set()
        self.paths = set()
        self.micros = {}

    def seat(self, name):
        if is_seat_name(name):
            self.seats.add(name)

    def profile(self, name, tools):
        known = self.offered.setdefault(name, tools)
        if known != tools:
            raise Misfit(f"profile {name} is offered with different tools in different offers")

    def profiles(self):
        return set(self.offered) | self.referenced

    def usage(self, owner, micros):
        if micros is not None:
            self.micros[owner] = max(self.micros.get(owner, 0), micros)

    def take(self, line):
        event = line.event
        kind = event["kind"]
        if line.by not in (USER, COORDINATOR):
            self.seat(line.by)
        if kind == "plan":
            self.threads.update(safe(thread) for thread in event["threads"])
            for name, spec in event["seats"].items():
                self.seat(name)
                for name_after in spec["after"]:
                    self.seat(name_after)
                self.threads.add(safe(spec["thread"]))
                self.needs.add(spec["needs"])
                self.paths.update(spec["owns"])
        if kind == "offer":
            for name, tools in event["profiles"].items():
                self.profile(name, tools)
            for seat in event["picks"]:
                self.seat(seat)
            for name in event["picks"].values():
                self.referenced.add(name)
        if kind == "confirm":
            for seat, name in event["cast"].items():
                self.seat(seat)
                self.referenced.add(name)
            self.usage("budget", event["budget"])
        if kind in ("spawn", "cancel"):
            self.seat(event["seat"])
        if kind == "spawn":
            self.referenced.add(event["profile"])
        if kind == "post":
            self.seat(event["to"])
        if kind == "decide" and event["key"] is not None:
            self.keys.add(event["key"])
        if kind in ("note", "done", "fail"):
            self.usage(line.by, event["usage"])


def check_micros(tables):
    total = sum(micros for owner, micros in tables.micros.items() if owner != "budget")
    if total > TLC_INT_LIMIT or tables.micros.get("budget", 0) > TLC_INT_LIMIT:
        raise Misfit("the usage in this tape is too large for TLC's integers")


def need_atom(needs):
    return "needs:" + ",".join(sorted(safe(tool) for tool in needs))


def path_atoms(path, tables):
    own = "/".join(safe(part) for part in path)
    atoms = {"path:" + own}
    for other in tables.paths:
        if other != path and overlap(path, other):
            pair = sorted([own, "/".join(safe(part) for part in other)])
            atoms.add("over:" + "|".join(pair))
    return atoms


def covers(tools, needs):
    return tools is None or needs <= tools


def seat_function(entries, default):
    if not entries:
        return f"[s \\in Seats |-> {default}]"
    cases = [f"s = {quote(seat)} -> {value}" for seat, value in sorted(entries.items())]
    cases.append(f"OTHER -> {default}")
    return "[s \\in Seats |-> CASE " + " [] ".join(cases) + "]"


def actor(name):
    if name == USER:
        return "User"
    if name == COORDINATOR:
        return "Coordinator"
    return quote(name)


def after_name(name):
    return quote(name) if is_seat_name(name) else "Nil"


def render_spec(spec, tables):
    owns = set()
    for path in spec["owns"]:
        owns.update(quote(atom) for atom in path_atoms(path, tables))
    after = tla_set(after_name(name) for name in spec["after"])
    return (
        f"[thread |-> {quote(safe(spec['thread']))}, need |-> {quote(need_atom(spec['needs']))}, "
        f"after |-> {after}, owns |-> {tla_set(owns)}, "
        f"check |-> {'TRUE' if spec['check'] else 'FALSE'}]"
    )


def number(value):
    return "Nil" if value is None else str(value)


def render_event(event, tables):
    kind = event["kind"]
    head = f'kind |-> "{kind}"'
    if kind == "plan":
        threads = tla_set(quote(safe(thread)) for thread in event["threads"])
        seats = seat_function({name: render_spec(spec, tables) for name, spec in event["seats"].items()}, "Nil")
        return f"[{head}, threads |-> {threads}, seats |-> {seats}]"
    if kind == "offer":
        profiles = tla_set(quote(safe(name)) for name in event["profiles"])
        picks = seat_function({seat: quote(safe(name)) for seat, name in event["picks"].items()}, "Nil")
        return f"[{head}, profiles |-> {profiles}, picks |-> {picks}]"
    if kind == "confirm":
        cast = seat_function({seat: quote(safe(name)) for seat, name in event["cast"].items()}, "Nil")
        return f"[{head}, cast |-> {cast}, budget |-> {number(event['budget'])}]"
    if kind == "spawn":
        return f"[{head}, seat |-> {quote(event['seat'])}, profile |-> {quote(safe(event['profile']))}]"
    if kind == "note":
        return f"[{head}, usage |-> {number(event['usage'])}]"
    if kind == "post":
        return f"[{head}, to |-> {actor(event['to'])}]"
    if kind == "decide":
        key = "Nil" if event["key"] is None else quote(safe(event["key"]))
        return f"[{head}, key |-> {key}, blank |-> {'TRUE' if event['blank'] else 'FALSE'}]"
    if kind == "done":
        proved = "TRUE" if event["proved"] else "FALSE"
        return f"[{head}, proved |-> {proved}, usage |-> {number(event['usage'])}]"
    if kind == "fail":
        return f"[{head}, usage |-> {number(event['usage'])}]"
    if kind == "cancel":
        return f"[{head}, seat |-> {quote(event['seat'])}]"
    return f"[{head}]"


def render_line(line, tables):
    return f"[by |-> {actor(line.by)}, e |-> {render_event(line.event, tables)}]"


def shown(text):
    return text if len(text) <= SHOWN_WIDTH else text[: SHOWN_WIDTH - 3] + "..."


def tape_note(line):
    return f"tape line {line.number}: {shown(line.raw)}"


def ops_note(op):
    return f"ops line {op.number}: {shown(op.raw)}"


def steps_of(items, spent, tables):
    steps = []
    for at, item in enumerate(items):
        if at in spent:
            continue
        if isinstance(item, Tape):
            text = render_line(item, tables)
            if item.claim:
                dispatcher, op = item.claim
                accepted = "TRUE" if op.value["accepted"] else "FALSE"
                record = (
                    f'[op |-> "claim", dispatcher |-> {quote(dispatcher)}, '
                    f"accepted |-> {accepted}, line |-> {text}]"
                )
                note = f"{ops_note(op)} claimed {tape_note(item)}"
            elif item.finish:
                record = f'[op |-> "finish", line |-> {text}]'
                note = f"{ops_note(item.finish)} then {tape_note(item)}"
            else:
                record = f'[op |-> "write", line |-> {text}]'
                note = tape_note(item)
        else:
            name = {"start": "start", "exit": "crash", "stop": "reap"}[item.name]
            record = f'[op |-> "{name}", seat |-> {quote(item.seat)}]'
            note = ops_note(item)
        steps.append((record, note))
    return steps


def module_text(steps):
    body = ",\n    ".join(record for record, _ in steps)
    log = f"<<\n    {body}\n>>" if steps else "<< >>"
    return (
        f"---------------------------- MODULE {MODULE} ----------------------------\n"
        "EXTENDS SwarmTrace\n\n"
        f"TraceLog == {log}\n\n"
        "=============================================================================\n"
    )


def config_text(tables, dispatchers):
    needs = {need_atom(needs): needs for needs in tables.needs}
    cover_pairs = {
        "{" + quote(safe(name)) + ", " + quote(atom) + "}"
        for name, tools in tables.offered.items()
        for atom, wanted in needs.items()
        if covers(tools, wanted)
    }
    paths = set()
    for path in tables.paths:
        paths.update(quote(atom) for atom in path_atoms(path, tables))
    constants = [
        ("Seats", tla_set(quote(seat) for seat in tables.seats)),
        ("Profiles", tla_set(quote(safe(name)) for name in tables.profiles())),
        ("Threads", tla_set(quote(thread) for thread in tables.threads)),
        ("Needs", tla_set(quote(atom) for atom in needs)),
        ("Covers", tla_set(cover_pairs)),
        ("Dispatchers", tla_set(quote(name) for name in dispatchers)),
        ("Paths", tla_set(paths)),
        ("Costs", "{}"),
        ("Budgets", "{}"),
        ("Keys", tla_set(quote(safe(key)) for key in tables.keys)),
        ("User", quote(USER)),
        ("Coordinator", quote(COORDINATOR)),
        ("Nil", "nil"),
        ("AdversaryOn", "TRUE"),
        ("FullAlphabet", "FALSE"),
        ("ReaperStopsAllEnded", "TRUE"),
        ("OrderingOn", "TRUE"),
        ("ChecksOn", "TRUE"),
    ]
    lines = ["SPECIFICATION TraceSpec", "CONSTANTS"]
    lines += [f"    {name} = {value}" for name, value in constants]
    lines.append("    Trace <- TraceLog")
    lines.append("    Symmetry <- NoSymmetry")
    lines += ["INVARIANTS"] + [f"    {name}" for name in INVARIANTS]
    lines += ["PROPERTIES"] + [f"    {name}" for name in PROPERTIES]
    return "\n".join(lines) + "\n"


def build(tape_path, ops_path):
    lines, tape_size = read_tape(tape_path)
    ops = read_ops(ops_path, tape_size)
    tables = Tables()
    for line in lines:
        tables.take(line)
    for op in ops:
        tables.seat(op.seat)
        if op.name == "claim":
            tables.referenced.add(op.value["profile"])
    check_micros(tables)
    items = merge(lines, ops)
    spent, claimed = fuse(items)
    return tables, steps_of(items, spent, tables), [f"d{k}" for k in range(1, claimed + 1)]


def main(argv):
    tape_path, ops_path, work = argv[1:4]
    try:
        tables, steps, dispatchers = build(tape_path, ops_path)
    except Misfit as why:
        print(f"FAIL {why}")
        return 1
    work = Path(work)
    work.mkdir(parents=True, exist_ok=True)
    here = Path(__file__).resolve().parent
    for name in SPEC_FILES:
        shutil.copyfile(here / name, work / name)
    (work / f"{MODULE}.tla").write_text(module_text(steps))
    (work / f"{MODULE}.cfg").write_text(config_text(tables, dispatchers))
    notes = [f"step {at} of {len(steps)}: {note}" for at, (_, note) in enumerate(steps, 1)]
    (work / "steps.txt").write_text("\n".join(notes) + "\n")
    print(f"{len(steps)} steps")
    return 0


sys.exit(main(sys.argv))
