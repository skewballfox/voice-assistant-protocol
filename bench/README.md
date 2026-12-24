# VAP benchmark

Compares ways to carry live voice between satellites and a registry on a local network, and four message formats.

This replaces nothing yet: the older tests are still in `../benchmarks`.

## Before you start

You need Linux, Rust, `protoc`, and the `ip`, `tc` and `unshare` commands. You do not need root.

The transport tests run on private, emulated networks. They do not change or use your real network. Only `record` and `record-server` use it.

Run all commands from this directory.

## Record your own Wi-Fi

This is optional. [`sweep/`](sweep/README.md) compares the transports on 48 made-up networks instead. A recording shows which of them your home is like. Average loss matters most: QUIC helped only where it was high.

You need two computers on the same network: one on a cable, one on Wi-Fi.

1. On the wired computer, run:

   ```sh
   cargo run --release -- record-server
   ```

   If it has a firewall, allow TCP port 7700 and incoming UDP from the other computer.

2. On the Wi-Fi computer, make one recording in each situation. Each takes 5 minutes.

   ```sh
   cargo run --release -- record 192.168.1.10:7700 --out recordings/far.trace --note "two rooms away"
   ```

   Replace the address with that of the wired computer.

| File name | Situation |
|---|---|
| `good` | Near the access point |
| `far` | Weak signal |
| `busy` | Another device is downloading |
| `burst` | Interference, such as a microwave oven |
| `roam` | Walking between access points |

Use these file names, because the pass marks look for `far`, `busy` and `burst`.

Stop `record-server` when you finish. It has no password.

## Compare the transports

```sh
cargo run --release -- matrix --out results/first \
  --nets clean,file:recordings/far.trace,file:recordings/busy.trace,file:recordings/burst.trace
```

This tests `tcp`, `quic-stream` and `quic-datagram` with the `listen` and `interrupt` workloads. It takes about 20 minutes, and ends with a report. To see the report again, run `cargo run --release -- report results/first`.

Do not use the computer for heavy work meanwhile. The report shows how late the test itself was. If that is more than a few milliseconds, use fewer `--jobs`.

Run `cargo run --release -- matrix --help` for the other candidates, workloads and options.

## Compare the transports on many made-up networks

`just sweep` takes about 12 minutes. [`sweep/README.md`](sweep/README.md) has the method and the results.

You can also make one network yourself, and use it wherever a network name is allowed:

```sh
cargo run --release -- check-network sim:every=700/lasts=100/delay=50/badloss=0.1/loss=0.002/queue=100
```

Times are averages in milliseconds. A setting that you leave out is 0, except `every`, which is 1000.

## Other commands

| Command | What it does |
|---|---|
| `run` | Runs one case |
| `encode` | Compares message formats |
| `sizes` | Shows how much of a Thread frame one audio chunk uses |
| `check-network` | Checks that the emulated network does what it should |
| `check-recorder` | Checks the recorder against an emulated network with wrong clocks |

## How to read the results

- **Late:** arrived more than 200 ms after it was sent.
- **Never:** had not arrived 3 seconds after the audio ended.
- **Percentiles** count lost messages as the slowest, so losing data cannot look good.
- **kB/s sent** includes all headers, in both directions.
- **CPU ms/s** is the processor time used for each second of audio, after connecting. It includes encryption, the kernel's work for that program, and a little work by the test itself, which is the same for every candidate. It depends on the processor's speed, so compare it only within one report.

`encode` counts work instead of time:

- **Instructions** are almost the same on every run. Use them to compare formats.
- **Cycles** are clock ticks. They vary more, but show how hard the instructions were for this processor.

Neither says how long a small device would take. It has a different processor, so measure cycles there.

## Limits

- **The transports' memory use is not measured.** CPU use is for this computer, not for a small device.
- **CoAP starts with keys already shared.** TCP and QUIC make a full secure connection first. So their connection times are not directly comparable.
- **TCP and QUIC use the default settings** of Linux and `quinn`, except that TCP sends small messages at once.
- **A replayed network does not react** to what a candidate sends. The built-in `busy` network does: it has a real queue and other traffic. Its speed is a guess.
- **A lost recording packet** drops one packet in the replay. Several in a row drop everything in that time.
- **The OSCORE code is for tests only.** It matches the official test vectors, but it does not save its counters, so it must not protect real devices.

## Protobuf or AsyncAPI?

[`formats/`](formats/README.md) compares them as the source of the contract: mistakes noticed, sizes, generated code, and flash and RAM on small devices. `just formats` runs it. `just shell` starts a shell with pinned tools for all benchmarks.

## Code

- `core`: CoAP, OSCORE and selective resend, without the standard library or a heap, so a board can use it too. A receiver can limit how far ahead the sender may send. No workload uses this yet.
- `messages`: the test messages in protobuf. `micropb` generates types from them that need no heap. A largest size for every field is set in `build.rs`.
- `harness`: everything else.
