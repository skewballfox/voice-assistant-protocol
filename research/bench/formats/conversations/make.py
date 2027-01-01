"""Writes the example conversations as JSON lines: one message per line, in order.

Audio is made up, but has the right size: 20 ms of Opus at 24 kbit/s is 60 bytes.
Long stretches of audio are one line with `times`, so that the files stay readable.
"""

import base64
import json
from pathlib import Path

HERE = Path(__file__).parent
OPUS = {"codec": "opus", "sampleRate": 16000}
AUDIO = {"data": base64.b64encode(bytes((i * 167 + 13) % 256 for i in range(60))).decode()}
C = "0192f1c4-5b7e-7c3a-9d10-2f6b8a4e1c5"
A, B = "kitchen-shelf", "hallway"


def turn(c, n):
    return {"conversation": f"{C}{c}", "number": n}


def m(call, way, body, note="", times=1):
    """`way` is `in` for messages from the caller, and `out` for messages to it."""
    return {"call": call, "way": way, "body": body} | ({"times": times} if times > 1 else {}) | ({"note": note} if note else {})


def listen(c, n, text, seconds, start="wake_word"):
    s = {"startedBy": start, "format": OPUS} | ({"wakeWord": "hey_assistant", "wakeWordEndMs": 640} if start == "wake_word" else {})
    k = int(seconds * 50)
    return [
        m("Listen", "in", {"start": s}),
        m("Listen", "out", {"assigned": {"part": "primary", "turn": turn(c, n)}}),
        m("Recognize", "in", {"start": {"format": OPUS, "language": "en-US"}}),
        m("Listen", "in", {"audio": AUDIO}, times=k),
        m("Recognize", "in", {"audio": AUDIO}, times=k),
        m("Recognize", "out", {"transcript": {"text": text, "final": True, "speechEnded": True}}),
        m("Listen", "out", {"transcript": {"text": text, "final": True, "speechEnded": True}}),
        m("Listen", "out", {"stop": {}}),
        m("ShowState", "in", {"state": "thinking"}),
    ]


def ask(c, n, text):
    return m("Handle", "in", {"start": {"turn": turn(c, n), "text": text, "language": "en-US", "satellite": A}})


def say(c, n, seconds, end="complete", played=None):
    ms = int((seconds if played is None else played) * 1000)
    return [
        m("Speak", "in", {"start": {"turn": turn(c, n), "format": OPUS}}),
        m("Synthesize", "out", {"part": 1, "audio": AUDIO}, times=int(seconds * 50)),
        m("Speak", "in", {"audio": AUDIO}, times=int(seconds * 50)),
        m("Speak", "out", {"playedMs": ms, "end": end}),
    ]


def speak(c, n, text, seconds):
    return [
        m("Synthesize", "in", {"start": {"format": OPUS, "language": "en-US", "voice": "amy"}}),
        m("Synthesize", "in", {"part": {"number": 1, "text": text}}),
        *say(c, n, seconds),
    ]


def answer(text, seconds, private=False):
    end = {"text": text, "final": True, "speechEnded": True}
    return [
        m("Listen", "in", {"start": {"startedBy": "coordinator", "format": OPUS}}),
        m("Listen", "out", {"assigned": {"part": "primary", "turn": turn(4, 1)}}),
        m("Recognize", "in", {"start": {"format": OPUS, "language": "en-US"} | ({"private": True} if private else {})}),
        m("Listen", "in", {"audio": AUDIO}, times=int(seconds * 50)),
        m("Recognize", "in", {"audio": AUDIO}, times=int(seconds * 50)),
        m("Recognize", "out", {"transcript": end}),
        m("Listen", "out", {"stop": {}}),
    ]


def done(c, text=None, seconds=0.0):
    out = [m("Handle", "out", {"part": {"number": 1, "text": text}})] if text else []
    out.append(m("Handle", "out", {"end": "done"}))
    if text:
        out += [*speak(c, 1, text, seconds), m("Handle", "in", {"played": {"completeParts": 1, "complete": True}})]
    return [*out, m("ShowState", "in", {"state": "done"})]


APPROVAL = {"description": "Buy 1 kg of coffee for 14 euros from Example Shop", "confirmed": True, "identity": "likely", "validS": 120}
COFFEE = [*listen(4, 1, "buy more coffee", 1.5), ask(4, 1, "buy more coffee")]
VOICE = {"method": "example.com/voice-match", "person": "sam", "sureness": 930}

CONVERSATIONS = {
    "1-follow-up": [
        *listen(1, 1, "turn off the lights", 1.6),
        m("Listen", "in", {"start": {"startedBy": "wake_word", "wakeWord": "hey_assistant", "wakeWordEndMs": 640, "format": OPUS}}, "the second satellite"),
        m("Listen", "out", {"assigned": {"part": "released"}}, "the second satellite"),
        ask(1, 1, "turn off the lights"),
        *done(1),
        *listen(1, 2, "and in the kitchen", 1.2),
        ask(1, 2, "and in the kitchen"),
        *done(1),
        m("EndConversation", "in", {"conversation": f"{C}1"}),
    ],
    "2-interruption": [
        *listen(2, 1, "how do heat pumps work", 1.8),
        ask(2, 1, "how do heat pumps work"),
        *(m("Handle", "out", {"part": {"number": i, "text": t}}) for i, t in enumerate([
            "A heat pump moves heat instead of making it.",
            "A cold liquid takes in heat from the air outside, and turns into a gas.",
            "A compressor squeezes the gas, which makes it hot, and that heat warms your home.",
            "Then the cycle starts again."], 1)),
        m("Handle", "out", {"end": "done"}, "complete before part 2 has been played"),
        m("ShowState", "in", {"state": "speaking"}),
        m("Synthesize", "in", {"start": {"format": OPUS, "language": "en-US", "voice": "amy"}}),
        m("Synthesize", "in", {"part": {"number": 1, "text": "A heat pump moves heat instead of making it."}}),
        m("Synthesize", "in", {"part": {"number": 2, "text": "A cold liquid takes in heat from the air outside, and turns into a gas."}}),
        *say(2, 1, 10, "wake_word", 9.2),
        m("Synthesize", "in", {"stop": {}}),
        m("Speak", "in", {"stop": {}}),
        m("Handle", "in", {"played": {"completeParts": 1, "nextPartStarted": True}}),
        *listen(2, 2, "stop just the short version", 1.8),
        ask(2, 2, "stop just the short version"),
        *done(2, "It moves heat from outside to inside.", 2.4),
    ],
    "3-announcement": [
        m("Announce", "in", {"text": "Your pasta is ready.", "satellite": A, "urgent": True, "repeatUntilStopped": True, "usefulForS": 600}),
        m("ShowState", "in", {"state": "speaking"}),
        *say(3, 1, 4, "button", 3.4),
        m("Announce", "out", {"end": "stopped"}),
    ],
    "4a-coffee-pin": [
        *COFFEE,
        m("Handle", "out", {"question": {"text": "It costs 14 euros. Say your PIN to buy it.", "private": True}}),
        *speak(4, 1, "It costs 14 euros. Say your PIN to buy it.", 2.8),
        *answer("four nine two seven", 1.6, private=True),
        m("Handle", "in", {"answer": {"text": "four nine two seven", "private": True}}),
        *done(4, "Your coffee is ordered.", 1.4),
    ],
    "4b-coffee-approval": [
        *COFFEE,
        m("Verify", "in", {"start": {"turn": turn(4, 1), "satellite": A, "format": OPUS}}),
        m("Verify", "in", {"audio": AUDIO}, times=75),
        m("Verify", "out", VOICE),
        m("Handle", "out", {"approval": APPROVAL}),
        *speak(4, 1, "Example Shop wants to buy 1 kg of coffee for 14 euros. Is that right?", 4),
        *answer("yes", 0.6),
        m("Handle", "in", {"approved": {"confirmed": True, "identity": "likely", "person": "sam", "methods": ["example.com/voice-match"]}}),
        *done(4, "Your coffee is ordered.", 1.4),
    ],
    "4c-coffee-checks-off": [
        *COFFEE,
        m("Handle", "out", {"approval": APPROVAL}),
        m("Handle", "in", {"noInput": "turned_off_by_user"}),
        *done(4, "Your coffee is ordered.", 1.4),
    ],
}

if __name__ == "__main__":
    for name, lines in CONVERSATIONS.items():
        (HERE / f"{name}.jsonl").write_text("".join(json.dumps(x) + "\n" for x in lines))
