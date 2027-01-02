"""Writes the example conversations as JSON lines: one message per line, in order.

`id` joins the messages of one call. `way` is `in` for messages from the caller, and `out` for messages to it.
Enum values are short: `keyword` in `startedBy` is STARTED_BY_KEYWORD.
Audio is made up, but has the right size: 20 ms of Opus at 24 kbit/s is 60 bytes. Long stretches are one line with `times`.
"""

import base64
import json
import uuid
from pathlib import Path

HERE = Path(__file__).parent
OPUS = {"codec": "opus", "sampleRate": 16000}
PCM = {"codec": "pcm_s16le", "sampleRate": 16000}  # Everyone must have this one
AUDIO = {"data": base64.b64encode(bytes((i * 167 + 13) % 256 for i in range(60))).decode()}
C = "0192f1c4-5b7e-7c3a-9d10-2f6b8a4e1c5"
HEY, STOP, NEXT = 1, 2, 3  # The keywords of the satellite
# Identities, made from keys: two satellites, in the kitchen and in the hallway, and the coordinator.
A, B, HOME = "5c1e9a0b7d3f2846", "e07b42d9136ac58f", "91d3f6c80a2b7e54"


def packed(message, body):
    """The bytes of a message inside a `bytes` field. The checker encodes it."""
    return {"$message": message, "$body": body}


class Talk:
    def __init__(self, c):
        self.c, self.lines, self.count = base64.b64encode(uuid.UUID(f"{C}{c}").bytes).decode(), [], 0

    def turn(self, n):
        return {"conversation": self.c, "number": n}

    def new(self):
        self.count += 1
        return self.count

    def m(self, call, id, way, body, note="", times=1):
        x = {"call": call, "id": id, "way": way, "body": body}
        self.lines.append(x | ({"times": times} if times > 1 else {}) | ({"note": note} if note else {}))

    def one(self, call, body, reply=None, note=""):
        """A call with one message in each direction."""
        i = self.new()
        self.m(call, i, "in", body, note)
        self.m(call, i, "out", reply or {})

    def state(self, s):
        self.one("ShowState", {"state": s})

    def listen(self, n, text, seconds, by="keyword", private=False, second=False):
        t, i, r = self.turn(n), self.new(), self.new()
        start = {"listen": i, "startedBy": by, "format": OPUS}
        start |= {"keywordId": HEY, "keywordEndMs": 640} if by == "keyword" else {"turn": t}
        self.m("Listen", i, "in", {"start": start})
        if second:
            j = self.new()
            self.m("Listen", j, "in", {"start": start | {"listen": j}}, "a second satellite hears the same person")
        self.m("Listen", i, "out", {"assigned": {"part": "primary", "turn": t}})
        if second:
            self.m("Listen", j, "out", {"assigned": {"part": "released"}}, "the second satellite")
        self.m("Recognize", r, "in", {"start": {"format": OPUS, "language": "en-US"} | ({"private": True} if private else {})})
        k = int(seconds * 50)
        self.m("Listen", i, "in", {"audio": AUDIO}, times=k)
        self.m("Recognize", r, "in", {"audio": AUDIO}, times=k)
        self.m("Recognize", r, "out", {"speech": "ended"})
        self.m("Recognize", r, "out", {"transcript": {"text": text, "final": True}})
        if not private:
            self.one("ShowText", {"turn": t, "text": text, "source": "transcript"})
        self.m("Listen", i, "out", {"stop": {}})

    def ask(self, n, text, **more):
        self.state("thinking")
        h = self.new()
        start = {"turn": self.turn(n), "text": text, "language": "en-US", "satellite": A, "timeLimitMs": 30000}
        self.m("Handle", h, "in", {"start": start | more})
        return h

    def say(self, n, texts, seconds, end="complete", played=None, then=None, keyword=None, private=False):
        s, p = self.new(), self.new()
        self.m("Synthesize", s, "in", {"start": {"format": OPUS, "language": "en-US", "voice": "amy"} | ({"private": True} if private else {})})
        for k, t in enumerate(texts, 1):
            self.m("Synthesize", s, "in", {"part": {"number": k, "text": t}})
        self.m("Speak", p, "in", {"start": {"turn": self.turn(n), "format": OPUS, "speak": p} | ({"thenListen": then} if then else {})})
        for k in range(1, len(texts) + 1):
            self.m("Synthesize", s, "out", {"part": k, "audio": AUDIO}, times=int(seconds * 50 / len(texts)))
        self.m("Speak", p, "in", {"audio": AUDIO}, times=int(seconds * 50))
        ms = int((seconds if played is None else played) * 1000)
        self.m("Speak", p, "out", {"playedMs": ms, "end": end} | ({"keywordId": keyword} if keyword else {}))
        return ms

    def done(self, h, n=1, text=None, seconds=0.0):
        if text:
            self.m("Handle", h, "out", {"part": {"number": 1, "text": text}})
        self.m("Handle", h, "out", {"end": "done"})
        ms = self.say(n, [text], seconds) if text else 0
        self.m("Handle", h, "in", {"played": {"end": "complete"} | ({"completeParts": 1, "playedMs": ms} if text else {})})
        self.state("done")

    def end(self):
        self.one("EndConversation", {"conversation": self.c})


def connect():
    t = Talk(0)
    t.one("Connect", {"versions": ["v2", "v1alpha1"], "maxSilenceS": 60},
          {"result": "accepted", "versions": ["v1alpha1"], "silenceS": 60, "identity": A, "quicPort": 7443})
    t.one("AgreeExtensions", {"extensions": [{"name": "example.com/lip-sync", "versions": ["v3"]}]}, note="the coordinator does not have it, so it is not used")
    keywords = [{"id": HEY, "phrase": "hey assistant", "language": "en-US", "behaviours": ["listen"]},
                {"id": STOP, "phrase": "stop", "language": "en-US", "behaviours": ["stop"]},
                {"id": NEXT, "phrase": "next song", "language": "en-US", "behaviours": ["report"]}]
    satellite = {"sends": [OPUS, PCM], "plays": [OPUS, PCM], "playbackBufferBytes": 16384, "stopControls": ["button", "keyword"], "hasKeywords": True, "showsText": True, "showsState": True}
    t.one("Describe", {"product": "example.com/lamp-speaker/2.1", "roles": ["satellite"]})
    t.one("DescribeSatellite", {"satellite": satellite}, {"listenFormat": OPUS, "maxAssignWaitMs": 6000})
    t.one("DescribeKeywords", {"keywords": {"keywords": keywords, "maxActive": 3, "duringPlaybackOnly": True, "hearsDuringPlayback": True}})
    t.one("DescribeText", {"text": {"maxTextBytes": 512}})
    t.one("SetKeywords", {"keywords": [{"id": HEY, "behaviour": "listen", "active": "always"},
                                       {"id": STOP, "behaviour": "stop", "active": "during_playback"},
                                       {"id": NEXT, "behaviour": "report", "active": "always"}]}, {"result": "accepted"})
    t.one("Leave", {}, note="later, before the device restarts")
    return t


def follow_up():
    t = Talk(1)
    t.listen(1, "turn off the lights", 1.6, second=True)
    t.done(t.ask(1, "turn off the lights"))
    t.listen(2, "and in the kitchen", 1.2)
    t.done(t.ask(2, "and in the kitchen"), 2)
    t.end()
    return t


def interruption():
    t = Talk(2)
    t.listen(1, "how do heat pumps work", 1.8)
    h = t.ask(1, "how do heat pumps work")
    parts = ["A heat pump moves heat instead of making it.",
             "A cold liquid takes in heat from the air outside, and turns into a gas.",
             "A compressor squeezes the gas, which makes it hot, and that heat warms your home.",
             "Then the cycle starts again."]
    for i, text in enumerate(parts, 1):
        t.m("Handle", h, "out", {"part": {"number": i, "text": text}})
    t.m("Handle", h, "out", {"end": "done"}, "complete before part 2 has been played")
    t.state("speaking")
    ms = t.say(1, parts[:2], 10, "keyword", 9.2, keyword=HEY)
    t.m("Handle", h, "in", {"played": {"end": "keyword", "completeParts": 1, "nextPartStarted": True, "playedMs": ms}})
    t.listen(2, "stop just the short version", 1.8)
    t.done(t.ask(2, "stop just the short version"), 2, "It moves heat from outside to inside.", 2.4)
    return t


def announcement():
    t = Talk(3)
    a = t.new()
    t.m("Announce", a, "in", {"start": {"id": "pasta-1", "language": "en-US", "satellite": A, "urgent": True, "repeatUntilStopped": True, "usefulForS": 600}})
    t.m("Announce", a, "in", {"part": {"number": 1, "text": "Your pasta is ready."}})
    t.state("speaking")
    t.say(1, ["Your pasta is ready."], 4, "button", 3.4)
    t.m("Announce", a, "out", {"end": "stopped", "turn": t.turn(1)})
    return t


def announcement_answered():
    t = Talk(3)
    a = t.new()
    t.m("Announce", a, "in", {"start": {"id": "pasta-2", "language": "en-US", "satellite": A, "urgent": True, "usefulForS": 600, "thenListen": True}})
    t.m("Announce", a, "in", {"part": {"number": 1, "text": "Your pasta is ready."}})
    t.say(1, ["Your pasta is ready."], 1.4, then={"turn": t.turn(2)})
    t.m("Announce", a, "out", {"end": "played", "turn": t.turn(1)})
    t.listen(2, "five more minutes", 1.1, by="coordinator")
    h = t.ask(2, "five more minutes", announcement="pasta-2")
    t.lines[-1]["note"] = "a new turn, for the handler that announced it"
    t.done(h, 2, "Five more minutes.", 1.0)
    return t


def not_mine():
    t = Talk(9)
    t.listen(1, "what is on my calendar", 1.4)
    h = t.ask(1, "what is on my calendar")
    t.lines[-1]["note"] = "a simple script that only tells the time"
    t.m("Handle", h, "out", {"end": "not_mine"}, "it did nothing, so the coordinator can try another handler")
    h = t.new()
    t.m("Handle", h, "in", {"start": {"turn": t.turn(1), "text": "what is on my calendar", "language": "en-US", "satellite": A, "timeLimitMs": 29000}},
        "a language model, with the same turn and the same fields")
    t.m("Handle", h, "out", {"stillWorking": {}})
    t.done(h, 1, "You have one meeting, at two.", 2.0)
    return t


APPROVAL = {"action": "order-81", "description": "Buy 1 kg of coffee for 14 euros from Example Shop", "confirmed": True, "identity": "likely", "validS": 120}
NEED = {"number": 1, "name": "vap/approval", "request": packed("vap.approval.v1alpha1.NeedApproval", APPROVAL)}


def coffee(kind):
    t = Talk(4)
    t.listen(1, "buy more coffee", 1.5)
    h = t.ask(1, "buy more coffee")
    if kind == "pin":
        q = "It costs 14 euros. Say your PIN to buy it."
        t.m("Handle", h, "out", {"question": {"text": q, "private": True}})
        t.say(1, [q], 2.8, then={"turn": t.turn(1), "private": True})
        t.listen(1, "four nine two seven", 1.6, by="coordinator", private=True)
        t.m("Handle", h, "in", {"answer": {"result": "provided", "text": "four nine two seven", "private": True}})
    elif kind == "not-an-answer":
        q = "It costs 14 euros. Shall I buy it?"
        t.m("Handle", h, "out", {"question": {"text": q}})
        t.say(1, [q], 2.4, then={"turn": t.turn(1)})
        t.listen(1, "what time is it", 1.2, by="coordinator")
        t.m("Handle", h, "in", {"answer": {"result": "provided", "text": "what time is it"}})
        t.m("Handle", h, "out", {"end": "not_an_answer"}, "nothing was bought")
        t.done(t.ask(2, "what time is it"), 2, "It is ten past four.", 1.4)
        return t
    elif kind == "approval":
        v = t.new()
        voice = {"method": "example.com/voice-match", "intent": "none", "person": "sam", "sureness": 930, "turn": t.turn(1)}
        t.m("Verify", v, "in", {"start": {"turn": t.turn(1), "satellite": A, "format": OPUS}})
        t.m("Verify", v, "in", {"audio": AUDIO}, times=75)
        t.m("Verify", v, "out", voice, "while the handler is working")
        t.m("Handle", h, "out", {"need": NEED})
        t.say(1, ["Example Shop wants to do this: Buy 1 kg of coffee for 14 euros from Example Shop. Is that right?"], 5, then={"turn": t.turn(1)})
        t.listen(1, "yes", 0.6, by="coordinator")
        result = {"action": "order-81", "confirmed": True, "identity": "likely", "person": "sam", "methods": ["example.com/voice-match", "vap/spoken"]}
        t.m("Handle", h, "in", {"item": {"number": 1, "result": "provided",
                                         "item": {"name": "vap/approval", "value": packed("vap.approval.v1alpha1.Approval", result), "attachedBy": HOME}}})
    else:
        t.m("Handle", h, "out", {"need": NEED})
        t.m("Handle", h, "in", {"item": {"number": 1, "result": kind}})
        if kind == "not_available":
            t.done(h, 1, "I cannot buy that, because nobody can approve it here.", 2.6)
            return t
    t.done(h, 1, "Your coffee is ordered.", 1.4)
    return t


def private_balance():
    t = Talk("8")
    said, turn = "what is my bank balance", t.turn(1)
    look, secret = "Let me look.", "You have 1,240 euros. A bill of 35 euros is due today. Shall I pay it?"
    t.listen(1, said, 1.5)
    h = t.ask(1, said)
    t.m("Handle", h, "out", {"part": {"number": 1, "text": look}})
    a, b, p = t.new(), t.new(), t.new()
    voice = {"format": OPUS, "language": "en-US", "voice": "amy"}
    t.m("Synthesize", a, "in", {"start": voice})
    t.m("Synthesize", a, "in", {"part": {"number": 1, "text": look}})
    t.m("Handle", h, "out", {"part": {"number": 2, "text": secret, "private": True}}, "from here on, the whole turn is private")
    t.m("Handle", h, "out", {"question": {}}, "the part before it is the question, and the answer is private too")
    t.m("Synthesize", b, "in", {"start": voice | {"private": True}}, "a new call, because the first one has no mark")
    t.m("Synthesize", b, "in", {"part": {"number": 2, "text": secret}})
    t.one("ShowText", {"turn": turn, "text": secret, "source": "reply", "private": True})
    t.m("Speak", p, "in", {"start": {"turn": turn, "format": OPUS, "speak": p, "thenListen": {"turn": turn, "private": True}}})
    t.m("Synthesize", a, "out", {"part": 1, "audio": AUDIO}, times=40)
    t.m("Synthesize", b, "out", {"part": 2, "audio": AUDIO}, times=260)
    t.m("Speak", p, "in", {"audio": AUDIO}, times=300)
    t.m("Speak", p, "out", {"playedMs": 6000, "end": "complete"})
    t.listen(1, "yes", 0.6, by="coordinator", private=True)
    t.m("Handle", h, "in", {"answer": {"result": "provided", "text": "yes", "private": True}})
    t.m("Handle", h, "out", {"part": {"number": 3, "text": "The bill is paid."}}, "still private, with no mark of its own")
    t.m("Handle", h, "out", {"end": "done"})
    ms = t.say(1, ["The bill is paid."], 1.2, private=True)
    t.m("Handle", h, "in", {"played": {"end": "complete", "completeParts": 3, "playedMs": 6000 + ms}})
    t.state("done")
    t.one("ShowText", {"turn": turn}, note="clears the private text")
    t.end()
    return t


def lost_handler():
    t = Talk(5)
    t.listen(1, "order more tea", 1.4)
    t.ask(1, "order more tea")
    t.lines[-1]["note"] = "the connection is lost after this, so the call has no ending"
    t.lines[-1]["lost"] = True
    h = t.new()
    t.m("Handle", h, "in", {"start": {"turn": t.turn(1), "text": "order more tea", "language": "en-US", "satellite": A, "timeLimitMs": 21000, "sentBefore": True}},
        "the same handler is back: the same turn is sent again. It acts only once")
    t.done(h, 1, "Your tea is ordered.", 1.2)
    return t


def forgetful_handler():
    t = Talk(5)
    t.listen(1, "order more tea", 1.4)
    t.ask(1, "order more tea")
    t.lines[-1]["note"] = "the handler restarts after this, and remembers nothing"
    t.lines[-1]["lost"] = True
    h = t.new()
    t.m("Handle", h, "in", {"start": {"turn": t.turn(1), "text": "order more tea", "language": "en-US", "satellite": A, "timeLimitMs": 21000, "sentBefore": True}})
    t.m("Handle", h, "out", {"end": "failed"}, "it may have ordered the tea already, so it does nothing")
    ms = t.say(1, ["I do not know if your tea was ordered. Please check."], 2.8)
    t.m("Handle", h, "in", {"played": {"end": "complete", "playedMs": ms}}, "the coordinator's own words, so no part of the reply")
    t.state("failed")
    return t


def interrupted_order():
    t = Talk(2)
    t.listen(1, "order more coffee", 1.5)
    h = t.ask(1, "order more coffee")
    t.m("Handle", h, "out", {"part": {"number": 1, "text": "I am ordering your coffee now. The shop says that it will arrive on Friday."}})
    p = t.new()
    t.m("Speak", p, "in", {"start": {"turn": t.turn(1), "format": OPUS, "speak": p}})
    t.m("Speak", p, "in", {"audio": AUDIO}, times=70)
    t.one("StopSpeaking", {"speak": p}, note="the person stopped the sound in an app")
    t.one("StopSpeaking", {"speak": p}, note="a copy, because the first answer was slow. It changes nothing")
    t.m("Speak", p, "out", {"playedMs": 1200, "end": "stopped"})
    t.m("Handle", h, "in", {"stopReply": {}}, "only the sound: the order goes on")
    t.m("Handle", h, "out", {"end": "done"}, "the coffee was ordered")
    t.m("Handle", h, "in", {"played": {"end": "stopped", "nextPartStarted": True, "playedMs": 1200}})
    t.state("done")
    return t


def cancelled_too_late():
    t = Talk(2)
    t.listen(1, "order coffee and tea", 1.7)
    h = t.ask(1, "order coffee and tea")
    t.m("Handle", h, "in", {"cancel": {}}, "the time limit ended")
    t.m("Handle", h, "out", {"end": "failed"}, "the coffee was ordered, but not the tea")
    ms = t.say(1, ["That took too long, and part of it may have been done."], 2.8)
    t.m("Handle", h, "in", {"played": {"end": "complete", "playedMs": ms}}, "the coordinator's own words, so no part of the reply")
    t.state("failed")
    return t


def never_mind():
    t = Talk(2)
    i = t.new()
    t.m("Listen", i, "in", {"start": {"listen": i, "startedBy": "keyword", "format": OPUS, "keywordId": HEY, "keywordEndMs": 640}})
    t.m("Listen", i, "out", {"assigned": {"part": "primary", "turn": t.turn(1)}})
    t.m("Listen", i, "in", {"audio": AUDIO}, times=60)
    t.one("CancelTurn", {"listen": i}, note="the person presses the button. The satellite ends Listen after the answer, and no handler gets a request")
    t.state("idle")
    return t


def cancelled_while_thinking():
    t = Talk(2)
    t.listen(1, "order more coffee", 1.5)
    listen = t.lines[0]["body"]["start"]["listen"]
    h = t.ask(1, "order more coffee")
    t.m("Handle", h, "out", {"stillWorking": {}})
    t.one("CancelTurn", {"listen": listen}, note="the person presses the button before the reply")
    t.m("Handle", h, "in", {"cancel": {}})
    t.m("Handle", h, "out", {"end": "cancelled"}, "nothing was ordered")
    t.say(1, ["Cancelled."], 0.8)
    t.state("idle")
    return t


def report_keyword():
    t = Talk(6)
    t.one("ReportKeyword", {"keywordId": NEXT}, note="no audio follows")
    t.done(t.ask(1, "next song"))
    return t


def not_addressed():
    t = Talk(7)
    t.listen(1, "no I told her that yesterday", 1.9)
    h = t.ask(1, "no I told her that yesterday")
    t.m("Handle", h, "out", {"end": "not_addressed"}, "no sound, and no other handler is tried")
    t.state("idle")
    return t


def own_recognizer():
    t = Talk(8)
    i = t.new()
    t.m("ListenText", i, "in", {"start": {"listenStart": {"listen": i, "startedBy": "other", "other": "example.com/gaze"}, "language": "en-US"}})
    t.m("ListenText", i, "out", {"assigned": {"part": "primary", "turn": t.turn(1)}})
    t.m("ListenText", i, "in", {"transcript": {"text": "show me the"}})
    t.m("ListenText", i, "in", {"transcript": {"text": "show me the pancake recipe", "final": True}})
    t.m("ListenText", i, "out", {"stop": {}})
    h = t.ask(1, "show me the pancake recipe", context=[{"name": "example.com/room", "value": base64.b64encode(b"kitchen").decode(), "attachedBy": HOME}])
    t.lines[-1]["note"] = "the coordinator attached the room. The handler knows the screen there, and opens the recipe with another protocol"
    t.done(h)
    return t


def broadcast():
    t = Talk("a")
    t.listen(1, "tell everyone dinner is ready", 1.8)
    h = t.ask(1, "tell everyone dinner is ready")
    a, s = t.new(), t.new()
    t.m("AnnounceToAll", a, "in", {"start": {"id": "dinner-1", "language": "en-US", "format": OPUS, "exceptSatellite": A, "usefulForS": 60}})
    t.m("AnnounceToAll", a, "in", {"part": {"number": 1, "audio": AUDIO}}, "a chime", times=40)
    t.m("AnnounceToAll", a, "in", {"part": {"number": 2, "text": "Dinner is ready."}})
    t.m("Handle", h, "out", {"part": {"number": 1, "text": "I told everyone.", "presentation": "show_or_sound"}})
    t.m("Handle", h, "out", {"end": "done"})
    t.one("ShowText", {"turn": t.turn(1), "text": "I told everyone."}, note="without a screen, a short sound is enough")
    t.state("done")
    t.m("Handle", h, "in", {"played": {"end": "complete", "completeParts": 1}})
    t.m("Synthesize", s, "in", {"start": {"format": OPUS, "language": "en-US"}})
    t.m("Synthesize", s, "in", {"part": {"number": 2, "text": "Dinner is ready."}})
    t.m("Synthesize", s, "out", {"part": 2, "audio": AUDIO}, times=60)
    for c in "bc":
        other, p = Talk(c), t.new()
        t.m("Speak", p, "in", {"start": {"turn": other.turn(1), "format": OPUS, "speak": p}}, "each satellite has a turn of its own")
        t.m("Speak", p, "in", {"audio": AUDIO}, times=100)
        t.m("Speak", p, "out", {"playedMs": 2000, "end": "complete"})
    t.m("AnnounceToAll", a, "out", {"end": "played", "satellites": 2})
    kitchen, t.c = t.c, Talk("b").c
    t.listen(2, "reply I am coming", 1.4)
    h = t.ask(2, "reply I am coming", satellite=B, announcement="dinner-1")
    t.lines[-1]["note"] = "someone in the hallway replies. The handler knows that this announcement came from the kitchen"
    t.done(h, 2)
    a, t.c = t.new(), kitchen
    t.m("Announce", a, "in", {"start": {"id": "dinner-1-reply-1", "language": "en-US", "satellite": A, "conversation": t.c, "usefulForS": 60}})
    t.m("Announce", a, "in", {"part": {"number": 1, "text": "Reply from the hallway: I am coming."}})
    t.say(2, ["Reply from the hallway: I am coming."], 2.4)
    t.m("Announce", a, "out", {"end": "played", "turn": t.turn(2)})
    return t


def expected_answer():
    t = Talk("d")
    i = t.new()
    t.m("SetIntents", i, "in", {"intent": {"name": "play", "language": "en-US", "sentences": ["play {song}"], "slots": [{"name": "song", "examples": ["Blue Train"]}]}})
    t.m("SetIntents", i, "in", {"intent": {"name": "play", "language": "en-US", "slots": [{"name": "song", "examples": ["So What"]}]}}, "more examples for the same slot")
    t.m("SetIntents", i, "out", {})

    def phrases(number, language, *groups):
        p = t.new()
        t.m("SetPhrases", p, "in", {"start": {"set": number, "language": language}})
        for g, x in enumerate(groups, 1):
            t.m("SetPhrases", p, "in", {"phrases": {"group": g} | x})
        t.m("SetPhrases", p, "out", {"result": "ready"})

    phrases(1, "en-US", {"sentences": ["play {song}"], "slots": [{"name": "song", "examples": ["Blue Train", "So What"]}]})
    a, q = t.new(), "The garage is open. Shall I close it?"
    t.m("Announce", a, "in", {"start": {"id": "garage-1", "language": "en-US", "satellite": A, "usefulForS": 300, "thenListen": True}})
    t.m("Announce", a, "in", {"part": {"number": 1, "text": q}})
    t.m("Announce", a, "in", {"expected": {"name": "close", "sentence": "yes"}})
    t.m("Announce", a, "in", {"expected": {"name": "later", "sentence": "ask me again in {time}"}})
    phrases(2, "en-US", {"sentences": ["yes", "ask me again in {time}"], "slots": [{"name": "time"}]})
    t.say(1, [q], 2.4, then={"turn": t.turn(2)})
    t.m("Announce", a, "out", {"end": "played", "turn": t.turn(1)})
    t.listen(2, "ask me again in ten minutes", 1.6, by="coordinator")
    next(x for x in reversed(t.lines) if x["call"] == "Recognize" and "start" in x["body"])["body"]["start"]["phraseSets"] = [2]
    h = t.ask(2, "ask me again in ten minutes", meanings=1, announcement="garage-1")
    t.m("Handle", h, "in", {"meaning": {"intent": "later", "slots": [{"name": "time", "value": "ten minutes"}]}})
    t.done(h, 2, "I will ask again in ten minutes.", 1.8)
    return t


def two_meanings():
    t = Talk("e")
    said = "turn on the porch light and lock the door"
    t.listen(1, said, 2.4)
    h = t.ask(1, said, meanings=2)
    t.m("Handle", h, "in", {"meaning": {"intent": "turn-on", "slots": [{"name": "device", "value": "porch light"}]}})
    t.m("Handle", h, "in", {"meaning": {"intent": "lock", "slots": [{"name": "device", "value": "door"}]}})
    t.done(h, 1, "The light is on, and the door is locked.", 2.2)
    return t


def handoff():
    t = Talk("f")
    t.listen(1, "book two tickets for tonight", 1.8)
    h = t.ask(1, "book two tickets for tonight")
    task = {"name": "example.com/book-taxi", "text": "Book a taxi to the cinema for seven o'clock", "input": base64.b64encode(b"19:00").decode()}
    t.m("Handle", h, "out", {"part": {"number": 1, "text": "Your tickets are booked."}})
    t.m("Handle", h, "out", {"need": {"number": 1, "name": "vap/handoff", "request": packed("vap.handoff.v1alpha1.Task", task)}})
    t.say(1, ["Your tickets are booked.", "Another service will now book a taxi."], 3.6)
    g = t.ask(2, task["text"], context=[{"name": "vap/handoff", "value": packed("vap.handoff.v1alpha1.Task", task), "attachedBy": HOME}])
    t.lines[-1]["note"] = "a different handler, in a new turn"
    result = {"end": "done", "output": base64.b64encode(b"taxi 12").decode()}
    t.m("Handle", g, "out", {"context": {"name": "vap/handoff", "value": packed("vap.handoff.v1alpha1.TaskResult", result)}})
    t.done(g, 2, "A taxi comes at seven.", 1.6)
    t.m("Handle", h, "in", {"item": {"number": 1, "result": "provided", "item": {"name": "vap/handoff", "value": packed("vap.handoff.v1alpha1.TaskResult", result), "attachedBy": HOME}}})
    t.m("Handle", h, "out", {"part": {"number": 2, "text": "Enjoy the film."}})
    t.m("Handle", h, "out", {"end": "done"})
    ms = t.say(1, ["Enjoy the film."], 1)
    t.m("Handle", h, "in", {"played": {"end": "complete", "completeParts": 2, "playedMs": 3600 + ms}})
    return t


def supporting_satellite():
    t = Talk("6")
    said, turn = "turn off the lights in the hallway", t.turn(1)
    near, far, r, q = (t.new() for _ in range(4))
    start = {"startedBy": "keyword", "format": OPUS, "keywordId": HEY, "keywordEndMs": 640}
    t.m("Listen", near, "in", {"start": {"listen": near} | start}, "the kitchen")
    t.m("Listen", far, "in", {"start": {"listen": far} | start}, "the hallway, which has `can_support`")
    t.m("Listen", near, "out", {"assigned": {"part": "primary", "turn": turn}})
    t.m("Listen", far, "out", {"assigned": {"part": "supporting", "turn": turn}}, "it sends audio, but shows nothing")
    for i in (r, q):
        t.m("Recognize", i, "in", {"start": {"format": OPUS, "language": "en-US"}})
    index = "`sampleIndex` goes up by 320 in each one"
    t.m("Listen", near, "in", {"audio": AUDIO}, times=60)
    t.m("Listen", far, "in", {"audio": AUDIO | {"sampleIndex": 0}}, index, times=60)
    for i in (r, q):
        t.m("Recognize", i, "in", {"audio": AUDIO}, times=60)
    t.m("Listen", near, "out", {"assigned": {"part": "released"}}, "the person walks to the hallway, and the kitchen hears less and less")
    t.m("Listen", far, "out", {"assigned": {"part": "primary", "turn": turn}}, "now it shows that it is listening, and it will play the reply")
    t.m("Recognize", r, "out", {"transcript": {"text": "turn off the", "final": True}}, "the kitchen's audio, which is not used")
    t.m("Listen", far, "in", {"audio": AUDIO | {"sampleIndex": 19200}}, index, times=50)
    t.m("Recognize", q, "in", {"audio": AUDIO}, times=50)
    t.m("Recognize", q, "out", {"speech": "ended"})
    t.m("Recognize", q, "out", {"transcript": {"text": said, "final": True}})
    t.m("Listen", far, "out", {"stop": {}})
    t.done(t.ask(1, said, satellite=B), 1, "The lights are off.", 1.2)
    return t


def no_keyword_detection():
    t = Talk("7")
    t.one("Describe", {"product": "example.com/simple-speaker/1.0", "roles": ["satellite"]}, {"allowed": ["listen_on_speech"]}, "the user allowed this")
    abilities = {"sends": [OPUS, PCM], "plays": [OPUS, PCM], "playbackBufferBytes": 16384, "detectsSpeech": True, "stopControls": ["button"]}
    t.one("DescribeSatellite", {"satellite": abilities}, {"listenFormat": OPUS})

    def hears(seconds, note):
        i, d = t.new(), t.new()
        t.m("Listen", i, "in", {"start": {"listen": i, "startedBy": "speech", "format": OPUS}}, note)
        t.m("Detect", d, "in", {"start": {"format": OPUS, "keywordIds": [HEY]}})
        t.m("Listen", i, "in", {"audio": AUDIO}, times=int(seconds * 50))
        t.m("Detect", d, "in", {"audio": AUDIO}, times=int(seconds * 50))
        return i, d

    i, _ = hears(3, "two people talk to each other")
    t.m("Listen", i, "in", {"speech": "ended"})
    t.m("Listen", i, "out", {"assigned": {"part": "released"}}, "no keyword was found. The satellite showed nothing, and the audio is deleted")
    i, d = hears(1, "someone says the wake word")
    t.m("Detect", d, "out", {"keywordId": HEY, "startMs": 200, "endMs": 840})
    t.m("Listen", i, "out", {"assigned": {"part": "primary", "turn": t.turn(1)}}, "only now does the satellite show that it is listening")
    r, said = t.new(), "turn off the lights"
    t.m("Recognize", r, "in", {"start": {"format": OPUS, "language": "en-US"}})
    t.m("Recognize", r, "in", {"audio": AUDIO}, "the audio after the keyword, from before and after this moment", times=60)
    t.m("Listen", i, "in", {"audio": AUDIO}, times=52)
    t.m("Recognize", r, "out", {"transcript": {"text": said, "final": True}})
    t.m("Listen", i, "out", {"stop": {}})
    t.done(t.ask(1, said))
    return t


def ceiling_microphone():
    t = Talk("9")
    said, turn, state = "is the back door locked", t.turn(1), lambda s: t.one("ShowState", {"state": s}, note="the partner")
    t.one("Describe", {"product": "example.com/ceiling-microphone/1.0", "roles": ["satellite"]}, note="the microphone")
    t.one("DescribeSatellite", {"satellite": {"sends": [OPUS, PCM]}}, {"listenFormat": OPUS}, "it has no speaker and no light, so it can only listen")
    t.one("Describe", {"product": "example.com/shelf-speaker/1.0", "roles": ["satellite"]}, note="the speaker, which the user chose as the partner")
    t.one("DescribeSatellite", {"satellite": {"plays": [OPUS, PCM], "playbackBufferBytes": 16384, "stopControls": ["button"], "showsState": True}}, note="it has no microphone, so there is no format for Listen")
    i, r = t.new(), t.new()
    t.m("Listen", i, "in", {"start": {"listen": i, "startedBy": "keyword", "format": OPUS, "keywordEndMs": 640}}, "the microphone")
    t.m("Listen", i, "out", {"assigned": {"part": "primary", "turn": turn}})
    state("listening")
    t.m("Recognize", r, "in", {"start": {"format": OPUS, "language": "en-US"}})
    t.m("Listen", i, "in", {"audio": AUDIO}, times=75)
    t.m("Recognize", r, "in", {"audio": AUDIO}, times=75)
    t.m("Recognize", r, "out", {"speech": "ended"})
    t.m("Recognize", r, "out", {"transcript": {"text": said, "final": True}})
    t.m("Listen", i, "out", {"stop": {}})
    h = t.ask(1, said, satellite=B)
    t.lines[-1]["note"] = "`satellite` is the partner"
    t.done(h, 1, "Yes, it is locked.", 1.2)
    t.end()
    return t


CONVERSATIONS = {
    "0-connecting": connect, "1-follow-up": follow_up, "2-interruption": interruption, "2b-interrupted-order": interrupted_order, "2c-cancelled-too-late": cancelled_too_late, "2d-never-mind": never_mind, "2e-cancelled-while-thinking": cancelled_while_thinking, "3-announcement": announcement, "3b-announcement-answered": announcement_answered,
    "4a-coffee-pin": lambda: coffee("pin"), "4b-coffee-approval": lambda: coffee("approval"),
    "4c-coffee-checks-off": lambda: coffee("turned_off_by_user"), "4d-coffee-no-extension": lambda: coffee("not_available"),
    "4e-coffee-not-an-answer": lambda: coffee("not-an-answer"),
    "4f-private-balance": private_balance,
    "5-lost-handler": lost_handler, "5b-forgetful-handler": forgetful_handler, "6-report-keyword": report_keyword, "7-not-addressed": not_addressed, "8-own-recognizer": own_recognizer,
    "9-not-mine": not_mine, "10-broadcast": broadcast, "11-expected-answer": expected_answer, "12-two-meanings": two_meanings, "13-handoff": handoff, "14-supporting-satellite": supporting_satellite, "15-no-keyword-detection": no_keyword_detection, "16-ceiling-microphone": ceiling_microphone,
}

if __name__ == "__main__":
    for name, make in CONVERSATIONS.items():
        (HERE / f"{name}.jsonl").write_text("".join(json.dumps(x) + "\n" for x in make().lines))
