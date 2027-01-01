"""When should a lost reliable message be sent again? Compares many rules, and writes timing.md.

`simulate` runs harness/examples/timing.rs in virtual time (seconds). `run` measures the chosen rule with real sockets,
and keeps the raw data in ../results/timing (4 minutes). `report` writes timing.md from both. The comparison
needs the raw data of sweep.py and stop.py.
"""

import csv
import math
import resource
import subprocess
import sys

from stop import load
from sweep import HERE, REPEATS, SECONDS, group, name, networks, percentile, measure, verdict

RESULTS = HERE.parent / "results"
RAW = RESULTS / "timing"
SIMULATED = RESULTS / "timing-simulated"
NEW = "coap-timed"
WAYS = {"up": "interrupt", "down": "interrupt-down"}
MEMORY = 3 << 30


def simulate():
    SIMULATED.mkdir(parents=True, exist_ok=True)
    nets = SIMULATED / "networks.txt"
    nets.write_text("".join(f"{group(s)}\t{name(s)}\n" for s in networks()))
    limit = lambda: resource.setrlimit(resource.RLIMIT_AS, (MEMORY, MEMORY))
    for kind, args in (("links", [nets]), ("crowd", [])):
        with open(SIMULATED / f"{kind}.tsv", "w") as f:
            subprocess.run([HERE.parent / "target/release/examples/timing", kind, *args], stdout=f, check=True, timeout=120, preexec_fn=limit)


def run():
    if RAW.exists():
        sys.exit(f"{RAW} already exists. Move it away to run this again.")
    RAW.mkdir(parents=True)
    nets = ",".join(name(s) for s in networks())
    running = [subprocess.Popen([HERE.parent / "target/release/vap-bench", "matrix", "--candidates", NEW, "--workloads", w, "--nets", nets,
                                 "--repeats", str(REPEATS), "--seconds", str(SECONDS), "--jobs", "24", "--out", RAW / way], stdout=subprocess.DEVNULL)
               for way, w in WAYS.items()]
    if any([p.wait() for p in running]):
        sys.exit("some runs failed")


def table(head, rows):
    return ["", "| " + " | ".join(head) + " |", "|" + "---|" * len(head), *("| " + " | ".join(map(str, r)) + " |" for r in rows)]


def ms(v):
    if v in ("never", math.inf):
        return "never"
    v = float(v)
    return f"{v:.0f} ms" if v < 1000 else f"{v / 1000:.1f} s"


def report():
    read = lambda kind: list(csv.DictReader(open(SIMULATED / f"{kind}.tsv"), delimiter="\t"))
    links = {(r["far"], r["load"], r["rule"], r["group"]): r for r in read("links")}
    crowd = {(r["crowd"], int(r["devices"]), r["seeds"], r["rule"]): r for r in read("crowd")}
    rules = [k[2] for k in links if k[0] == "home" and k[1] == "idle" and k[3] == "all"]
    first = ["coap", "fixed-1000", "fixed-500", "fixed-200", "x33", "chosen", "base"]
    rules = first + sorted(set(rules) - set(first))
    out = ["<!-- Written by timing.py. The README of this directory explains it. -->", "# Measured", "",
           "Reliable messages sent every 0.3 to 1 second, with real sockets. `coap-resend` waits 2 to 3 s, `coap-resend-fast` 200 to 300 ms."]

    olds = {"up": load(RESULTS / "sweep") | load(RESULTS / "stop/up"), "down": load(RESULTS / "stop/down")}
    nets = [(name(s), group(s)) for s in networks()]
    for way, title in (("up", "from the satellite, against the audio"), ("down", "from the coordinator, beside the audio")):
        records = olds[way] | load(RAW / way)
        assert all(len(records[n, NEW]) == REPEATS for n, _ in nets), "some runs are missing"
        relay = max(r["outcome"]["relay_late_ms"] for n, _ in nets for r in records[n, NEW])
        olds_here = [c for c in ("coap-resend", "coap-resend-fast", "coap-repeat", "quic-datagram") if (nets[0][0], c) in records]
        rows, against = [], []
        for c in [NEW, *olds_here]:
            runs = [r for n, _ in nets for r in records[n, c]]
            d = [x for r in runs for x in r["outcome"]["stop"]]
            rows.append([f"`{c}`", *(ms(percentile(d, p)) for p in (50, 95, 99)), f"{sum(x is None for x in d)} of {len(d)}",
                         f"{measure(runs)['bad_audio']:.2%}", f"{sum(sum(r['outcome']['packets']) for r in runs):,}"])
            if c != NEW:
                # Only the message, and not the audio.
                only = lambda r: measure(r) | {"bad_audio": 0}
                v = [verdict(only(records[n, NEW]), only(records[n, c])) for n, _ in nets]
                against.append([f"`{c}`", v.count(1), v.count(-1), v.count(0)])
        out += ["", f"## {title[0].upper() + title[1:]}", "", f"The test's own relay was never more than {relay:.1f} ms late."]
        out += table(["Transport", "Median", "95th percentile", "99th", "Never arrived", "Audio late or lost", "Packets"], rows)
        out += table([f"`{NEW}` against", "Clearly faster", "Clearly slower", "No clear difference"], against)

    out += ["", "# Simulated", "", "## Is the simulation right?", "", "The same load in both. Real / simulated, for the satellite's messages:"]
    rows = []
    for c, r in (("coap-resend", "coap"), ("coap-resend-fast", "fixed-200"), ("coap-repeat", "x33"), (NEW, "chosen")):
        records = olds["up"] | load(RAW / "up")
        d = [x for n, _ in nets for q in records[n, c] for x in q["outcome"]["stop"]]
        s = links["home", "check", r, "all"]
        rows.append([f"`{c}`", *(f"{ms(percentile(d, p))} / {ms(s[k])}" for p, k in ((50, "p50"), (95, "p95"), (99, "p99"))),
                     f"{sum(x is None for x in d) / len(d):.2%} / {int(s['never']) / int(s['messages']):.2%}"])
    out += table(["Transport", "Median", "95th percentile", "99th", "Never arrived"], rows)

    out += ["", "## One connection", "", "A message every 1 to 5 s, over the 48 networks. \"Needless\" copies came after one that was answered."]
    for far, title in (("home", "At home"), ("internet-300", "With 300 ms of internet in between"), ("jump", "The round trip goes from 20 to 800 ms halfway")):
        for l, beside in (("idle", "nothing else"), ("audio", "audio in the same direction")):
            out += ["", f"### {title}, beside {beside}"]
            rows = []
            for r in rules:
                q = links[far, l, r, "all"]
                rows.append([f"`{r}`", *(ms(q[k]) for k in ("p50", "p95", "p99", "p999")), q["never"], f"{float(q['resent']):.3f}", f"{float(q['needless']):.3f}", ms(q["span"])])
            out += table(["Rule", "Median", "95th percentile", "99th", "99.9th", "Never arrived", "Copies for each message", "Needless", "Longest from first to last copy"], rows)

    out += ["", "## 50 devices at once", "", "Each sends 3 messages to a coordinator that holds 8 packets, one after the other. Without the limit of 10 s, except in the last column."]
    for kind, title in (("quick", "5 ms of work for each message"), ("slow", "100 ms of work for each message")):
        rows = []
        for r in rules:
            own, same, late, spread = (crowd[k, 50, s, r] for k, s in ((kind, "own"), (kind, "same"), (kind, "own, 10 s limit"), (kind + "-spread", "own")))
            rows.append([f"`{r}`", ms(own["p95"]), ms(same["p95"]), ms(spread["p95"]), own["packets"], spread["packets"], f"{float(late['failed']):.0%}"])
        out += ["", f"### {title}"]
        out += table(["Rule", "95% ready after", "With the same random numbers in each device", "If they start within 2 s", "Packets for each device", "If they start within 2 s", "Gave up, with the limit"], rows)
    (HERE / "timing.md").write_text("\n".join(out) + "\n")
    print("\n".join(out))


if __name__ == "__main__":
    {"simulate": simulate, "run": run, "report": report}[sys.argv[1]]()
