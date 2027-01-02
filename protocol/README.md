# VAP version 1: draft specification

**Status: draft, 2026-12-24.** A [Rust SDK](https://github.com/skewballfox/vap-sdks) is being built against it. It is not compatible with the [original protocol](https://github.com/secretsauceai/voice-assistant-protocol).

VAP, the Voice Assistant Protocol, connects the parts of a voice assistant. **Satellites** listen and speak, **speech services** turn speech into text and back, and **handlers** answer. A **coordinator** runs the conversation between them. The parts can come from different makers, and be written in any language.

Start with [GENERAL.md](GENERAL.md), which explains the roles and the terms.

## Documents

| Read this | For | Status |
|---|---|---|
| [GENERAL.md](GENERAL.md) | What VAP covers, the roles, and the rules for turns | Draft |
| [CONNECTING.md](CONNECTING.md) | Finding a coordinator, versions, abilities, leaving | Draft |
| [SECURITY.md](SECURITY.md) | Encryption, pairing, permissions, private data | Requirements: draft. Method: proposal, not reviewed |
| [SATELLITES.md](SATELLITES.md) | Listening and speaking, and the optional layers: keywords, text, own recognizer | Draft |
| [SPEECH_SERVICES.md](SPEECH_SERVICES.md) | Keyword detector, recognizer, synthesizer | Draft |
| [HANDLERS.md](HANDLERS.md) | Requests, replies, questions, announcements | Draft |
| [TRANSPORT.md](TRANSPORT.md) | How protobuf calls travel over CoAP | Provisional, until it is measured |
| [EXTENSIONS.md](EXTENSIONS.md) | How extensions work | Draft |
| [Approval](extensions/APPROVAL.md) | Optional: the coordinator gets approval for handlers | Draft |
| [Handoff](extensions/HANDOFF.md) | Optional: one handler gives a task to another | Draft |
| [Live conversation](extensions/LIVE_CONVERSATION.md) | Optional: models that listen while they talk | Experimental |
| [CONFORMANCE.md](CONFORMANCE.md) | Examples and checks | Draft |
| [ROADMAP.md](ROADMAP.md) | Open questions, and the steps to version 1 | |

**The reasons and measurements behind the design are in [`research/`](../research/README.md).** They contain no rules.

**The messages are in [`proto/`](proto).** The protobuf files define what is sent, and the documents say what it means and when to send it. If they disagree, that is an error in the specification. Other repositories take the files from [`vap-proto`](https://github.com/skewballfox/vap-proto). They are changed only here, and `just push-proto` sends them there.

## What you can build from it

The contract is standard protobuf, so existing generators make the message types for most languages. The limits use [Protovalidate](https://github.com/bufbuild/protovalidate). You do not need an SDK, and you do not need gRPC.

VAP does not have its own code generator. What is missing, such as call code for CoAP, should be general tools that other projects can use too.

## How to read the rules

- **MUST** and **MUST NOT** mean that others will fail to work with you if you do not follow the rule.
- **SHOULD** means that you need a good reason not to follow it.
- **MAY** means that it is your choice.
- Each rule has a number, such as G15, so that tests can refer to it.

The specification covers only what the other side can observe. Timings, algorithms and scores are the choice of each implementation, unless a rule says otherwise.
