"""Does the best transport depend on what home Wi-Fi is really like? Tests many made-up networks, and not one "realistic" one.

`run` tests them and keeps the raw data in ../results/sweep. `report` writes results.json and tables.md from it.
Only the standard library is needed.
"""

import json
import math
import random
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
RAW = HERE.parent / "results/sweep"
NETWORKS, REPEATS, SECONDS, JOBS = 48, 2, 40, 24
CANDIDATES = ["tcp", "quic-datagram", "coap-resend", "coap-resend-fast"]
PAIRS = [("quic-datagram", "tcp"), ("quic-datagram", "coap-resend"), ("coap-resend", "tcp"), ("coap-resend-fast", "coap-resend")]
LATE_MS = 200  # As in report.rs.

# The rule, fixed after short pilots of the equipment and before the first full run. A difference counts only if it is at least a factor of two, as in the pass marks of the
# plan, and large enough to notice: half a percent of the audio, or 50 ms for a stop.
FACTOR, MIN_AUDIO, MIN_STOP_MS = 2, 0.005, 50

# The range of each setting. Small values are as likely as large ones (a logarithmic scale). The README says where they come from.
RANGES = {"every": (20, 10_000), "lasts": (5, 500), "delay": (1, 300), "badloss": (0.01, 0.6), "loss": (0.0001, 0.02), "queue": (20, 500)}


def halton(i, base):
    """Spreads the networks evenly over all settings. Always gives the same ones."""
    f, r = 1, 0
    while i:
        f /= base
        r += f * (i % base)
        i //= base
    return r


def networks():
    out = []
    for i in range(1, NETWORKS + 1):
        s = {k: a * (b / a) ** halton(i + 20, base) for (k, (a, b)), base in zip(RANGES.items(), (2, 3, 5, 7, 11, 13))}
        # Other traffic fills the queue in half of them.
        s["queue"] = s["queue"] if i % 2 else 0
        out.append({k: float(f"{v:.3g}") for k, v in s.items()})
    return out


def name(s):
    return "sim:" + "/".join(f"{k}={v:g}" for k, v in s.items())


def round_trip(s):
    """The delay there and back that a ping would see without other traffic: median, 90th and 99th percentile."""
    r = random.Random(1)
    share = s["lasts"] / (s["lasts"] + s["every"])
    one = lambda: 1.5 + r.expovariate(1)
    v = sorted(one() + one() + (2 * r.expovariate(1 / s["delay"]) if r.random() < share else 0) for _ in range(20_000))
    return [round(v[int(len(v) * p)], 1) for p in (0.5, 0.9, 0.99)]


def run():
    if RAW.exists():
        sys.exit(f"{RAW} already exists. Move it away to run the sweep again.")
    nets = [name(s) for s in networks()]
    subprocess.run([HERE.parent / "target/release/vap-bench", "matrix", "--candidates", ",".join(CANDIDATES), "--workloads", "interrupt", "--nets",
                    ",".join(nets), "--repeats", str(REPEATS), "--seconds", str(SECONDS), "--jobs", str(JOBS), "--out", RAW],
                   check=True, stdout=subprocess.DEVNULL)


def percentile(v, p):
    """Messages that never arrived count as the slowest."""
    v = sorted(math.inf if x is None else x for x in v)
    return v[max(math.ceil(p / 100 * len(v)), 1) - 1]


def measure(records):
    audio = [x for r in records for x in r["outcome"]["down"]]
    stop = [x for r in records for x in r["outcome"]["stop"]]
    return {"bad_audio": sum(x is None or x > LATE_MS for x in audio) / len(audio), "stop_p95": percentile(stop, 95), "stop_p99": percentile(stop, 99),
            "stops": len(stop), "chunks": len(audio)}


def verdict(a, b):
    """1 if `a` is clearly better than `b`, -1 if it is clearly worse, 0 if neither, and 2 if each wins one."""
    def one(x, y, least):
        better = lambda p, q: q - p >= least and p * FACTOR <= q
        return 1 if better(x, y) else -1 if better(y, x) else 0
    v = {one(a["bad_audio"], b["bad_audio"], MIN_AUDIO), one(a["stop_p95"], b["stop_p95"], MIN_STOP_MS)}
    return 2 if {1, -1} <= v else 1 if 1 in v else -1 if -1 in v else 0


def group(s):
    """A study of 47,000 devices on one campus found 3, 20 and 250 ms for the median, 90th and 99th percentile."""
    _, p90, p99 = round_trip(s)
    return ("ordinary" if p90 <= 20 and p99 <= 250 else "poor") + (", busy" if s["queue"] else "")


def report():
    records = {}
    relay = 0
    for p in RAW.glob("*.json"):
        r = json.loads(p.read_text())
        relay = max(relay, r["outcome"]["relay_late_ms"])
        records.setdefault((r["case"]["net"], r["case"]["candidate"]), []).append(r)
    rows = []
    for s in networks():
        got = {c: records[name(s), c] for c in CANDIDATES}
        assert all(len(v) == REPEATS for v in got.values()), "some runs are missing"
        m = {c: measure(v) for c, v in got.items()}
        # Is the difference larger than the difference between two runs?
        split = {pair: [verdict(measure([a]), measure([b])) for a, b in zip(*(sorted(got[c], key=lambda r: r["case"]["repeat"]) for c in pair))]
                 for pair in PAIRS}
        rows.append({"settings": s, "group": group(s), "round_trip_ms": round_trip(s), "measured": m,
                     "verdicts": {f"{a} against {b}": verdict(m[a], m[b]) for a, b in split}, "each_repeat": {f"{a} against {b}": v for (a, b), v in split.items()}})
    pooled = {}
    for g in ["all", *sorted({r["group"] for r in rows})]:
        nets = [name(r["settings"]) for r in rows if g in ("all", r["group"])]
        pooled[g] = {"networks": len(nets)} | {c: measure([x for n in nets for x in records[n, c]]) for c in CANDIDATES}
    clean = lambda x: {k: clean(v) for k, v in x.items()} if isinstance(x, dict) else [clean(v) for v in x] if isinstance(x, list) else (
        "never" if x == math.inf else round(x, 5) if isinstance(x, float) else x)
    (HERE / "results.json").write_text(json.dumps(clean({"relay_late_ms": relay, "pooled": pooled, "networks": rows}), indent=1) + "\n")
    show = lambda v: "never" if v == math.inf else f"{v:.0f} ms"
    out = [f"{len(rows)} networks, {len(rows) * REPEATS * len(CANDIDATES)} runs of {SECONDS} seconds. The test's own relay was never more than {relay:.1f} ms late.", "",
           "| Networks | Number | Transport | Audio late or lost | Stop: 95th percentile | 99th percentile |", "|---|---|---|---|---|---|"]
    for g, p in pooled.items():
        for c in CANDIDATES:
            out.append(f"| {g} | {p['networks']} | `{c}` | {p[c]['bad_audio']:.2%} | {show(p[c]['stop_p95'])} | {show(p[c]['stop_p99'])} |")
    out += ["", "| Compared | Networks | First is clearly better | Second is clearly better | Each wins one | No clear difference |", "|---|---|---|---|---|---|"]
    for pair in rows[0]["verdicts"]:
        for g in pooled:
            v = [r["verdicts"][pair] for r in rows if g in ("all", r["group"])]
            out.append(f"| {pair.replace(' against ', ', ')} | {g} | {v.count(1)} | {v.count(-1)} | {v.count(2)} | {v.count(0)} |")
    (HERE / "tables.md").write_text("\n".join(out) + "\n")
    print("\n".join(out))


if __name__ == "__main__":
    {"run": run, "report": report, "networks": lambda: [print(name(s), group(s), round_trip(s)) for s in networks()]}[sys.argv[1]]()
