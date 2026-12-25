# Results: protobuf and AsyncAPI for VAP

Made by `just formats`. Do not edit. [`../README.md`](../README.md) explains the tests and their limits.

## The contracts

Both describe the same 40 types, 95 fields and 9 calls. The script checks this.

|  | Protobuf | AsyncAPI |
|---|---|---|
| Lines, without comments | 287 | 339 |
| Bytes | 9,604 | 15,567 |
| Calls whose two directions are tied together | 9 of 9 | 3 of 9 |
| Programs that one document describes | all | one |

## Mistakes in the contract

Does the official checker notice? `buf lint` for protobuf, and the AsyncAPI parser. The last column is AsyncAPI with protobuf inside it.

| Mistake | Protobuf | AsyncAPI | AsyncAPI + protobuf |
|---|---|---|---|
| A field with a type that does not exist | yes | yes | yes |
| A call with a message that does not exist | yes | yes | n/a |
| A misspelled limit | yes | **no** | n/a |
| A misspelled basic type | yes | yes | yes |
| A text limit on a number | yes | **no** | n/a |
| A smallest length above the largest | yes | **no** | n/a |
| Two fields with the same name | yes | yes | yes |
| Two fields with the same number | yes | cannot happen | yes |
| Two calls with the same name | yes | yes | n/a |
| A misspelled direction | yes | yes | n/a |
| A required field that does not exist | cannot happen | **no** | n/a |
| A condition on a field that does not exist | yes | **no** | n/a |
| **Noticed** | 11 of 11 | 6 of 11 |  |

## Changes between versions

Does the official tool judge the change correctly? `buf breaking`, and `@asyncapi/diff`.

| Change | Breaks old programs | Protobuf | AsyncAPI |
|---|---|---|---|
| Remove a field | yes | yes | **no** |
| Rename a field | yes | yes | **no** |
| Change a field's type | yes | yes | **no** |
| Remove an enum value | yes | yes | **no** |
| Remove a call | yes | yes | yes |
| Reverse or change a call's direction | yes | yes | yes |
| Make a limit stricter | yes | **no** | **no** |
| Add an optional field | no | yes | yes |
| Add an enum value | no | yes | yes |
| **Correct** |  | 8 of 9 | 4 of 9 |

## Wrong messages

Does a validator that reads only the contract judge the message correctly? `protovalidate`, and JSON Schema.

| Message | Should be | Protobuf | AsyncAPI |
|---|---|---|---|
| A correct message | accepted | yes | yes |
| Two kinds in one message | refused | yes | yes |
| No kind at all | refused | yes | yes |
| Text and audio input together | refused | yes | yes |
| No turn | refused | yes | yes |
| Turn number 0 | refused | yes | yes |
| Unknown outcome | refused | yes | yes |
| Text that is too long | refused | yes | yes |
| 1,025 bytes of audio | refused | yes | **no** |
| Audio that is not base64 | refused | yes | **no** |
| A number where text should be | refused | yes | yes |
| Sample rate of 1 Hz | refused | yes | yes |
| Data name without an owner | refused | yes | yes |
| A primary satellite with no turn | refused | yes | yes |
| A released satellite with a turn | refused | yes | yes |
| A field from a newer version | accepted | yes | yes |
| **Correct** |  | 16 of 16 | 14 of 16 |

## Messages from a newer version

Does a receiver with today's contract accept a message with something added? Only protobuf was tested. Protobuf itself reads all of these. The limits, checked by `protovalidate`, refuse some.

| What is new | Accepted | Why not |
|---|---|---|
| Nothing new | yes |  |
| A new plain field | yes |  |
| A new enum value: a way to start listening | **no** | value must be one of the defined enum values |
| A new enum value: an audio format | **no** | value must be one of the defined enum values |
| A new enum value: how a handler ends | **no** | value must be one of the defined enum values |
| A new kind of message from a satellite | **no** | exactly one field is required in oneof |
| A new kind of message from a handler | **no** | exactly one field is required in oneof |

## Bytes for each conversation

AsyncAPI does not choose an encoding, so CBOR and JSON are both shown. Packet headers are not included.

| Conversation | Control messages | Protobuf | CBOR | JSON | Audio messages | Protobuf | CBOR | JSON |
|---|---|---|---|---|---|---|---|---|
| 1-follow-up | 23 | 548 | 1,263 | 1,577 | 280 | 17,920 | 21,000 | 28,280 |
| 2-interruption | 38 | 1,144 | 2,203 | 2,692 | 1600 | 103,640 | 123,720 | 167,180 |
| 3-announcement | 5 | 104 | 252 | 315 | 400 | 26,000 | 31,200 | 42,200 |
| 4a-coffee-pin | 27 | 671 | 1,508 | 1,906 | 730 | 47,140 | 56,010 | 75,620 |
| 4b-coffee-approval | 29 | 801 | 1,775 | 2,223 | 825 | 53,340 | 63,495 | 85,755 |
| 4c-coffee-checks-off | 18 | 430 | 990 | 1,240 | 290 | 18,700 | 22,170 | 29,920 |

## One packet with 20 ms of audio

60 bytes of Opus, over CoAP with OSCORE. IP and UDP headers are not included.

|  | Message | Packet |
|---|---|---|
| audio alone | 60 | 90 |
| protobuf | 64 | 94 |
| cbor | 75 | 105 |
| json | 101 | 131 |

## A satellite's messages on a small processor

Built with rustc 1.92.0 (ded5c06cf 2025-12-08), for size. Not run. Protobuf's types are generated. The others were written by hand.

**thumbv7em-none-eabihf**

|  | Added flash, bytes | RAM for one `ListenDown` | RAM for one `SpeakDown` |
|---|---|---|---|
| protobuf | 4,836 | 520 | 1032 |
| cbor | 15,588 | 520 | 1032 |
| json | 25,378 | 520 | 1032 |
| oscore | 11,884 |  |  |

`oscore` is encryption, for comparison. It also needs 752 bytes of RAM for each connection.

**riscv32imc-unknown-none-elf**

|  | Added flash, bytes | RAM for one `ListenDown` | RAM for one `SpeakDown` |
|---|---|---|---|
| protobuf | 5,409 | 520 | 1032 |
| cbor | 18,476 | 520 | 1032 |
| json | 27,800 | 520 | 1032 |
| oscore | 18,152 |  |  |

`oscore` is encryption, for comparison. It also needs 752 bytes of RAM for each connection.

## Generated code

Does the code keep every example message, after reading and writing it? `loose` is the AsyncAPI contract without the rule "text or audio, not both".

|  | Protobuf | AsyncAPI | AsyncAPI, loose |
|---|---|---|---|
| Go | 175 of 175 | 157 of 175 | 164 of 175 |
| Python | 175 of 175 | 175 of 175 | 175 of 175 |
| Rust, standard library | not tested here | does not compile (13 errors) | compiles |
| Rust, small device | tested by `just test` | does not compile (217 errors) | does not compile (196 errors) |

Go examples that changed, even in the loose form:

- `ListenDown`: `{"stop": {}} became {} (<nil>)`
- `SpeakDown`: `{"stop": {}} became {} (<nil>)`
- `SynthesizeIn`: `{"stop": {}} became {} (<nil>)`

## How large is the missing tool?

Lines of code, without empty lines. These generators were written for this test, and also work for `unrelated/library.proto`.

|  | Lines |
|---|---|
| go/protoc-gen-go-call | 59 |
| device/methods.rs | 28 |
| go/call/call.go | 77 |
| generated call code | 100 |
| generated protobuf types, Go | 3,031 |
| generated asyncapi types, Go | 562 |
| satellite types written by hand, Rust | 88 |

| Check | Result |
|---|---|
| The generated call code carries real calls, in Go | yes |
| It compiles for the unrelated contract, in Go | yes |

## How projects treat changes from outside

Pull requests from 2025-12-23 to 2026-12-23, at most the 400 newest. Accounts with "bot" in the name are left out. "Outside" is anyone whom GitHub does not list as an owner, member or collaborator. `protobuf` and `protobuf-go` merge in another system, so GitHub shows their changes as closed.

| Project | From outside | Merged | Closed | Open | Median days to merge | Days since last commit |
|---|---|---|---|---|---|---|
| YuhanLiin/micropb | 2 | 2 | 0 | 0 | 5.6 | 11 |
| tokio-rs/prost | 49 | 7 | 8 | 34 | 24.0 | 41 |
| protocolbuffers/protobuf | 42 | unknown | unknown | 37 | unknown | 0 |
| protocolbuffers/protobuf-go | 18 | unknown | unknown | 10 | unknown | 0 |
| bufbuild/buf | 158 | 135 | 18 | 5 | 0.3 | 0 |
| bufbuild/protovalidate | 34 | 25 | 4 | 5 | 0.4 | 13 |
| asyncapi/spec | 31 | 1 | 24 | 6 | 22.6 | 29 |
| asyncapi/bindings | 6 | 1 | 0 | 5 | 0.2 | 29 |
| asyncapi/modelina | 69 | 11 | 37 | 21 | 3.1 | 29 |
| asyncapi/generator | 171 | 76 | 87 | 8 | 6.2 | 2 |
| asyncapi/diff | 1 | 1 | 0 | 0 | 3.1 | 29 |
| asyncapi/parser-js | 52 | 5 | 19 | 28 | 38.4 | 29 |
