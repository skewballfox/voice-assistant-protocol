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
from buf.validate import validate_pb2
from google.protobuf import descriptor_pb2, json_format, message_factory

import vap.approval.v1alpha1.approval_pb2 as approval
import calls.v1alpha1.delivery_pb2 as delivery
import vap.connect.v1alpha1.connect_pb2 as connect
import vap.connect.v1alpha1.extensions_pb2 as agreement
import vap.handoff.v1alpha1.handoff_pb2 as handoff
import vap.live.v1alpha1.live_pb2 as live
import vap.v1alpha1.common_pb2 as common
import vap.v1alpha1.extension_pb2 as extension
import vap.v1alpha1.handler_pb2 as handler
import vap.v1alpha1.keywords_pb2 as keywords
import vap.v1alpha1.listen_text_pb2 as listen_text
import vap.v1alpha1.phrases_pb2 as phrases
import vap.v1alpha1.registry_pb2 as registry
import vap.v1alpha1.satellite_pb2 as satellite
import vap.v1alpha1.speech_pb2 as speech
import vap.v1alpha1.text_pb2 as text

FILES = [m.DESCRIPTOR for m in (common, registry, satellite, keywords, text, listen_text, phrases, speech, handler, extension, connect, agreement, approval, handoff, live)]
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
        if call in ("Announce", "AnnounceToAll"):
            s = ins[0]["start"]
            if not any("part" in b for b in ins):
                raise Wrong("an announcement with no content")
            if any("audio" in b.get("part", {}) for b in ins) and "format" not in s:
                raise Wrong("audio without a format (H6)")
        if call == "Handle":
            handle(xs)
    roles, layers = [], []
    for x in lines:
        if x["way"] == "in" and x["call"] == "Describe":
            roles = x["body"].get("roles", [])
        if x["way"] == "in" and x["call"] == "DescribeSatellite":
            layers = [n for n, a in (("keywords", "hasKeywords"), ("text", "showsText")) if x["body"]["satellite"].get(a)]
        role = x["call"].removeprefix("Describe").lower()
        if x["way"] == "in" and x["call"].startswith("Describe") and role not in ("", "extension", *roles, *layers):
            raise Wrong("a role or a layer that was not named before (C14, C17, G33)")
    said = {x["body"]["start"]["id"] for x in lines if x["call"] in ("Announce", "AnnounceToAll") and "start" in x["body"]}
    for x in lines:
        if x["call"] == "Handle" and x["body"].get("start", {}).get("announcement", None) not in (None, *said):
            raise Wrong("a reply to an announcement that was not made (H28)")
    primary, parts = {}, {}
    for x in lines:
        if x["call"] in ("Listen", "ListenText") and "assigned" in x["body"]:
            a = x["body"]["assigned"]
            parts[x["id"]] = a["part"]
            if a["part"] != "primary":
                primary = {k: v for k, v in primary.items() if v != x["id"]}
            if (a["part"] == "released") == ("turn" in a):
                raise Wrong("only a released satellite has no turn")
            if a["part"] == "primary":
                key = json.dumps(a["turn"])
                if primary.setdefault(key, x["id"]) != x["id"]:
                    raise Wrong("two primary satellites for one turn (S8)")
        if x["call"] == "Listen" and "audio" in x["body"] and parts.get(x["id"]) == "supporting" and "sampleIndex" not in x["body"]["audio"]:
            raise Wrong("a supporting satellite must number its samples (S9)")
        if x["call"] in ("Listen", "ListenText") and "stop" in x["body"]:
            primary = {k: v for k, v in primary.items() if v != x["id"]}


    # The base format, numbers that go up, and turns that are sent again.
    for x in lines:
        for part in x["body"].values():
            for formats in part.values() if isinstance(part, dict) and x["call"].startswith("Describe") else ():
                if isinstance(formats, list) and formats and isinstance(formats[0], dict) and "codec" in formats[0]:
                    if any(f["codec"] != "other" for f in formats) and {"codec": "pcm_s16le", "sampleRate": 16000} not in formats:
                        raise Wrong("16 kHz mono PCM is missing (G36)")
    speaks = [x["body"]["start"]["speak"] for x in lines if x["call"] == "Speak" and "start" in x["body"]]
    if speaks != sorted(set(speaks)):
        raise Wrong("the numbers of Speak must go up (S16)")
    for i, x in enumerate(lines):
        if x["call"] == "CancelTurn" and x["way"] == "in":
            calls = {y["id"] for y in lines[:i] if y["body"].get("start", {}).get("listen") == x["body"]["listen"]}
            turns = [y["body"]["assigned"].get("turn") for y in lines[:i] if y["id"] in calls and "assigned" in y["body"]]
            if not calls:
                raise Wrong("a cancelled Listen that never started (S34)")
            asks = lambda ys: {y["id"] for y in ys if y["call"] == "Handle" and "start" in y["body"] and y["body"]["start"]["turn"] in turns}
            if asks(lines[i:]):
                raise Wrong("a request after the person cancelled (S36)")
            ended = {y["id"] for y in lines[:i] if y["call"] == "Handle" and "end" in y["body"]}
            if asks(lines[:i]) - ended - {y["id"] for y in lines[i:] if y["call"] == "Handle" and "cancel" in y["body"]}:
                raise Wrong("the handler was not told that the person cancelled (H42)")
    speech, found, allowed = set(), False, []
    for x in lines:
        if x["call"] == "Describe" and x["way"] == "out":
            allowed = x["body"].get("allowed", [])
        if x["call"] == "Listen" and x["body"].get("start", {}).get("startedBy") == "speech":
            if "listen_on_speech" not in allowed:
                raise Wrong("listening on speech without permission (S37)")
            speech.add(x["id"])
            found = False
        found = found or x["call"] == "Detect" and x["way"] == "out"
        if x["id"] in speech and x["body"].get("assigned", {}).get("part") == "primary" and not found:
            raise Wrong("chosen before a keyword was found (S38)")
        if x["call"] in ("Recognize", "Handle") and speech and not found:
            raise Wrong("the audio was used before a keyword was found (S38)")
    lost = []
    for x in lines:
        if x["call"] == "Handle" and "start" in x["body"]:
            s = x["body"]["start"]
            if s.get("sentBefore", False) != (s["turn"] in lost):
                raise Wrong("sent_before is only for a turn that had no ending (H22)")
            lost += [s["turn"]] if x.get("lost") else []

    private(lines)
    described = [x["body"]["satellite"] for x in lines if x["call"] == "DescribeSatellite" and x["way"] == "in"]
    if described and not any(s.get("plays") or s.get("showsState") for s in described):
        if any(x["body"].get("assigned", {}).get("part") == "primary" for x in lines):
            raise Wrong("a satellite that can only listen, with no partner (S48)")


def private(lines):
    """After a private mark, the rest of the turn is private for everyone who gets it (H43, H45, S40)."""
    marked, secrets, spoken, shown, asking = set(), [], set(), None, False
    for x in lines:
        call, body = x["call"], x["body"]
        if call in ("Handle", "Announce", "AnnounceToAll"):
            part = body.get("part", {})
            if part.get("private"):
                marked.add((call, x["id"]))
            if (call, x["id"]) in marked:
                secrets += [v["text"] for v in (part, body.get("question", {})) if v.get("text")]
                asking = asking or "question" in body
                if "answer" in body:
                    if not body["answer"].get("private"):
                        raise Wrong("an answer in a private turn with no mark (H43)")
                    asking = False
        secret = lambda text: any(s in text for s in secrets)
        if call == "Synthesize" and body.get("start", {}).get("private"):
            spoken.add(x["id"])
        if call == "Synthesize" and x["way"] == "in" and secret(body.get("part", {}).get("text", "")) and x["id"] not in spoken:
            raise Wrong("private text for a synthesizer that was not told (H45)")
        if call == "Speak" and asking and "thenListen" in body.get("start", {}) and not body["start"]["thenListen"].get("private"):
            raise Wrong("a satellite that was not told that the answer is private (H43)")
        if call == "Recognize" and asking and "start" in body and not body["start"].get("private"):
            raise Wrong("a recognizer that was not told that the answer is private (H43)")
        if call == "ShowText" and x["way"] == "in":
            if secret(body.get("text", "")) and not body.get("private"):
                raise Wrong("private text on a screen that was not told (S40)")
            shown = body.get("private", False)
        if call == "EndConversation" and shown:
            raise Wrong("private text stays on the screen (S40)")


def handle(xs):
    if xs[0].get("lost"):
        return
    start = xs[0]["body"]["start"]
    if "text" not in start and "audio" not in start:
        raise Wrong("a request needs text or audio (H1)")
    ended, asked, needs, answered, number, played, quiet, cancelled = None, False, set(), False, 0, False, False, False
    due = start.get("meanings", 0)
    for x in xs[1:]:
        (kind, v), = x["body"].items()
        if (kind == "meaning") != (due > 0) and x["way"] == "in":
            raise Wrong("not the promised number of meanings (H34)")
        due = due - 1 if kind == "meaning" else v.get("meanings", 0) if kind == "answer" else due
        if played:
            raise Wrong("nothing follows what was played (H13)")
        if x["way"] == "out":
            if ended:
                raise Wrong("the handler sent something after its ending (H10)")
            if kind == "end":
                ended = v
                if v == "not_an_answer" and not answered:
                    raise Wrong("there was no answer (H9)")
                if v == "cancelled" and not cancelled:
                    raise Wrong("nobody cancelled it (H40)")
            elif kind == "part":
                if quiet:
                    raise Wrong("a part after the person stopped the reply (H12)")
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
        elif kind == "stopReply":
            quiet = True
        elif kind == "cancel":
            cancelled = True
        elif kind == "played":
            if not ended:
                raise Wrong("played before the ending (H11, H12)")
            played = True
    if not ended:
        raise Wrong("no ending (H10)")
    if due:
        raise Wrong("not the promised number of meanings (H34)")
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
    wrong("a description of a role that it does not have", "0-connecting", lambda t: find(t, "Describe", "roles")["body"].update(roles=["handler"]))
    wrong("a layer that the satellite does not have", "0-connecting", lambda t: find(t, "DescribeSatellite", "satellite")["body"]["satellite"].pop("showsText"))
    wrong("a conversation that is not a UUID", "1-follow-up", lambda t: find(t, "Handle", "start")["body"]["start"]["turn"].update(conversation="AAAA"))
    wrong("an announcement for all satellites that listens", "10-broadcast", lambda t: find(t, "AnnounceToAll", "start")["body"]["start"].update(thenListen=True))
    wrong("an announcement with nothing to say", "3-announcement", lambda t: t.remove(find(t, "Announce", "part")))
    wrong("sound with no format", "10-broadcast", lambda t: find(t, "AnnounceToAll", "start")["body"]["start"].pop("format"))
    wrong("a missing meaning", "12-two-meanings", lambda t: t.remove(find(t, "Handle", "meaning")))
    wrong("a reply to an unknown announcement", "10-broadcast", lambda t: next(x for x in t if "announcement" in x["body"].get("start", {}))["body"]["start"].update(announcement="lunch-1"))
    wrong("a part after the reply was stopped", "2b-interrupted-order", lambda t: before(t, "Handle", "part", "stopReply"))
    wrong("cancelled by nobody", "2b-interrupted-order", lambda t: find(t, "Handle", "end")["body"].update(end="cancelled"))
    wrong("a turn sent again without saying so", "5-lost-handler", lambda t: next(x for x in t if x["body"].get("start", {}).get("sentBefore"))["body"]["start"].pop("sentBefore"))
    wrong("a new turn that claims to be sent before", "1-follow-up", lambda t: find(t, "Handle", "start")["body"]["start"].update(sentBefore=True))
    wrong("a satellite without the base format", "0-connecting", lambda t: find(t, "DescribeSatellite", "satellite")["body"]["satellite"]["sends"].pop())
    wrong("a playback number that does not go up", "13-handoff", lambda t: [x for x in t if x["call"] == "Speak" and "start" in x["body"]][-1]["body"]["start"].update(speak=1))
    wrong("a stop with no number", "2b-interrupted-order", lambda t: find(t, "StopSpeaking", "speak")["body"].pop("speak"))
    wrong("a supporting satellite with no sample index", "14-supporting-satellite", lambda t: next(x for x in t if "sampleIndex" in x["body"].get("audio", {}))["body"]["audio"].pop("sampleIndex"))
    wrong("two primary satellites after a change", "14-supporting-satellite", lambda t: t.remove(next(x for x in t if x["body"].get("assigned", {}).get("part") == "released")))
    wrong("cancelling a Listen that never started", "2d-never-mind", lambda t: find(t, "CancelTurn", "listen")["body"].update(listen=9))
    wrong("a request sent although the person cancelled first", "2e-cancelled-while-thinking", lambda t: t.insert(t.index(find(t, "Handle", "start")), t.pop(t.index(find(t, "CancelTurn", "listen")))))
    wrong("a handler that was not told", "2e-cancelled-while-thinking", lambda t: (t.remove(find(t, "Handle", "cancel")), find(t, "Handle", "end")["body"].update(end="failed")))
    wrong("listening on speech without permission", "15-no-keyword-detection", lambda t: t[1]["body"].pop("allowed"))
    wrong("a satellite chosen with no keyword", "15-no-keyword-detection", lambda t: t.remove(find(t, "Detect", "startMs")))
    wrong("speech recognized before a keyword was found", "15-no-keyword-detection", lambda t: t.insert(t.index(find(t, "Detect", "startMs")), t.pop(t.index(find(t, "Recognize", "start")))))
    for ms in (1999, 10001):
        wrong(f"a wait of {ms} ms for Assigned", "0-connecting", lambda t: find(t, "DescribeSatellite", "maxAssignWaitMs")["body"].update(maxAssignWaitMs=ms))
    wrong("a satellite that can only listen, with no partner", "16-ceiling-microphone", lambda t: [t.remove(x) for x in [x for x in t if x["call"] == "DescribeSatellite"][2:]])
    balance = lambda what, change: wrong(what, "4f-private-balance", change)
    balance("private text for a synthesizer that was not told", lambda t: next(x for x in t if x["call"] == "Synthesize" and "private" in x["body"].get("start", {}))["body"]["start"].pop("private"))
    balance("a later part that is not treated as private", lambda t: [x for x in t if x["call"] == "Synthesize" and "start" in x["body"]][-1]["body"]["start"].pop("private"))
    balance("private text on a screen that was not told", lambda t: next(x for x in t if x["call"] == "ShowText" and "private" in x["body"])["body"].pop("private"))
    balance("private text that stays on the screen", lambda t: t.remove([x for x in t if x["call"] == "ShowText" and x["way"] == "in"][-1]))
    balance("a satellite that does not know that the answer is private", lambda t: find(t, "Speak", "start")["body"]["start"]["thenListen"].pop("private"))
    balance("a recognizer that does not know that the answer is private", lambda t: next(x for x in t if x["call"] == "Recognize" and "private" in x["body"].get("start", {}))["body"]["start"].pop("private"))
    balance("an answer in a private turn with no mark", lambda t: find(t, "Handle", "answer")["body"]["answer"].pop("private"))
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


# The files that every satellite needs, and the largest encoded size of each message in their calls, in bytes. Small devices reserve this much.
# Within a version, a size must not grow (G32). Something new belongs in a layer, with a file of its own (G33).
CORE = [connect, registry, satellite]
CORE_SIZES = {
    "DescribeRequest": 150,
    "DescribeResponse": 96,
    "LeaveRequest": 2,
    "DescribeSatelliteRequest": 461,
    "DescribeSatelliteResponse": 32,
    "ListenUp": 1042,
    "ListenDown": 34,
    "SpeakDown": 1042,
    "SpeakUp": 18,
    "CancelTurnRequest": 6,
    "StopSpeakingRequest": 6,
    "StartListeningRequest": 30,
    "StartListeningResponse": 2,
    "ShowStateRequest": 6,
    "ConnectRequest": 150,
    "ConnectResponse": 222,
    "RequestPairingRequest": 66,
    "RequestPairingResponse": 2,
    "GetPairingResponse": 88,
    "StartPairingRequest": 67,
    "StartPairingResponse": 101,
    # Room for larger kinds of key. A device reserves only what its own kinds need (P9).
    "FinishPairingRequest": 2789,
    "FinishPairingResponse": 2755,
}


def largest(desc):
    """The largest encoded size of a message that follows the limits. Only the largest kind of a oneof counts."""
    varint = lambda n: max(1, (n.bit_length() + 6) // 7)
    total, kinds = 0, {}
    for f in desc.fields:
        rule = f.GetOptions().Extensions[validate_pb2.field]
        n = rule.repeated.max_items if f.is_repeated else 1
        item = rule.repeated.items if f.is_repeated else rule
        if f.type == f.TYPE_MESSAGE:
            size = largest(f.message_type)
        elif f.type == f.TYPE_STRING:
            size = item.string.max_bytes
        elif f.type == f.TYPE_BYTES:
            size = item.bytes.max_len or item.bytes.len
        else:
            size = {f.TYPE_BOOL: 1, f.TYPE_UINT32: 5, f.TYPE_ENUM: 5}[f.type]
        if not n or (f.type in (f.TYPE_STRING, f.TYPE_BYTES) and not size):
            raise Wrong(f"{desc.name}.{f.name} has no limit")
        if f.type in (f.TYPE_MESSAGE, f.TYPE_STRING, f.TYPE_BYTES):
            size += varint(size)
        size = n * (size + varint(f.number << 3))
        if f.containing_oneof:
            kinds[f.containing_oneof.name] = max(size, kinds.get(f.containing_oneof.name, 0))
        else:
            total += size
    return total + sum(kinds.values())


def sizes():
    """The core of a satellite does not grow, and needs no layer (G32, G33)."""
    names = {m.DESCRIPTOR.name for m in (*CORE, common, delivery)}
    for f in (m.DESCRIPTOR for m in (*CORE, common)):
        for d in f.dependencies:
            if d.name not in names and not d.name.startswith("buf/"):
                PROBLEMS.append(f"sizes: {f.name} is in the core, and needs {d.name}")
    found = {}
    for f in FILES:
        for d in (d for s in f.services_by_name.values() for m in s.methods for d in (m.input_type, m.output_type)):
            try:
                n = largest(d)
            except Wrong as e:
                PROBLEMS.append(f"sizes: {e}")
                continue
            if n and f in [m.DESCRIPTOR for m in CORE]:
                found[d.name] = n
    for name, n in found.items():
        if name not in CORE_SIZES:
            PROBLEMS.append(f"sizes: {name} is new in the core, with {n} bytes")
        elif n > CORE_SIZES[name]:
            PROBLEMS.append(f"sizes: {name} grew from {CORE_SIZES[name]} to {n} bytes")
    print(f"sizes: {len(found)} core messages of a satellite with content, the largest has {max(found.values())} bytes")


# Words in code marks that are not names from the contract.
OTHER = {"UNIMPLEMENTED", "CANCELLED", "INVALID_ARGUMENT", "UNAUTHENTICATED", "PERMISSION_DENIED", "NOT_FOUND", "UNAVAILABLE", "DEADLINE_EXCEEDED", "RESOURCE_EXHAUSTED", "SOCK_SEQPACKET"}


def documents():
    docs = [*(ROOT.parent / "research").glob("*.md")] + [p for p in ROOT.rglob("*.md") if not {"gen", "tools"} & set(p.relative_to(ROOT).parts)]
    fields = {f.name for d in MESSAGES.values() for f in d.fields}
    known = {*MESSAGES, *ENUMS, *METHODS, *fields, *OTHER}
    known |= {v.name for e in ENUMS.values() for v in e.values} | {s for f in FILES for s in f.services_by_name}
    names = 0
    for p in docs:
        text = p.read_text()
        # The research also names things from other projects.
        for x in re.findall(r"(?<!`)`([^`\n]+)`(?!`)", text) if ROOT in p.parents else ():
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
        for r in re.findall(r"\b([ACEGHLPSTVX]\d{1,2})\b", re.sub(r"`[^`]*`|https?://\S+", "", p.read_text())):
            if r not in rules:
                PROBLEMS.append(f"{p.name}: there is no rule {r}")
    listed = (ROOT / "CONFORMANCE.md").read_text()
    for name in (p.stem for p in (ROOT / "examples").glob("*.jsonl")):
        if name not in listed:
            PROBLEMS.append(f"CONFORMANCE.md does not name the example {name}")
    print(f"documents: {len(docs)} files, {names} names from the contract, {len(rules)} rules")


for part in (examples, newer, comments, sizes, documents):
    part()
if PROBLEMS:
    sys.exit("\n".join(["", f"{len(PROBLEMS)} problems:", *PROBLEMS]))
print("Everything is consistent.")
