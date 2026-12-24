"""Checks the contract, the examples and the documents against each other. `just check` runs it."""

import base64
import copy
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "gen/python"))

import protovalidate
from google.protobuf import descriptor_pb2, json_format, message_factory

import vap.approval.v1alpha1.approval_pb2 as approval
import vap.connect.v1alpha1.connect_pb2 as connect
import vap.live.v1alpha1.live_pb2 as live
import vap.v1alpha1.common_pb2 as common
import vap.v1alpha1.handler_pb2 as handler
import vap.v1alpha1.registry_pb2 as registry
import vap.v1alpha1.satellite_pb2 as satellite
import vap.v1alpha1.speech_pb2 as speech

FILES = [m.DESCRIPTOR for m in (common, registry, satellite, speech, handler, connect, approval, live)]
MESSAGES = {n: d for f in FILES for n, d in f.message_types_by_name.items()}
ENUMS = {n: d for f in FILES for n, d in f.enum_types_by_name.items()}
METHODS = {m.name: m for f in FILES for s in f.services_by_name.values() for m in s.methods}
PROBLEMS = []


class Wrong(Exception):
    pass


def prefix(enum):
    return re.sub(r"(?<!^)(?=[A-Z])", "_", enum.name).upper() + "_"


def convert(value, field):
    if isinstance(value, list):
        return [convert(v, field) for v in value]
    if isinstance(value, dict) and "$message" in value:
        desc = MESSAGES[value["$message"].split(".")[-1]]
        return base64.b64encode(parse(desc, value["$body"]).SerializeToString()).decode()
    if field.type == field.TYPE_ENUM:
        return prefix(field.enum_type) + value.upper()
    return long_names(value, field.message_type) if field.type == field.TYPE_MESSAGE else value


def long_names(body, desc):
    fields = desc.fields_by_camelcase_name
    return {k: convert(v, fields[k]) if k in fields else v for k, v in body.items()}


def parse(desc, body):
    m = json_format.ParseDict(long_names(body, desc), message_factory.GetMessageClass(desc)())
    protovalidate.validate(m)
    if type(m).FromString(m.SerializeToString()) != m:
        raise Wrong("changed by encoding")
    # A sender must set a kind. Receivers do not check this, so that later versions can add kinds.
    for o in desc.oneofs:
        if not o.name.startswith("_") and m.WhichOneof(o.name) is None:
            raise Wrong(f"{desc.name} has no kind")
    return m


def order(lines):
    """The rules about order that one conversation can show. The numbers are those in the documents."""
    calls = {}
    for x in lines:
        calls.setdefault((x["call"], x["id"]), []).append(x)
    for (call, _), xs in calls.items():
        ins, outs = [x["body"] for x in xs if x["way"] == "in"], [x["body"] for x in xs if x["way"] == "out"]
        if METHODS[call].client_streaming and call != "SetIntents" and ("start" not in ins[0] or any("start" in b for b in ins[1:])):
            raise Wrong(f"{call}: start must be first, and only once (S5, S16, V1, H1)")
        if call == "Speak" and ("end" not in outs[-1] or any("end" in b for b in outs[:-1])):
            raise Wrong("Speak: the last report must have an end (S17)")
        if call == "Recognize" and not [b for b in outs if "transcript" in b][-1]["transcript"].get("final"):
            raise Wrong("Recognize: the last transcript must be final (V5)")
        if call == "Handle":
            handle(xs)
    primary = {}
    for x in lines:
        if x["call"] in ("Listen", "ListenText") and "assigned" in x["body"]:
            a = x["body"]["assigned"]
            if (a["part"] == "released") == ("turn" in a):
                raise Wrong("only a released satellite has no turn")
            if a["part"] == "primary":
                key = json.dumps(a["turn"])
                if primary.setdefault(key, x["id"]) != x["id"]:
                    raise Wrong("two primary satellites for one turn (S8)")
        if x["call"] in ("Listen", "ListenText") and "stop" in x["body"]:
            primary = {k: v for k, v in primary.items() if v != x["id"]}


def handle(xs):
    if xs[0].get("lost"):
        return
    start = xs[0]["body"]["start"]
    if "text" not in start and "audio" not in start:
        raise Wrong("a request needs text or audio (H1)")
    ended, asked, needs, answered, number, played = None, False, set(), False, 0, False
    for x in xs[1:]:
        (kind, v), = x["body"].items()
        if played:
            raise Wrong("nothing follows what was played (H13)")
        if x["way"] == "out":
            if ended:
                raise Wrong("the handler sent something after its ending (H10)")
            if kind == "end":
                ended = v
                if v == "not_an_answer" and not answered:
                    raise Wrong("there was no answer (H9)")
            elif kind == "part":
                if v["number"] not in (number, number + 1) or not v["number"]:
                    raise Wrong("parts are numbered from 1 (H5)")
                number = v["number"]
            elif kind == "question":
                asked = True
            elif kind == "need":
                needs.add(v["number"])
        elif kind == "answer":
            if not asked:
                raise Wrong("an answer without a question (H14)")
            asked, answered = False, True
        elif kind == "item":
            if v["number"] not in needs:
                raise Wrong("an item that nobody asked for (H16)")
            needs.remove(v["number"])
        elif kind == "played":
            if not ended:
                raise Wrong("played before the ending (H11, H12)")
            played = True
    if not ended:
        raise Wrong("no ending (H10)")
    if ended == "done" and not played:
        raise Wrong("the handler was not told what was played (H11)")
    if asked or needs:
        raise Wrong("the handler got no answer (H14, H16)")


def check(lines):
    for x in lines:
        m = METHODS[x["call"]]
        parse(m.input_type if x["way"] == "in" else m.output_type, x["body"])
    order(lines)


def refused(what, test):
    try:
        test()
    except (Wrong, protovalidate.ValidationError, json_format.ParseError):
        return
    PROBLEMS.append(f"accepted, but wrong: {what}")


def examples():
    talks = {p.stem: [json.loads(x) for x in p.read_text().splitlines()] for p in sorted((ROOT / "examples").glob("*.jsonl"))}
    for name, lines in talks.items():
        try:
            check(lines)
        except Exception as e:
            PROBLEMS.append(f"{name}: {e}")
    count = 0

    def wrong(what, name, change):
        nonlocal count
        lines = copy.deepcopy(talks[name])
        change(lines)
        count += 1
        refused(what, lambda: check(lines))

    def find(lines, call, key, way=None):
        return next(x for x in lines if x["call"] == call and key in x["body"] and way in (None, x["way"]))

    def before(lines, call, first, second):
        a, b = find(lines, call, first), find(lines, call, second)
        i, j = lines.index(a), lines.index(b)
        lines[i], lines[j] = lines[j], lines[i]

    wrong("a satellite with no part and no turn", "1-follow-up", lambda t: find(t, "Listen", "assigned")["body"]["assigned"].pop("turn"))
    wrong("two primary satellites", "1-follow-up", second_primary)
    wrong("audio before the start", "1-follow-up", lambda t: before(t, "Listen", "start", "audio"))
    wrong("a request with no turn", "1-follow-up", lambda t: find(t, "Handle", "start")["body"]["start"].pop("turn"))
    wrong("a request with no input", "1-follow-up", lambda t: find(t, "Handle", "start")["body"]["start"].pop("text"))
    wrong("no word about what was played", "1-follow-up", lambda t: t.remove(find(t, "Handle", "played")))
    wrong("a reply after the ending", "2-interruption", lambda t: before(t, "Handle", "part", "end"))
    wrong("an answer that nobody asked for", "4a-coffee-pin", lambda t: t.remove(find(t, "Handle", "question")))
    wrong("a question with no answer", "4a-coffee-pin", lambda t: t.remove(find(t, "Handle", "answer")))
    wrong("an item that nobody asked for", "4c-coffee-checks-off", lambda t: t.remove(find(t, "Handle", "need")))
    wrong("playback with no end", "3-announcement", lambda t: find(t, "Speak", "end")["body"].pop("end"))
    wrong("a chunk that is too large", "1-follow-up", lambda t: find(t, "Listen", "audio")["body"]["audio"].update(data=base64.b64encode(bytes(1025)).decode()))
    wrong("an item name with no owner", "4c-coffee-checks-off", lambda t: find(t, "Handle", "need")["body"]["need"].update(name="approval"))
    wrong("a misspelled field", "3-announcement", lambda t: t[0]["body"].update(urgnt=True))
    wrong("an unspecified ending", "1-follow-up", lambda t: find(t, "Handle", "end")["body"].update(end="unspecified"))
    wrong("a message with no kind", "1-follow-up", lambda t: find(t, "Listen", "audio").update(body={}))
    print(f"examples: {len(talks)} conversations, and {count} wrong versions refused")


def second_primary(lines):
    first = next(x for x in lines if x["call"] == "Listen" and x["body"].get("assigned", {}).get("part") == "primary")
    other = next(x for x in lines if x["call"] == "Listen" and x["body"].get("assigned", {}).get("part") == "released")
    other["body"]["assigned"] = copy.deepcopy(first["body"]["assigned"])


def newer():
    """A receiver must accept messages with something added by a later version (G9, G10)."""
    unknown = lambda n: bytes([n << 3 & 0x7F | 2 | (0x80 if n > 15 else 0)] + ([n >> 4] if n > 15 else []) + [1]) + b"x"
    count = 0

    def ok(what, m):
        nonlocal count
        count += 1
        try:
            protovalidate.validate(type(m).FromString(m.SerializeToString()))
        except protovalidate.ValidationError as e:
            PROBLEMS.append(f"newer: refused {what}: {e}")

    sound = common.AudioFormat(codec=common.CODEC_OPUS, sample_rate=16000)
    start = satellite.ListenStart(listen=1, started_by=satellite.STARTED_BY_BUTTON, format=sound)
    ok("a new plain field", satellite.ListenUp(start=satellite.ListenStart.FromString(start.SerializeToString() + unknown(100))))
    ok("a new way to start listening", satellite.ListenStart(listen=1, started_by=99, format=sound))
    ok("a new audio format", common.AudioFormat(codec=99, sample_rate=16000))
    ok("a new ending", handler.HandleOut(end=99))
    # Every message with kinds, and every enum field, and not only the ones above.
    for d in MESSAGES.values():
        cls = message_factory.GetMessageClass(d)
        if any(not o.name.startswith("_") for o in d.oneofs):
            ok(f"a new kind in {d.name}", cls.FromString(unknown(100)))
        for f in d.fields:
            if f.type == f.TYPE_ENUM:
                m = cls()
                getattr(m, f.name).append(99) if f.is_repeated else setattr(m, f.name, 99)
                try:
                    protovalidate.validate(m)
                except protovalidate.ValidationError as e:
                    if any(v.proto.field.elements and v.proto.field.elements[0].field_name == f.name for v in e.violations):
                        PROBLEMS.append(f"newer: {d.name}.{f.name} refuses a new value")
                count += 1
    print(f"newer: {count} additions accepted")


def comments():
    """Every enum says what to do with an unknown value (G10)."""
    fds = descriptor_pb2.FileDescriptorSet.FromString((ROOT / "gen/vap.binpb").read_bytes())
    count = 0
    for f in fds.file:
        if not f.name.startswith(("vap/", "calls/")):
            continue
        notes = {tuple(x.path): x.leading_comments for x in f.source_code_info.location}
        for i, e in enumerate(f.enum_type):
            count += 1
            if "Unknown" not in notes.get((5, i), ""):
                PROBLEMS.append(f"{e.name} does not say what to do with an unknown value")
    print(f"comments: {count} enums say what to do with an unknown value")


# Words in code marks that are not names from the contract.
OTHER = {"UNIMPLEMENTED", "CANCELLED", "INVALID_ARGUMENT", "UNAUTHENTICATED", "PERMISSION_DENIED", "NOT_FOUND"}


def documents():
    docs = [p for p in ROOT.rglob("*.MD") if "gen" not in p.parts]
    fields = {f.name for d in MESSAGES.values() for f in d.fields}
    known = {*MESSAGES, *ENUMS, *METHODS, *fields, *OTHER}
    known |= {v.name for e in ENUMS.values() for v in e.values} | {s for f in FILES for s in f.services_by_name}
    names = 0
    for p in docs:
        text = p.read_text()
        for x in re.findall(r"(?<!`)`([^`\n]+)`(?!`)", text):
            if m := re.fullmatch(r"([A-Z][A-Za-z]+)\.([A-Za-z_]+)", x):
                names += 1
                owner = MESSAGES.get(m[1])
                service = next((f.services_by_name[m[1]] for f in FILES if m[1] in f.services_by_name), None)
                if not (owner and m[2] in owner.fields_by_name) and not (service and m[2] in service.methods_by_name):
                    PROBLEMS.append(f"{p.name}: `{x}` is not in the contract")
            elif re.fullmatch(r"[A-Z][a-z]+([A-Z][a-z]+)*|[A-Z]+(_[A-Z]+)+|[a-z]+(_[a-z]+)+", x):
                names += 1
                if x not in known:
                    PROBLEMS.append(f"{p.name}: `{x}` is not in the contract")
        for link in re.findall(r"\]\(([^)]+)\)", text) + re.findall(r"^\[[^\]]+\]: (\S+)", text, re.M):
            if link.startswith("http"):
                continue
            path, _, anchor = link.partition("#")
            target = (p.parent / path).resolve() if path else p
            if not target.exists():
                PROBLEMS.append(f"{p.name}: broken link {link}")
            elif anchor and anchor not in {re.sub(r"[^a-z0-9 -]", "", h.lower()).replace(" ", "-") for h in re.findall(r"^#+ (.+)$", target.read_text(), re.M)}:
                PROBLEMS.append(f"{p.name}: broken link {link}")
    rules, prefixes = {}, {}
    for p in docs:
        for r in re.findall(r"^- \*\*([A-Z]\d+)\.\*\*", p.read_text(), re.M):
            if r in rules:
                PROBLEMS.append(f"{r} is in {rules[r]} and {p.name}")
            rules[r] = p.name
            prefixes.setdefault(r[0], []).append(int(r[1:]))
    for k, v in prefixes.items():
        if v != list(range(1, len(v) + 1)):
            PROBLEMS.append(f"the rules {k} are not numbered in order: {v}")
    for p in docs:
        for r in re.findall(r"\b([ACEGHLPSVX]\d{1,2})\b", re.sub(r"`[^`]*`|https?://\S+", "", p.read_text())):
            if r not in rules:
                PROBLEMS.append(f"{p.name}: there is no rule {r}")
    listed = (ROOT / "CONFORMANCE.MD").read_text()
    for name in (p.stem for p in (ROOT / "examples").glob("*.jsonl")):
        if name not in listed:
            PROBLEMS.append(f"CONFORMANCE.MD does not name the example {name}")
    print(f"documents: {len(docs)} files, {names} names from the contract, {len(rules)} rules")


for part in (examples, newer, comments, documents):
    part()
if PROBLEMS:
    sys.exit("\n".join(["", f"{len(PROBLEMS)} problems:", *PROBLEMS]))
print("Everything is consistent.")
