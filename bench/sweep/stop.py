"""Is a stop quick enough with rule X33? Uses the networks, the measures and the rule of sweep.py.

`run` keeps the raw data in ../results/stop. `report` writes stop.json and stop.md from it.
Stops from the satellite (as in CancelTurn) are compared with the raw data of the sweep, so run that first.
"""

import json
import math
import subprocess
import sys

import sweep
from sweep import HERE, REPEATS, SECONDS, group, measure, name, networks, verdict

RAW = HERE.parent / "results/stop"
OLD = HERE.parent / "results/sweep"
NEW = "coap-repeat"
OTHERS = ["quic-datagram", "coap-resend-fast"]
# Two at once, with the same number of rounds. Together 48 runs at a time. The report shows whether the test's own relay kept up.
PARTS = {"down": ("interrupt-down", [*OTHERS, NEW], 36), "up": ("interrupt", [NEW], 12)}


def run():
    if RAW.exists():
        sys.exit(f"{RAW} already exists. Move it away to run this again.")
    RAW.mkdir(parents=True)
    nets = ",".join(name(s) for s in networks())
    running = [subprocess.Popen([HERE.parent / "target/release/vap-bench", "matrix", "--candidates", ",".join(c), "--workloads", w, "--nets", nets,
                                 "--repeats", str(REPEATS), "--seconds", str(SECONDS), "--jobs", str(jobs), "--out", RAW / part], stdout=subprocess.DEVNULL)
               for part, (w, c, jobs) in PARTS.items()]
    if any([p.wait() for p in running]):
        sys.exit("some runs failed")


def load(path):
    out = {}
    for p in path.glob("*.json"):
        r = json.loads(p.read_text())
        out.setdefault((r["case"]["net"], r["case"]["candidate"]), []).append(r)
    return out


def report():
    down, up = load(RAW / "down"), load(RAW / "up")
    relay = max(r["outcome"]["relay_late_ms"] for d in (down, up) for v in d.values() for r in v)
    old = load(OLD)
    up |= {k: v for k, v in old.items() if k[1] in OTHERS}
    nets = [(name(s), group(s)) for s in networks()]
    groups = ["all", *sorted({g for _, g in nets})]
    show = lambda v: "never" if v == math.inf else f"{v:.0f} ms"
    out = [f"48 networks, {REPEATS} runs of {SECONDS} seconds for each line and network. The test's own relay was never more than {relay:.1f} ms late.", ""]
    data = {"relay_late_ms": relay}
    for way, records, title in (("down", down, "Stops from the coordinator, with the audio (`StopSpeaking`)"), ("up", up, "Stops from the satellite, against the audio (`CancelTurn`)")):
        assert all(len(records[n, c]) == REPEATS for n, _ in nets for c in (*OTHERS, NEW)), "some runs are missing"
        out += [f"## {title}", "", "| Networks | Number | Transport | Median | 95th percentile | 99th | Never arrived | Audio late or lost | Packets |", "|---|---|---|---|---|---|---|---|---|"]
        for g in groups:
            chosen = [n for n, x in nets if g in ("all", x)]
            for c in (*OTHERS, NEW):
                rs = [r for n in chosen for r in records[n, c]]
                stops = [x for r in rs for x in r["outcome"]["stop"]]
                m = measure(rs) | {"stop_p50": sweep.percentile(stops, 50), "never": sum(x is None for x in stops), "packets": sum(sum(r["outcome"]["packets"]) for r in rs)}
                data.setdefault(way, {}).setdefault(g, {})[c] = {k: "never" if v == math.inf else round(v, 5) for k, v in m.items()}
                out.append(f"| {g} | {len(chosen)} | `{c}` | {show(m['stop_p50'])} | {show(m['stop_p95'])} | {show(m['stop_p99'])} | {m['never']} of {m['stops']} | {m['bad_audio']:.2%} | {m['packets']:,} |")
        out += ["", f"| `{NEW}` against | Networks | Clearly better | Clearly worse | Each wins one | No clear difference | Stop clearly faster | Stop clearly slower |", "|---|---|---|---|---|---|---|---|"]
        for c in OTHERS:
            for g in groups:
                pairs = [(measure(records[n, NEW]), measure(records[n, c])) for n, x in nets if g in ("all", x)]
                v = [verdict(a, b) for a, b in pairs]
                same = lambda m, o: m | {"bad_audio": o["bad_audio"]}
                s = [verdict(same(a, b), b) for a, b in pairs]
                out.append(f"| `{c}` | {g} | {v.count(1)} | {v.count(-1)} | {v.count(2)} | {v.count(0)} | {s.count(1)} | {s.count(-1)} |")
                data[way].setdefault("verdicts", {}).setdefault(c, {})[g] = {"better": v.count(1), "worse": v.count(-1), "each": v.count(2), "same": v.count(0), "stop_faster": s.count(1), "stop_slower": s.count(-1)}
        out.append("")
    (HERE / "stop.json").write_text(json.dumps(data, indent=1) + "\n")
    (HERE / "stop.md").write_text("\n".join(out))
    print("\n".join(out))


if __name__ == "__main__":
    {"run": run, "report": report}[sys.argv[1]]()
