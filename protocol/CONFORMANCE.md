# Conformance

An implementation conforms if it follows every MUST rule for its roles. SDKs are optional: only what crosses the network matters.

**Status:** the examples and a checker for them exist. A tester that talks to a real implementation does not exist yet.

## Rules by role

Each rule has a letter and a number. The letter shows the document.

| Rules | Document | Who must follow them |
|---|---|---|
| G | [GENERAL.md](GENERAL.md) | Everyone. The rules for several coordinators and for adapters apply only to those |
| C | [CONNECTING.md](CONNECTING.md) | Everyone |
| P | [SECURITY.md](SECURITY.md) | Everyone |
| X | [TRANSPORT.md](TRANSPORT.md) | Everyone, but the part about Unix sockets only if they are supported |
| S | [SATELLITES.md](SATELLITES.md) | Satellites and coordinators |
| V | [SPEECH_SERVICES.md](SPEECH_SERVICES.md) | Speech services and coordinators |
| H | [HANDLERS.md](HANDLERS.md) | Handlers and coordinators |
| E | [EXTENSIONS.md](EXTENSIONS.md) | Everyone who uses or writes an extension |
| A | [APPROVAL.md](extensions/APPROVAL.md) | Only with that extension |
| T | [HANDOFF.md](extensions/HANDOFF.md) | Only with that extension |
| L | [LIVE_CONVERSATION.md](extensions/LIVE_CONVERSATION.md) | Only with that extension |

## Examples

[`examples/`](examples) has complete conversations, with one message on each line. [`make.py`](examples/make.py) writes them, and explains the format. They are examples of correct behaviour, and not the only correct behaviour.

| Example | Shows | Rules |
|---|---|---|
| `0-connecting` | Versions, an extension that only one side has, a description, formats, a setting, keywords, leaving | C6, C8, C14, C17, C21, G36, G39, P21, S24, S30, S33, S43, E2 |
| `1-follow-up` | Two satellites hear one request. Then a second turn in the same conversation | S7, S8, G13, G18, H11 |
| `2-interruption` | The person interrupts a reply that was already complete | G13, S17, V10, H11 |
| `2b-interrupted-order` | The person interrupts while the handler is acting. The action goes on | H12, H39, S18, X33 |
| `2c-cancelled-too-late` | A time limit ends, but part of the action was done | H21, H40, H41 |
| `2d-never-mind` | The person cancels while speaking, so no handler gets a request | S35, S36 |
| `2e-cancelled-while-thinking` | The person presses the button before the reply | S34, H40, H42 |
| `3-announcement` | A timer, stopped with a button | S3, H24 |
| `3b-announcement-answered` | "Five more minutes", as an answer to an announcement | H28, S19 |
| `4a-coffee-pin` | The handler gets approval itself, with a private answer | G16, H14, H15, S15, V6 |
| `4b-coffee-approval` | The approval extension, with a voice match and a spoken "yes" | E4, A4, A7, A9 |
| `4c-coffee-checks-off` | The user turned approval off | A14, H16 |
| `4d-coffee-no-extension` | Nothing can provide the approval | G12, H17 |
| `4e-coffee-not-an-answer` | The person says something else | H9 |
| `4f-private-balance` | A private reply on a screen and aloud. The question after it is private too | H43, H45, S40, V15 |
| `5-lost-handler` | The handler disappears after it got the request, and returns | G3, G15, G21, H22 |
| `5b-forgetful-handler` | The handler restarts, and does not know what it did | G21, H22 |
| `6-report-keyword` | A keyword without audio | S25 |
| `7-not-addressed` | Speech that was not meant for the assistant | G14, H8 |
| `8-own-recognizer` | Text from the satellite, another way to start, and a room that the coordinator attaches | S14, G5, G7 |
| `9-not-mine` | A script does nothing, and a language model answers. Both get the same request | G2, H8, H19 |
| `10-broadcast` | A chime and a text on every other satellite. The confirmation is a sound, or text on a screen. Then someone replies from another room | H7, H28, H31, H32 |
| `11-expected-answer` | A recognizer gets phrases. A handler asks first, and says which answers it expects | C19, H28, H36, V12 |
| `12-two-meanings` | One request with two meanings | H34, H35 |
| `13-handoff` | A cinema handler gives a task to a taxi handler, and goes on afterwards | T1, T2, T3 |
| `14-supporting-satellite` | Two satellites send audio. The person walks away from the first, and the second takes over | S7, S8, S9 |
| `15-no-keyword-detection` | A satellite starts when it hears speech, and the coordinator finds the keyword. The first time, there is none | S6, S37, S38, S39 |
| `16-ceiling-microphone` | A satellite that can only listen, and a partner that shows and speaks for it | S33, S48, S49, S51 |

## Checks

From this directory:

```sh
just check
```

This checks that:

- the contract follows the style rules, and generates code
- every example message follows the limits, and the main rules about order
- wrong versions of the examples are refused
- a receiver accepts messages with additions from a later version (G9, G10)
- every enum says what to do with an unknown value
- no core message of a satellite is larger than its recorded size (G32), and the core does not need a layer (G33)
- the names, links and rule numbers in the documents are right

## What a tester must also cover

Examples cannot show these. A tester needs to act as the other side, and cause them:

- lost, repeated and late packets, and a limit on the sender (X rules)
- a lost connection at every step of a turn (G21, H22, H23)
- a wrong key, a removed pairing, and an attempt without encryption (P1, P6, P8)
- a component without permission (C18, H2, H24), also to listen after an announcement, or when it hears speech (S37)
- a device that is paired again with the same key, and with a new key (P23, P24), and two keys with one identity (P21)
- a stop that arrives before its `Speak`, and one that arrives twice (S18, X33)
- a `CancelTurn` that arrives before `Assigned`, or just after the handler's ending (S36, H42)
- a "stop" while the network is down (S1, S3, S26)
- a coordinator that is gone when a person speaks, while they speak, and while the satellite waits for the reply, and one that answers but never sends `Assigned` (S41 to S46)
- a satellite that can only listen, whose partner is lost before and while it listens (S48, S50)
- a slow handler, which must not cause the sign (S44)
- two simulated satellites that both hear a keyword, one of which is released, and then a change of parts (S7, S8)
- a Unix socket that is full, closes during a call, or is missing (X43, X44, C27)
- a request that comes back to the same coordinator (G24)
- a private turn while logs are on (H44), and one with no allowed synthesizer (H45)

One client should be written by hand, from this specification alone. An error in a generator would otherwise reach every language unnoticed.
