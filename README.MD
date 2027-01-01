# VAP: Voice Assistant Protocol

A protocol that connects the parts of a voice assistant: devices that listen and speak, speech services, and programs that answer.

**Version 1 is a draft.** Start with [`protocol/README.MD`](protocol/README.MD).

## What is here

| Directory | What it has | Follows |
|---|---|---|
| [`protocol`](protocol/README.MD) | The draft specification, its protobuf contract, and example conversations | Version 1 draft |
| [`bench`](bench/README.md) | Benchmarks for transports and message formats, with the results behind the design | Version 1 draft |
| `vap-*` | Rust and Python programs and libraries, described below | **The original protocol** |
| `api` | An OpenAPI file for the client registry | **The original protocol** |
| [`benchmarks`](benchmarks/README.MD) | Earlier benchmarks. `bench` replaces them | The original protocol |

**No program here implements the draft yet.** The original specification is in the git history, at commit `7b764ed`.

## Programs for the original protocol

### Important
* `vap-skill-register`: The Rust-based skill register itself.
* `vap-skill-framework`: A library for writing Rust-based skills.
* `vap-client-register`: The Rust-based client register itself.
* `vap-python-skill`: An example Python skill. Python.

### Auxiliary
* `vap-common-client`: Structures and functions common for the clients themselves and the client registry.
* `vap-common`: Structures and functions common to both clients and skills.
* `vap-common-skill`: Structures and functions common for the skill themselves and the skill registry.
