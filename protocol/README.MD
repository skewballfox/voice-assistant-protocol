# VAP version 1: draft specification

**Status: draft, 2026-12-24.** No program implements it yet. It replaces the original specification, which is in the git history.

VAP, the Voice Assistant Protocol, connects the parts of a voice assistant: devices that listen and speak, speech services, and programs that answer. The parts can come from different makers, and be written in any language.

## Documents

| Read this | For | Status |
|---|---|---|
| [GENERAL.MD](GENERAL.MD) | What VAP covers, the roles, and the rules for turns | Draft |
| [CONNECTING.MD](CONNECTING.MD) | Finding a coordinator, versions, abilities, leaving | Draft |
| [SECURITY.MD](SECURITY.MD) | Encryption, pairing, permissions, private data | Requirements: draft. Method: proposal, not reviewed |
| [KEY_OPTIONS.MD](KEY_OPTIONS.MD) | Why P-256 must go, and the options for encryption and pairing | Open decision |
| [SATELLITES.MD](SATELLITES.MD) | Listening and speaking, and the optional layers: keywords, text, own recognizer | Draft |
| [SPEECH_SERVICES.MD](SPEECH_SERVICES.MD) | Keyword detector, recognizer, synthesizer | Draft |
| [HANDLERS.MD](HANDLERS.MD) | Requests, replies, questions, announcements | Draft |
| [TRANSPORT.MD](TRANSPORT.MD) | How protobuf calls travel over CoAP | Provisional, until it is measured |
| [EXTENSIONS.MD](EXTENSIONS.MD) | How extensions work | Draft |
| [Approval](extensions/APPROVAL.MD) | Optional: the coordinator gets approval for handlers | Draft |
| [Handoff](extensions/HANDOFF.MD) | Optional: one handler gives a task to another | Draft |
| [Live conversation](extensions/LIVE_CONVERSATION.MD) | Optional: models that listen while they talk | Experimental |
| [CONFORMANCE.MD](CONFORMANCE.MD) | Examples and checks | Draft |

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

## Terms

| Term | Meaning |
|---|---|
| **Component** | Any program or device that connects to a coordinator |
| **Coordinator** | The component that runs conversations |
| **Satellite** | A device that listens or speaks for the assistant |
| **Handler** | A program that answers requests |
| **Keyword** | A word or phrase that a device detects by itself. A wake word is one kind |
| **Layer** | An optional part of this specification for satellites, with calls of its own |
| **Turn** | One request and its reply |
| **Context** | Named data that VAP passes on without reading |
| **Call** | One use of a protobuf service method, from start to end |
| **CoAP** | A small request and response protocol. All VAP messages use it |
| **QUIC** | An encrypted transport. It can carry CoAP instead of UDP |
| **OSCORE** | Encryption for CoAP messages |

## What changed from the original

| Original | Now |
|---|---|
| Clients and skills | Satellites and handlers, and also speech services |
| Separate registries for clients and skills | One coordinator |
| Skills must register example sentences and intents | Optional. A handler can take plain text |
| Capabilities hold both abilities and data | A description when connecting. Data has its own messages |
| "MsgPack/CBOR", with no schema | Protobuf |
| No encryption | Always encrypted, and both sides prove who they are |
| Notifications of any kind | `Speak`, and `Announce` for handlers |
| A second client that hears the same person gets an error | It gets a part: primary, supporting or released |
| CoAP Observe for requests to skills | The coordinator calls the handler. Observe can skip values |
| "canYouAnswer" | `CanHandle`, optional |
| Images | Outside VAP. A handler can reach a display with another protocol |
| "Wakeword sync" | After version 1. A device can say that it accepts new phrases as text |
| "Log" | Outside VAP |

## Open items

Each has a default in the text. None of them stops a first implementation.

| Question | Default in this draft |
|---|---|
| Is QUIC the right optional transport, or TCP? | QUIC. [What must be measured](TRANSPORT.MD#what-must-be-measured) |
| Is the method for pairing and keys sound, and small enough? | As proposed in [SECURITY.MD](SECURITY.MD). It needs a review, and tests on an ESP32-C3 |
| Is the ESP32-C3 without external RAM the right smallest target? | Yes |
| How long must a handler remember finished turns? | At least the time limit of the request (H23) |
| How long may a sleeping device be silent? | Up to an hour is suggested (C11 to C13) |
| Is one confirmable CoAP message at a time enough? | Yes, but a stop does not wait (X33), and a lost message is sent again after 200 ms or more, and not 2 to 3 seconds (X34) |
| Could the paths `/u` and `/d` clash with others, or should methods have short numbers? | Short paths, and full names |
| Which registered names and numbers are needed? | Placeholders for the "live" option and the QUIC protocol name. CoAP messages have no content format, because none is registered for protobuf |
| Can a sleeping device be called? | No special rule. It must be awake to answer |
| Can the last message of a stream also end it, to save a packet? | No |
| Who decides that someone has finished speaking? | The coordinator, from what any component reports (G19) |
| Are "likely" and "strong" enough for identity? | Yes |
| Can one approval cover similar actions for a short time? | No |
| Are approval checks on if the user has not chosen? | Setup should ask once |
| How do visitors and children fit in? | Not covered |
| Two satellites with different coordinators hear the same person | Not solved in version 1 |

## Before version 1 is final

1. Decide whether version 1 needs QUIC as an optional transport, now that a stop over UDP is as quick (X33). Measure rule X32. [The transport document](TRANSPORT.MD#what-must-be-measured) has the results so far.
2. Build two calls over CoAP: live speech to text, and a request to a handler. If either needs a rule for one method only, or a rule that only VAP could use, reconsider the design.
3. Test pairing, encryption and audio together on an ESP32-C3.
4. Get a security review.
5. Test approval with one voice matcher, spoken confirmation, and two unrelated handlers.
6. Build the conformance tester, and write one client by hand from this text alone.
7. Connect existing speech services with an adapter, and test two very different handlers. One of them should not be a smart home system.
