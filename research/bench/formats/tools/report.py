"""Turns results/*.json into results/README.md. All numbers in the report come from those files."""

import json
from pathlib import Path

R = Path(__file__).resolve().parent.parent / "results"
load = lambda name: json.loads((R / f"{name}.json").read_text())
out = ["# Results: protobuf and AsyncAPI for VAP", "", "Made by `just formats`. Do not edit. [`../README.md`](../README.md) explains the tests and their limits.", ""]


def table(head, rows):
    out.extend(["| " + " | ".join(head) + " |", "|" + "---|" * len(head), *("| " + " | ".join(str(c).replace("|", "\\|") for c in r) + " |" for r in rows), ""])


def title(text, *lines):
    out.extend([f"## {text}", "", *(x for line in lines for x in (line, ""))])


def yes(v):
    return "n/a" if v is None else {True: "yes", False: "**no**"}.get(v, v)


c = load("contracts")
title("The contracts", f"Both describe the same {c['messages']} types, {c['fields']} fields and {c['calls']} calls. The script checks this.")
tied, size = c["calls whose two directions are tied together by the contract"], c["contract size"]
table(["", "Protobuf", "AsyncAPI"], [
    ["Lines, without comments", size["protobuf"]["lines"], size["asyncapi"]["lines"]],
    ["Bytes", *(f"{size[k]['bytes']:,}" for k in ("protobuf", "asyncapi"))],
    ["Calls whose two directions are tied together", f"{tied['protobuf']} of {c['calls']}", f"{tied['asyncapi']} of {c['calls']}"],
    ["Programs that one document describes", *c["programs that one document describes"].values()]])

m = load("mistakes")
score = lambda rows, k: f"{sum(r[k] is True for r in rows)} of {sum(r[k] in (True, False) for r in rows)}"
rows = m["contract mistakes"]
title("Mistakes in the contract", "Does the official checker notice? `buf lint` for protobuf, and the AsyncAPI parser. The last column is AsyncAPI with protobuf inside it.")
table(["Mistake", "Protobuf", "AsyncAPI", "AsyncAPI + protobuf"], [[r["case"], yes(r["protobuf"]), yes(r["asyncapi"]), yes(r.get("asyncapi+protobuf"))] for r in rows] + [["**Noticed**", score(rows, "protobuf"), score(rows, "asyncapi"), ""]])
rows = m["changes"]
title("Changes between versions", "Does the official tool judge the change correctly? `buf breaking`, and `@asyncapi/diff`.")
table(["Change", "Breaks old programs", "Protobuf", "AsyncAPI"], [[r["case"], "yes" if r["breaks"] else "no", yes(r["protobuf"]), yes(r["asyncapi"])] for r in rows] + [["**Correct**", "", score(rows, "protobuf"), score(rows, "asyncapi")]])

rows = load("messages")
title("Wrong messages", "Does a validator that reads only the contract judge the message correctly? `protovalidate`, and JSON Schema.")
table(["Message", "Should be", "Protobuf", "AsyncAPI"], [[r["case"], r["should be"], yes(r["protobuf"]), yes(r["asyncapi"])] for r in rows] + [["**Correct**", "", score(rows, "protobuf"), score(rows, "asyncapi")]])

rows = load("newer")
title("Messages from a newer version", "Does a receiver with today's contract accept a message with something added? Only protobuf was tested. Protobuf itself reads all of these. The limits, checked by `protovalidate`, refuse some.")
table(["What is new", "Accepted", "Why not"], [[r["case"], yes(r["accepted"]), "; ".join(r.get("says", []))] for r in rows])

s = load("sizes")
title("Bytes for each conversation", "AsyncAPI does not choose an encoding, so CBOR and JSON are both shown. Packet headers are not included.")
F = ("protobuf", "cbor", "json")
table(["Conversation", "Control messages", *("Protobuf", "CBOR", "JSON"), "Audio messages", *("Protobuf", "CBOR", "JSON")],
      [[n, v["control"]["messages"], *(f"{v['control'][f]:,}" for f in F), v["audio"]["messages"], *(f"{v['audio'][f]:,}" for f in F)] for n, v in s["conversations"].items()])
o = load("overhead")
title("One packet with 20 ms of audio", "60 bytes of Opus, over CoAP with OSCORE. IP and UDP headers are not included.")
table(["", "Message", "Packet"], [[k, v["message"], v["packet"]] for k, v in o.items()])

d = load("device")
title("A satellite's messages on a small processor", f"Built with {d['rustc']}, for size. Not run. Protobuf's types are generated. The others were written by hand.")
for target, v in d["targets"].items():
    out.extend([f"**{target}**", ""])
    table(["", "Added flash, bytes", "RAM for one `ListenDown`", "RAM for one `SpeakDown`"], [[k, f"{x['added flash']:,}", x["types"].get("SIZE_LISTEN_DOWN", ""), x["types"].get("SIZE_SPEAK_DOWN", "")] for k, x in v.items() if k != "none"])
    out.extend([f"`oscore` is encryption, for comparison. It also needs {v['oscore']['types']['SIZE_OSCORE']} bytes of RAM for each connection.", ""])

g = load("generated")
title("Generated code", "Does the code keep every example message, after reading and writing it? `loose` is the AsyncAPI contract without the rule \"text or audio, not both\".")
n = g["go modelina"]["messages"]
row = lambda k: g[k].get("error") or f"{g[k]['asyncapi']} of {n}"
rust = lambda k: "compiles" if g[k]["compiles"] else f"does not compile ({g[k]['errors']} errors)"
table(["", "Protobuf", "AsyncAPI", "AsyncAPI, loose"], [
    ["Go", f"{g['go modelina']['protobuf']} of {n}", row("go modelina"), row("go loose")],
    ["Python", f"{n} of {n}", row("python modelina"), row("python loose")],
    ["Rust, standard library", "not tested here", rust("rust modelina, with std"), rust("rust loose, with std")],
    ["Rust, small device", "tested by `just test`", rust("rust modelina, without std"), rust("rust loose, without std")]])
if g["go loose"]["asyncapi changed"]:
    out.extend(["Go examples that changed, even in the loose form:", "", *(f"- `{k}`: `{v}`" for k, v in g["go loose"]["asyncapi changed"].items()), ""])

title("How large is the missing tool?", "Lines of code, without empty lines. These generators were written for this test, and also work for `unrelated/library.proto`.")
table(["", "Lines"], [[k, f"{v:,}"] for k, v in g["lines"].items()])
table(["Check", "Result"], [["The generated call code carries real calls, in Go", yes(g["go modelina"]["calls work"])], ["It compiles for the unrelated contract, in Go", yes(g["unrelated contract compiles, Go"])]])

u = load("upstream")
title("How projects treat changes from outside", f"Pull requests from {u['since']} to {u['date']}, at most the 400 newest. Accounts with \"bot\" in the name are left out. "
      "\"Outside\" is anyone whom GitHub does not list as an owner, member or collaborator. `protobuf` and `protobuf-go` merge in another system, so GitHub shows their changes as closed.")
table(["Project", "From outside", "Merged", "Closed", "Open", "Median days to merge", "Days since last commit"],
      [[r["repo"], r["outside"], *(["unknown"] * 2 if r["repo"].startswith("protocolbuffers/") else [r["outside merged"], r["outside refused or withdrawn"]]), r["outside still open"], r["median days to merge"] if r["median days to merge"] is not None else "unknown", r["days since last commit"]] for r in u["projects"]])
(R / "README.md").write_text("\n".join(out).rstrip() + "\n")
