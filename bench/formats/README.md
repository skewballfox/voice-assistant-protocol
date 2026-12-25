# Protobuf or AsyncAPI for VAP?

This directory compares the two as the source of VAP's contract.

**Decision, 2026-12-23: protobuf.** The main reasons:

- It did at least as well as AsyncAPI in every test here, and better in most.
- Its main gap, call code without gRPC, can be closed with small, general, separate tools. AsyncAPI's main gap is in its specification.
- Its types and code are much smaller on small devices.

**Reconsider if** carrying calls over CoAP or QUIC needs a rule for one specific method, or a rule that only VAP could use. This has only been tested on paper. The choice of transports is separate, and still open.


- [`results/README.md`](results/README.md) has every number. A script makes it.
- This file explains the tests, their limits, and what the numbers cannot show.

## Run it

With [Nix](https://nixos.org/download/), from `bench/`:

```sh
just shell    # every tool, with a pinned version
just formats  # make the results again: about a minute
just verify   # do it again, and fail if any result differs
just test
```

Without Nix, install Rust with the targets `thumbv7em-none-eabihf` and `riscv32imc-unknown-none-elf`, Go 1.24, Node 24, Python 3.13, `uv` and `just`, and set `TARGETS` to both target names. The device sizes will differ with another Rust version.

The first run downloads packages. `just upstream` asks GitHub for new data and needs `gh`. That part changes every day, so `just verify` does not repeat it.

## What is compared

| | Contract | On the network |
|---|---|---|
| **Protobuf** | [`protobuf/`](protobuf/vap/v1alpha1/vap.proto), with limits from Protovalidate | Protobuf |
| **AsyncAPI** | [`asyncapi/vap.yaml`](asyncapi/vap.yaml), with JSON Schema | CBOR or JSON |
| **AsyncAPI + protobuf** | AsyncAPI for the calls, protobuf for the messages. Only tested for mistakes | Protobuf |

Both contracts describe what [four example conversations](conversations/make.py) need: a follow-up question, an interruption, an announcement, and buying coffee with three kinds of approval. **They are test contracts, not the VAP specification.**

| Test | Question | File |
|---|---|---|
| `fields` | Do both contracts have the same fields? Otherwise the rest is not fair | `tools/compare.py` |
| `sizes` | Is every example message valid in both, and how large is it? | `tools/compare.py` |
| `messages` | Are wrong messages refused? | `tools/compare.py` |
| `newer` | Does today's contract accept messages from a newer version? | `tools/compare.py` |
| `mistakes` | Are mistakes in the contract noticed? Are breaking changes noticed? | `tools/compare.py` |
| `generated` | Does generated code work in Go, Python and Rust? | `go/check`, `tools/pydantic_check.py` |
| `overhead` | How large is a whole encrypted packet? | `../core/examples/overhead.rs` |
| `device` | How much flash and RAM do the messages need? | `device/` |

`cargo run --release -- encode`, in `bench/`, measures the processor's work for protobuf, CBOR and JSON.

## What neither format can say

*My judgement, from the turn rules for VAP.* Both formats describe single messages well. Neither can say:

- which message must come first, and which must be last
- that an answer may only follow a question
- that a turn ends when its reply has been played
- that a handler acts only once for each turn
- that a private answer must not be kept

**These need written rules and conformance tests, whichever format is chosen.** The examples here can be the first tests.

## Limits can block later versions

**The contract refuses most additions from a newer version,** although protobuf can read them. `defined_only` refuses a new enum value, and `required` on a `oneof` refuses a new kind of message. `buf breaking` calls a new enum value safe, because it does not look at this.

The real specification needs one of these, which are not built or tested:

- strict checks when sending, and looser ones when receiving
- a contract without these two rules, and a written rule for what a receiver does with something unknown

## What is left to do by hand

### The same for both formats

- carrying calls over CoAP and QUIC
- sending lost audio again, and limiting the sender
- pairing and keys
- the turn rules

### Gaps in the tools

**Size** is my estimate: small is days, medium is weeks, large is months, for one person. **Chance** is my judgement, from the numbers in the results and the threads below.

#### Protobuf

| Gap | How to close it | Size | Upstream change needed? | Chance |
|---|---|---|---|---|
| **No call code without gRPC, on small devices** | A separate crate that uses the hook in `micropb-gen`. [`device/methods.rs`](device/methods.rs) is a small working one | Small | **No.** The hook was [merged in July 2026][micropb-43], and is in version 0.8 | Not needed |
| **No call code without gRPC, on larger devices** | A separate `protoc` plugin for each language. [`go/protoc-gen-go-call`](go/protoc-gen-go-call/main.go) is a small working one | Small for each language | **No.** Plugins are separate programs | Not needed |
| **`micropb` does not read limits from the contract** | A separate crate that reads Protovalidate's rules, and sets `micropb`'s sizes. `device/build.rs` repeats them by hand | Small to medium | Perhaps not. Its settings are public | Good. Its owner merged both changes from outside, but two are too few to be sure |
| **`buf breaking` ignores stricter limits** | A rule in `buf`, or a `buf` plugin | Medium | A plugin needs none | Fair. A member of the project [asked for it][buf-3899], but says that it is not designed yet |

#### AsyncAPI

| Gap | How to close it | Size | Upstream change needed? | Chance |
|---|---|---|---|---|
| **The two directions of a stream are not tied together** | A change to the specification, then the parser, then each generator. Or an `x-` extension, which other tools would ignore | Large | **Yes**, for a general solution | Low. 1 of 31 changes from outside was merged in a year |
| **No binding for CoAP or QUIC** | Two short documents with schemas | Small | **Yes** | Uncertain. 1 of 6 was merged, and 5 are open |
| **No types for small Rust devices** | A new mode in Modelina, or a separate generator | Large | Not for a separate one | Fair at best. 11 of 69 were merged, and 37 closed |
| **Go code loses empty messages, and "one or the other" gives broken Go and Rust** | Fixes in Modelina | Small to medium | **Yes** | Fair. One of these was [reported and closed][modelina-2430], but is still in the version tested here |
| **`@asyncapi/diff` does not judge changes to messages** | Rules for JSON Schema changes | Medium to large | Perhaps not. It accepts custom rules | Unclear. [Raised in 2023][diff-150], and one change from outside in a year |
| **Misspelled limits are accepted** | A strict check of the schema's keywords | Small | No. It can be a separate check | Not needed |

**The main difference:** protobuf's gaps can be closed outside the existing projects. AsyncAPI's largest gap is in the specification itself, so a separate tool cannot close it in a general way.

### How small can a missing tool be, and still be general?

A useful test: **does it work, unchanged, for a contract that has nothing to do with voice?** [`unrelated/library.proto`](unrelated/library.proto) is that contract. Both small generators pass.

| Layer | What it does | General? |
|---|---|---|
| **1. Describe the calls** | For each call: its name, its two message types, and which sides stream. `device/methods.rs`, 28 lines | **Yes** |
| **2. Typed calls** | Functions for the caller, and an interface for the other side, over any transport. `go/protoc-gen-go-call`, 59 lines, and `go/call`, 77 lines | **Yes** |
| **3. Protobuf calls over CoAP, or over QUIC** | How a call becomes packets. It needs its own short specification | **Yes**, if it has no voice rules |
| **4. VAP's rules** | Turns, playback, approval, choosing a satellite | **No.** This belongs in a VAP SDK |

- **The smallest useful tool is layer 1.** With it, a transport can be ordinary generic code.
- **The largest tool that is still general is layer 3.** A setting such as "this message may be lost" fits there, because sensors and games need it too. "This is audio" does not.
- **Keep the layers as separate packages,** so that someone can use layer 2 with another transport.
- **A real tool will be larger than these.** They have no deadlines, no error codes, no way to cancel, and few tests. I expect a few hundred lines for each language, without the transports.

For AsyncAPI, the same tool cannot be general today. It would have to guess which operations belong to one call. The names `in` and `out` in this test contract are our own habit, not part of AsyncAPI.

## Limits of these tests

- **I wrote both contracts,** and know protobuf's tools better. An AsyncAPI expert might write a better one. The `loose` results show how much one choice matters.
- **I chose the mistakes.** The scores compare the tools on these cases only. They are not a measure of overall quality.
- **"Programs that one document describes"** is a fact from the AsyncAPI specification, written into the script. It is not measured.
- **Device sizes come from building, not running.** They do not include stack use or speed. The CBOR and JSON types are hand-written, and use `serde`. Code made for one contract could be smaller.
- **CBOR has field names here,** because JSON Schema has no field numbers. CBOR with numbers is almost as small as protobuf, but AsyncAPI has no standard way to define them.
- **JSON Schema counts characters, not bytes.** That is why it misjudges two audio messages.
- **"Outside" is approximate.** GitHub hides private members of an organization, so some of these people may work for the project. This probably makes `bufbuild` look more open than it is.
- **Rust protobuf code on larger devices** is covered by `encode`, not here.

## Files that are not kept in git

`node_modules`, `.venv`, `gen`, `work`, `go/gen` and `device/target`. `just formats` makes them again.

[micropb-43]: https://github.com/YuhanLiin/micropb/pull/43
[buf-3899]: https://github.com/bufbuild/buf/issues/3899
[modelina-2430]: https://github.com/asyncapi/modelina/issues/2430
[diff-150]: https://github.com/asyncapi/diff/issues/150
