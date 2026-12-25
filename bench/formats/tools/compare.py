"""Compares the two contracts. Each part writes ../results/<part>.json. `report.py` turns them into tables."""

import base64
import copy
import json
import re
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import cbor2
import yaml

ROOT = Path(__file__).resolve().parent.parent
WORK, RESULTS = ROOT / "work", ROOT / "results"
sys.path.insert(0, str(ROOT / "gen/python"))
PROTO, ASYNC = ROOT / "protobuf/vap/v1alpha1/vap.proto", ROOT / "asyncapi/vap.yaml"


def save(part, data):
    RESULTS.mkdir(exist_ok=True)
    (RESULTS / f"{part}.json").write_text(json.dumps(data, indent=1, ensure_ascii=False) + "\n")


def run(*cmd, cwd=ROOT):
    return subprocess.run([str(c) for c in cmd], cwd=cwd, capture_output=True, text=True)


# The two contracts, loaded


class Proto:
    def __init__(self):
        import protovalidate
        from google.protobuf import json_format
        from vap.v1alpha1 import vap_pb2

        self.pb, self.json, self.check = vap_pb2, json_format, protovalidate.validate
        self.methods = {m.name: m for s in vap_pb2.DESCRIPTOR.services_by_name.values() for m in s.methods}

    def enums(self, value, field):
        """`wake_word` in the examples is STARTED_BY_WAKE_WORD in protobuf."""
        if field.type == field.TYPE_ENUM:
            return re.sub(r"(?<!^)(?=[A-Z])", "_", field.enum_type.name).upper() + "_" + value.upper()
        return self.names(value, field.message_type) if field.type == field.TYPE_MESSAGE else value

    def names(self, body, desc):
        out = {}
        for k, v in body.items():
            f = desc.fields_by_camelcase_name.get(k)
            if f is None:
                out[k] = v
            else:
                out[k] = [self.enums(x, f) for x in v] if isinstance(v, list) else self.enums(v, f) if isinstance(v, (dict, str)) else v
        return out

    def message(self, name, body):
        """Parses and checks a message. Raises if it is wrong."""
        m = getattr(self.pb, name)()
        self.json.ParseDict(self.names(body, m.DESCRIPTOR), m, ignore_unknown_fields=True)
        self.check(m)
        return m


class Async:
    def __init__(self):
        self.doc = yaml.safe_load(ASYNC.read_text())
        self.schemas = self.doc["components"]["schemas"]

    def message(self, name, body):
        from jsonschema import Draft7Validator

        Draft7Validator({"$ref": f"#/components/schemas/{name}", "components": self.doc["components"]}).validate(body)

    def raw(self, name, body):
        """The same message with real bytes, for CBOR."""
        s = self.schemas[name] if isinstance(name, str) else name
        while "$ref" in s:
            s = self.schemas[s["$ref"].split("/")[-1]]
        if isinstance(body, dict):
            return {k: self.raw(s["properties"][k], v) for k, v in body.items()}
        if isinstance(body, list):
            return [self.raw(s["items"], v) for v in body]
        return base64.b64decode(body) if s.get("contentEncoding") == "base64" else body


def names(method, way):
    return (method.input_type if way == "in" else method.output_type).name


def lines(path):
    return [json.loads(x) for x in path.read_text().splitlines()]


# Parts


def fields():
    """The two contracts must describe the same fields. Otherwise the comparison is not fair."""
    p, a, problems, count = Proto(), Async(), [], 0
    for name, d in p.pb.DESCRIPTOR.message_types_by_name.items():
        theirs = set(a.schemas.get(name, {}).get("properties", {}))
        ours = {f.camelcase_name for f in d.fields}
        count += len(ours)
        if ours != theirs:
            problems.append(f"{name}: {sorted(ours ^ theirs)}")
    for name, e in p.pb.DESCRIPTOR.enum_types_by_name.items():
        prefix = re.sub(r"(?<!^)(?=[A-Z])", "_", name).upper() + "_"
        ours = {v.name.removeprefix(prefix).lower() for v in e.values if v.number}
        if ours != set(a.schemas.get(name, {}).get("enum", [])):
            problems.append(f"{name}: values differ")
    if problems:
        sys.exit("the contracts differ:\n" + "\n".join(problems))
    ops = a.doc["operations"].values()
    linked = {o["channel"]["$ref"] for o in ops if "reply" in o}
    size = lambda f: {"lines": len([x for x in f.read_text().splitlines() if x.strip() and not re.match(r"\s*(//|#)", x)]), "bytes": len(f.read_bytes())}
    save("contracts", {
        "messages": len(p.pb.DESCRIPTOR.message_types_by_name), "fields": count, "calls": len(p.methods),
        "calls whose two directions are tied together by the contract": {"protobuf": len(p.methods), "asyncapi": len(linked)},
        "contract size": {"protobuf": size(PROTO), "asyncapi": size(ASYNC)},
        "programs that one document describes": {"protobuf": "all", "asyncapi": "one"},
    })


def sizes():
    """Every message of every conversation must be valid in both formats, and survive encoding."""
    p, a = Proto(), Async()
    out, by_kind, all_messages = {}, {}, []
    for path in sorted((ROOT / "conversations").glob("*.jsonl")):
        total = {k: {"protobuf": 0, "cbor": 0, "json": 0, "messages": 0} for k in ("control", "audio")}
        for x in lines(path):
            name, body = names(p.methods[x["call"]], x["way"]), x["body"]
            m = p.message(name, body)
            a.message(name, body)
            wire, cbor, js = m.SerializeToString(), cbor2.dumps(a.raw(name, body)), json.dumps(body, separators=(",", ":"), ensure_ascii=False).encode()
            assert type(m).FromString(wire) == m and cbor2.loads(cbor) == a.raw(name, body)
            b64 = lambda b: base64.b64encode(b).decode()
            all_messages.append({"Name": name, "Body": body, "Proto": b64(wire), "Cbor": b64(cbor)})
            n, kind = x.get("times", 1), "audio" if "audio" in body and "data" in body["audio"] else "control"
            for k, v in (("protobuf", wire), ("cbor", cbor), ("json", js)):
                total[kind][k] += n * len(v)
            total[kind]["messages"] += n
            inner = next(iter(body), "")
            label = name + ("." + inner if m.DESCRIPTOR.oneofs and m.DESCRIPTOR.oneofs[0].name == "kind" else "")
            by_kind.setdefault(label, {"protobuf": len(wire), "cbor": len(cbor), "json": len(js)})
        out[path.stem] = total
    # The other languages read these.
    WORK.mkdir(exist_ok=True)
    (WORK / "messages.jsonl").write_text("".join(json.dumps(x) + "\n" for x in all_messages))
    save("sizes", {"conversations": out, "first of each message": dict(sorted(by_kind.items()))})


TURN = {"conversation": "c1", "number": 1}
OPUS = {"codec": "opus", "sampleRate": 16000}
START = {"turn": TURN, "text": "hi", "language": "en", "satellite": "a"}
BAD = [
    # (what is wrong, message, body, should be accepted)
    ("A correct message", "HandleIn", {"start": START}, True),
    ("Two kinds in one message", "HandleOut", {"end": "done", "part": {"number": 1, "text": "x"}}, False),
    ("No kind at all", "HandleOut", {}, False),
    ("Text and audio input together", "HandleIn", {"start": START | {"audio": OPUS}}, False),
    ("No turn", "HandleIn", {"start": {k: v for k, v in START.items() if k != "turn"}}, False),
    ("Turn number 0", "HandleIn", {"start": START | {"turn": {"conversation": "c1", "number": 0}}}, False),
    ("Unknown outcome", "HandleOut", {"end": "exploded"}, False),
    ("Text that is too long", "HandleOut", {"question": {"text": "x" * 513}}, False),
    ("1,025 bytes of audio", "ListenUp", {"audio": {"data": base64.b64encode(bytes(1025)).decode()}}, False),
    ("Audio that is not base64", "ListenUp", {"audio": {"data": "!!!!"}}, False),
    ("A number where text should be", "HandleOut", {"question": {"text": 5}}, False),
    ("Sample rate of 1 Hz", "SpeakDown", {"start": {"turn": TURN, "format": {"codec": "opus", "sampleRate": 1}}}, False),
    ("Data name without an owner", "HandleIn", {"start": START | {"context": [{"name": "room", "attachedBy": "a"}]}}, False),
    ("A primary satellite with no turn", "ListenDown", {"assigned": {"part": "primary"}}, False),
    ("A released satellite with a turn", "ListenDown", {"assigned": {"part": "released", "turn": TURN}}, False),
    ("A field from a newer version", "HandleIn", {"start": START | {"mood": "calm"}}, True),
]


def messages():
    p, a = Proto(), Async()
    rows = []
    for what, name, body, good in BAD:
        row = {"case": what, "should be": "accepted" if good else "refused"}
        for k, c in (("protobuf", p), ("asyncapi", a)):
            try:
                c.message(name, copy.deepcopy(body))
                got = True
            except Exception as e:  # noqa: BLE001: each library has its own errors
                got = False
                row[k + " says"] = str(e).splitlines()[0][:160]
            row[k] = got == good
        rows.append(row)
    save("messages", rows)


# (mistake, protobuf edit, asyncapi edit). None means that the mistake cannot be made in that format.
MISTAKES = [
    ("A field with a type that does not exist", ("  Turn turn = 2;", "  Trun turn = 2;"), ("        part: {$ref: '#/components/schemas/Part'}\n        turn: {$ref: '#/components/schemas/Turn'}", "        part: {$ref: '#/components/schemas/Part'}\n        turn: {$ref: '#/components/schemas/Trun'}")),
    ("A call with a message that does not exist", ("rpc Announce(AnnounceRequest)", "rpc Announce(AnnounceRequst)"), ("in: {$ref: '#/components/messages/AnnounceRequest'}", "in: {$ref: '#/components/messages/AnnounceRequst'}")),
    ("A misspelled limit", ("string.max_len = 32", "string.max_length = 32"), ("wakeWord: {type: string, maxLength: 32}", "wakeWord: {type: string, maxLenght: 32}")),
    ("A misspelled basic type", ("bool urgent", "boolen urgent"), ("urgent: {type: boolean}", "urgent: {type: boolen}")),
    ("A text limit on a number", ("[(buf.validate.field).uint32.lte = 1000]", "[(buf.validate.field).string.max_len = 1000]"), ("sureness: {type: integer, minimum: 0, maximum: 1000}", "sureness: {type: integer, maxLength: 1000}")),
    ("A smallest length above the largest", ("description = 1 [(buf.validate.field).string = {min_len: 1,", "description = 1 [(buf.validate.field).string = {min_len: 999,"), ("description: {type: string, minLength: 1,", "description: {type: string, minLength: 999,")),
    ("Two fields with the same name", ("  bool final = 2;", "  bool text = 2;"), ("        final: {type: boolean}", "        text: {type: boolean}")),
    ("Two fields with the same number", ("  bool final = 2;", "  bool final = 1;"), None),
    ("Two calls with the same name", ("rpc ShowState(", "rpc Speak("), ("  ShowState:\n    address: ShowState", "  Speak:\n    address: ShowState")),
    ("A misspelled direction", ("rpc Announce(AnnounceRequest) returns", "rpc Announce(AnnounceRequest) retruns"), ("  announce:\n    action: receive", "  announce:\n    action: recieve")),
    ("A required field that does not exist", None, ("required: [turn, format]", "required: [turn, fromat]")),
    ("A condition on a field that does not exist", ("has(this.turn)", "has(this.trun)"), ("if: {properties: {part:", "if: {properties: {prat:")),
]

# (change, protobuf edit, asyncapi edit, breaks old programs)
CHANGES = [
    ("Remove a field", ("  bool speech_ended = 3;\n", ""), ("        speechEnded: {type: boolean}\n", ""), True),
    ("Rename a field", ("bool speech_ended = 3", "bool ended = 3"), ("speechEnded: {type: boolean}", "ended: {type: boolean}"), True),
    ("Change a field's type", ("bool speech_ended = 3", "string speech_ended = 3"), ("speechEnded: {type: boolean}", "speechEnded: {type: string}"), True),
    ("Remove an enum value", ("  STATE_FAILED = 5;\n", ""), ("speaking, done, failed]", "speaking, done]"), True),
    ("Remove a call", ("  rpc ShowState(ShowStateRequest) returns (ShowStateResponse);\n", ""), None, True),
    ("Reverse or change a call's direction", ("rpc Announce(AnnounceRequest) returns (AnnounceResponse)", "rpc Announce(AnnounceRequest) returns (stream AnnounceResponse)"), ("  announce:\n    action: receive", "  announce:\n    action: send"), True),
    ("Make a limit stricter", ("text = 1 [(buf.validate.field).string.max_len = 512]", "text = 1 [(buf.validate.field).string.max_len = 5]"), ("text: {type: string, maxLength: 512}", "text: {type: string, maxLength: 5}"), True),
    ("Add an optional field", ("  bool speech_ended = 3;", "  bool speech_ended = 3;\n  uint32 sureness = 4;"), ("        speechEnded: {type: boolean}", "        speechEnded: {type: boolean}\n        sureness: {type: integer}"), False),
    ("Add an enum value", ("  STATE_FAILED = 5;", "  STATE_FAILED = 5;\n  STATE_WAITING = 6;"), ("speaking, done, failed]", "speaking, done, failed, waiting]"), False),
]


def newer():
    """Does today's contract accept a message from a newer version, with something added that it does not know?"""
    from protovalidate import ValidationError

    p = Proto()
    pb = p.pb
    sound = pb.AudioFormat(codec=pb.CODEC_OPUS, sample_rate=16000)
    start = lambda by, extra=b"": pb.ListenStart.FromString(pb.ListenStart(started_by=by, format=sound).SerializeToString() + extra)
    # A field that this version does not know: its number, its type (2: bytes), its length and one byte.
    unknown = lambda number: bytes([number << 3 | 2, 1]) + b"x"
    cases = [
        ("Nothing new", pb.ListenUp(start=start(pb.STARTED_BY_BUTTON))),
        ("A new plain field", pb.ListenUp(start=start(pb.STARTED_BY_BUTTON, unknown(15)))),
        ("A new enum value: a way to start listening", pb.ListenUp(start=start(9))),
        ("A new enum value: an audio format", pb.AudioFormat(codec=9, sample_rate=16000)),
        ("A new enum value: how a handler ends", pb.HandleOut(end=9)),
        ("A new kind of message from a satellite", pb.ListenUp.FromString(unknown(9))),
        ("A new kind of message from a handler", pb.HandleOut.FromString(unknown(9))),
    ]
    rows = []
    for what, message in cases:
        # Reading always works. Only the limits can refuse these messages.
        message = type(message).FromString(message.SerializeToString())
        try:
            p.check(message)
            rows.append({"case": what, "accepted": True})
        except ValidationError as e:
            rows.append({"case": what, "accepted": False, "says": [v.proto.message for v in e.violations]})
    if not rows[0]["accepted"]:
        sys.exit(f"a correct message was refused: {rows[0]}")
    save("newer", rows)


def edited(text, edit):
    old, new = edit
    assert text.count(old) == 1, (text.count(old), old)
    return text.replace(old, new)


def protobuf_payloads(proto):
    """The third candidate: AsyncAPI for the calls, with protobuf inside it for the messages.

    AsyncAPI needs each message's protobuf text to be complete, so shared types are repeated.
    The parser has no copy of protovalidate, so the limits are left out.
    """
    text = re.sub(r"\s*//.*", "", proto)
    text = re.sub(r"\s*option \(buf\.validate\.(message|oneof)\)(\.required = true| ?\.cel = \{.*?\n  \});", "", text, flags=re.S)
    text = re.sub(r" \[\(buf\.validate.*?\];", ";", text)
    blocks = {m[2]: m[0] for m in re.finditer(r"^(message|enum) (\w+) \{(?:\}|.*?^\})", text, re.S | re.M)}

    def closure(name, seen):
        if name in blocks and name not in seen:
            seen.append(name)
            for w in re.findall(r"\b[A-Z]\w+\b", blocks[name]):
                closure(w, seen)
        return seen

    doc = yaml.safe_load(ASYNC.read_text())
    for name, m in doc["components"]["messages"].items():
        body = "\n".join(blocks[n] for n in closure(name, []))
        m["payload"] = {"schemaFormat": "application/vnd.google.protobuf;version=3", "schema": 'syntax = "proto3";\n' + body}
    del doc["components"]["schemas"]
    return doc


def mistakes():
    proto, asy = PROTO.read_text(), ASYNC.read_text()
    work = WORK / "mistakes"
    shutil.rmtree(work, ignore_errors=True)
    buf = ROOT / "node_modules/.bin/buf"

    def module(name, text):
        d = work / name
        shutil.copytree(ROOT / "protobuf", d)
        (d / "vap/v1alpha1/vap.proto").write_text(text)
        return d

    def protobuf(job):
        """The first complaint of the compiler or the linter, or of the check for breaking changes."""
        name, text, against = job
        d = module(name, text)
        r = run(buf, "breaking", "--against", ROOT / "protobuf", cwd=d) if against else run(buf, "lint", cwd=d)
        return (r.stdout + r.stderr).strip().splitlines()[:1]

    def docs(prefix, texts):
        out = []
        for i, t in enumerate(texts):
            f = work / f"{prefix}{i}.yaml"
            f.write_text(t)
            out.append(f)
        return out

    work.mkdir(parents=True)
    with ThreadPoolExecutor(3) as pool:
        # First the correct contracts: a check that complains about everything proves nothing.
        base = list(pool.map(protobuf, [("ok", proto, False), ("same", proto, True)]))
        lint = list(pool.map(protobuf, [(f"m{i}", edited(proto, m[1]), False) for i, m in enumerate(MISTAKES) if m[1]]))
        broke = list(pool.map(protobuf, [(f"c{i}", edited(proto, c[1]), True) for i, c in enumerate(CHANGES)]))
    mixed_ok = work / "mixed.yaml"
    mixed_ok.write_text(yaml.safe_dump(protobuf_payloads(proto), sort_keys=False))
    wrong = docs("m", [edited(asy, m[2]) for m in MISTAKES if m[2]])
    # In the mixed form, only mistakes in messages are repeated. Limits do not exist there.
    mixed_ids = [i for i, m in enumerate(MISTAKES) if m[1] and m[0] in ("A field with a type that does not exist", "A misspelled basic type", "Two fields with the same name", "Two fields with the same number")]
    mixed = docs("x", [yaml.safe_dump(protobuf_payloads(edited(proto, MISTAKES[i][1])), sort_keys=False) for i in mixed_ids])
    checked = run("node", "tools/check.mjs", ASYNC, mixed_ok, *wrong, *mixed)
    said = [json.loads(x)["errors"] for x in checked.stdout.splitlines()]
    assert len(said) == 2 + len(wrong) + len(mixed), checked.stderr
    if any(base) or said[0]:
        sys.exit(f"a correct contract was refused: {base} {said[0]}")

    # "Remove a call" needs three edits in AsyncAPI, because a call is written in several places.
    def without_call(t):
        d = yaml.safe_load(t)
        del d["channels"]["ShowState"], d["operations"]["showState"]
        return yaml.safe_dump(d, sort_keys=False)

    new = docs("c", [edited(asy, c[2]) if c[2] else without_call(asy) for c in CHANGES])
    r = run("node", "tools/diff.mjs", ASYNC, ASYNC, *new)
    diffs = [json.loads(x) for x in r.stdout.splitlines()]
    assert len(diffs) == 1 + len(new), r.stderr
    assert not diffs[0]["breaking"]

    lint, wrong_said, mixed_said = iter(lint), iter(said[2 : 2 + len(wrong)]), dict(zip(mixed_ids, said[2 + len(wrong) :]))
    rows = []
    for i, (what, pe, ae) in enumerate(MISTAKES):
        row = {"case": what}
        for k, e, src in (("protobuf", pe, lint), ("asyncapi", ae, wrong_said)):
            row[k] = "cannot happen" if e is None else bool(says := next(src))
            if e and says:
                row[k + " says"] = says[0][:200]
        if i in mixed_said:
            row["asyncapi+protobuf"] = bool(mixed_said[i])
        rows.append(row)
    changes = []
    for (what, _, _, breaks), p, a in zip(CHANGES, broke, diffs[1:]):
        changes.append({"case": what, "breaks": breaks, "protobuf": bool(p) == breaks, "asyncapi": bool(a["breaking"]) == breaks, "protobuf says": p, "asyncapi says": a})
    save("mistakes", {"contract mistakes": rows, "changes": changes, "correct asyncapi+protobuf accepted": not said[1], "asyncapi+protobuf says": said[1][:3],
                      "asyncapi+protobuf bytes": len(mixed_ok.read_bytes())})


def generated():
    """Does the generated code keep every message? And how much of a call does it cover?"""
    out = {}
    for variant in ("modelina", "loose"):
        shutil.rmtree(ROOT / "go/gen/vapasync")
        shutil.copytree(ROOT / f"gen/{variant}/go", ROOT / "go/gen/vapasync")
        r = run("go", "run", "./check", WORK / "messages.jsonl", cwd=ROOT / "go")
        if r.returncode:
            sys.exit(r.stderr)
        out[f"go {variant}"] = json.loads(r.stdout)

        # Python: a separate process, because both variants use the same package name.
        package = WORK / f"python-{variant}"
        shutil.rmtree(package, ignore_errors=True)
        shutil.copytree(ROOT / f"gen/{variant}/python", package / "asyncapimodels")
        (package / "asyncapimodels/__init__.py").write_text("")
        r = run(sys.executable, "tools/pydantic_check.py", package, WORK / "messages.jsonl")
        out[f"python {variant}"] = json.loads(r.stdout) if r.returncode == 0 else {"error": r.stderr.strip().splitlines()[-1]}

        # Rust: does it compile, with and without the standard library?
        crate = WORK / f"rust-{variant}"
        shutil.rmtree(crate / "src", ignore_errors=True)
        (crate / "src").mkdir(parents=True)
        files = sorted((ROOT / f"gen/{variant}/rust").glob("*.rs"))
        code = "use serde::{Deserialize, Serialize};\n" + "\n".join(f.read_text() for f in files)
        (crate / "Cargo.toml").write_text('[package]\nname = "modelina"\nversion = "0.0.0"\nedition = "2021"\n[dependencies]\n'
                                          'serde = { version = "1", default-features = false, features = ["derive"] }\nserde_json = "1"\n[workspace]\n')
        for std in (True, False):
            (crate / "src/lib.rs").write_text(("" if std else "#![no_std]\n") + code)
            r = run("cargo", "check", "-q", "-j4", cwd=crate)
            errors = re.findall(r"^error(?:\[\w+\])?: .*", r.stderr, re.M)
            out[f"rust {variant}, {'with' if std else 'without'} std"] = {"compiles": r.returncode == 0, "errors": len(errors), "first": errors[:2]}
    count = lambda f: len([x for x in f.read_text().splitlines() if x.strip()])
    out["lines"] = {
        "go/protoc-gen-go-call": count(ROOT / "go/protoc-gen-go-call/main.go"), "device/methods.rs": count(ROOT / "device/methods.rs"), "go/call/call.go": count(ROOT / "go/call/call.go"),
        "generated call code": count(ROOT / "go/gen/vap/vap.call.go"),
        "generated protobuf types, Go": count(ROOT / "go/gen/vap/vap.pb.go"),
        "generated asyncapi types, Go": sum(map(count, (ROOT / "gen/modelina/go").glob("*.go"))),
        "satellite types written by hand, Rust": count_named(),
    }
    # The small tools must also work for a contract that has nothing to do with voice.
    r = run("go", "vet", "./gen/library", cwd=ROOT / "go")
    out["unrelated contract compiles, Go"] = r.returncode == 0
    save("generated", out)


def count_named():
    text = (ROOT / "device/src/lib.rs").read_text()
    body = text[text.index("pub mod named") : text.index('#[cfg(feature = "json")]\n    pub mod json')]
    return len([x for x in body.splitlines() if x.strip()])


def overhead():
    """A whole packet with 20 ms of audio (60 bytes) in each format, over CoAP with OSCORE."""
    first = json.loads((RESULTS / "sizes.json").read_text())["first of each message"]["ListenUp.audio"]
    sizes_ = {"audio alone": 60} | first
    r = run("cargo", "run", "-q", "--release", "--example", "overhead", *sizes_.values(), cwd=ROOT.parent / "core")
    if r.returncode:
        sys.exit(r.stderr)
    save("overhead", {k: {"message": n, "packet": int(p)} for (k, n), p in zip(sizes_.items(), r.stdout.split())})


def device():
    """Builds a satellite's messages for small processors, and reads the sizes from the files. Nothing is run."""
    import os

    targets = os.environ.get("TARGETS", "thumbv7em-none-eabihf").split()
    env = os.environ | {"RUSTFLAGS": "-C link-arg=--gc-sections", "CARGO_BUILD_JOBS": "4"}
    out = {}
    for target in targets:
        rows = {}
        for feature in ("", "protobuf", "cbor", "json", "oscore"):
            r = subprocess.run(["cargo", "build", "-q", "--release", "--locked", "--bin", "satellite", "--target", target, "--features", feature],
                               cwd=ROOT / "device", capture_output=True, text=True, env=env)
            if r.returncode:
                sys.exit(r.stderr)
            sections, symbols = elf((ROOT / f"device/target/{target}/release/satellite").read_bytes())
            types = {k: v for k, v in symbols.items() if k.startswith("SIZE_")}
            flash = sum(v for k, v in sections.items() if k.startswith((".text", ".rodata", ".srodata"))) - sum(types.values())
            rows[feature or "none"] = {"flash": flash, "types": types}
        for v in rows.values():
            v["added flash"] = v["flash"] - rows["none"]["flash"]
        out[target] = rows
    save("device", {"rustc": run("rustc", "--version").stdout.strip(), "targets": out})


def elf(d):
    """The sizes of the sections that are loaded, and of the symbols, in a 32-bit file."""
    import struct

    offset, entry, count, names = *struct.unpack_from("<I", d, 32), *struct.unpack_from("<HHH", d, 46)
    heads = [struct.unpack_from("<10I", d, offset + i * entry) for i in range(count)]
    text = lambda table, at: d[table + at : d.index(b"\0", table + at)].decode()
    sections = {text(heads[names][4], h[0]): h[5] for h in heads if h[2] & 2}
    symbols = {}
    for h in heads:
        if h[1] == 2:
            for at in range(h[4], h[4] + h[5], 16):
                name, _, size = struct.unpack_from("<III", d, at)
                symbols[text(heads[h[6]][4], name)] = size
    return sections, symbols


if __name__ == "__main__":
    parts = {f.__name__: f for f in (fields, sizes, messages, newer, mistakes, generated, overhead, device)}
    for part in sys.argv[1:]:
        parts[part]()
        print("done:", part)
