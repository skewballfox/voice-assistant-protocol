# General rules

This document says what VAP covers, which roles exist, and the rules that apply to all of them. [README.md](README.md#how-to-read-the-rules) explains how to read the rules.

## What VAP covers

VAP covers a spoken conversation: from someone speaking, to passing on the request, to playing the reply.

| Part | In VAP? |
|---|---|
| Audio, keywords, speech services and satellites | Yes |
| Running the conversation: turns, interruptions, choosing a satellite | Yes |
| Passing a request to a handler, and its reply | Yes, the exchange only |
| Understanding a request, and acting on it | No |
| Lights, sensors, rooms, timers, user accounts, music, firmware updates | No |
| Showing something on a display, except the text of a reply on the satellite that answers | No. This is the handler's job |

VAP assumes nothing about the systems around it. It does not depend on any product, smart home system or language model.

## Roles

**Two main roles** take part in the whole conversation:

| Role | What it does |
|---|---|
| **Satellite** | Captures speech and plays replies. It can lack a microphone or a speaker. One that can only listen needs a partner (S48) |
| **Coordinator** | Runs conversations. It chooses which satellites and services to use |

**Four services** each do one job when the coordinator asks:

| Service | What it does |
|---|---|
| **Keyword detector** | Finds keywords in audio |
| **Recognizer** | Turns speech into text |
| **Synthesizer** | Turns text into speech |
| **Handler** | Takes a request and gives a reply |

- **Roles are not programs.** One program can have several roles. Only the coordinator is always needed.
- **A service can be in the satellite, in the coordinator, or in a program of its own.** VAP defines messages for it only when it is reached over the network.
- **The handler is the boundary of VAP.** VAP does not know what a handler does with a request.
- **A component** is any program or device that connects to a coordinator.

Rules:

- **G1.** Services MUST talk only to the coordinator, and never through VAP to each other or to a satellite. The coordinator MUST NOT tell one service which others exist.
- **G2.** The coordinator chooses the satellite, the services and the handler. VAP does not say how.

## One conversation

Someone in the kitchen says "Hey assistant, turn off the lights". The satellite detects the keyword by itself. Everything is already [paired and connected](CONNECTING.md).

```mermaid
sequenceDiagram
    actor P as Person
    participant S as Satellite
    participant C as Coordinator
    participant R as Recognizer
    participant H as Handler
    participant Y as Synthesizer
    P->>S: "Hey assistant, turn off the lights"
    S->>C: Listen: start, then audio
    C->>S: You are the primary satellite
    C->>R: Recognize: audio
    R->>C: "turn off the lights"
    C->>S: Stop listening
    C->>H: Handle: "turn off the lights"
    H->>C: "The lights are off", done
    C->>Y: Synthesize: "The lights are off"
    Y->>C: Audio
    C->>S: Speak: audio
    S->>P: "The lights are off"
    S->>C: Played to the end
    C->>H: Played to the end
```

1. **Listen.** The satellite sends audio at once. The coordinator gives it a part, because other satellites may have heard the same person. Only one of them answers. See [SATELLITES.md](SATELLITES.md#listen).
2. **Recognize.** The coordinator gives the audio to a recognizer, and gets text. See [SPEECH_SERVICES.md](SPEECH_SERVICES.md#recognizer).
3. **Handle.** A handler gets the text, and decides what it means. VAP does not know that there are lights. See [HANDLERS.md](HANDLERS.md#a-request).
4. **Speak.** The handler answers with text. A synthesizer turns it into audio, and the satellite plays it. A handler can also answer with nothing to say, and the satellite then shows a light or plays a short sound.
5. **Played.** The handler learns what the person really heard. Only then is the turn over (G13).

The recognizer, the synthesizer and the handler can be parts of the same program as the coordinator. Then these messages are not needed.

[`1-follow-up`](examples/1-follow-up.jsonl) has the real messages of a similar conversation, where a second satellite hears the person too, and the reply has no speech. [All examples](CONFORMANCE.md#examples) cover interruptions, questions, failures and more.

## Shared ideas and terms

| Idea | Meaning |
|---|---|
| **Conversation** | One exchange with a person. It can have several turns, and can move between satellites of the same coordinator |
| **Turn** | One request and its reply. The message `Turn` identifies it |
| **Context** | Named data that VAP passes on without reading. The message is `ContextItem` |

Other terms in this specification:

| Term | Meaning |
|---|---|
| **Keyword** | A word or phrase that a device detects by itself. A wake word is one kind |
| **Layer** | An optional part of this specification for satellites, with calls of its own |
| **Call** | One use of a protobuf service method, from start to end |
| **CoAP** | A small request and response protocol. All VAP messages use it |
| **Unix socket** | A connection between two programs on one device. It can carry CoAP instead of UDP |
| **OSCORE** | Encryption for CoAP messages |

- **G3.** The identity of a turn MUST NOT change, also when a request is sent again. `Turn.conversation` is a UUID, as 16 bytes. It MUST be unique everywhere, and not only within one coordinator.
- **G4.** The name of a context item starts with a domain that its owner controls, such as `example.com/room`. The owner `vap` is reserved for this specification.
- **G5.** The coordinator MUST set `ContextItem.attached_by` and `Speaker.guessed_by` itself, from the proved identity of the sender. It MUST replace any other value. A coordinator that passes on a request keeps the values from the coordinator before it.
- **G6.** A component that does not know the name of a context item MUST ignore the item.
- **G7.** A satellite's identity says which device it is, and not where it is. If the coordinator knows the location, it SHOULD attach it to the request as a context item. A handler can also keep its own list.

## Things that a receiver does not know

These rules let old and new versions work together.

- **G8.** A sender MUST follow every limit in the contract.
- **G9.** A receiver MUST check the sizes. It MUST ignore unknown fields, and any message in which no known kind is set.
- **G10.** For an unknown value of an enum, a receiver MUST do what the comment that starts with "Unknown:" says in the contract. It MUST NOT treat the message as wrong for this reason.
- **G11.** A component SHOULD use something newer or optional only if the other side has said that it supports it.
- **G12.** If a handler needs something and nobody can provide it, the coordinator MUST say so. It MUST NOT ignore this.

## Turns

- **G13.** A turn ends when its reply was played, was stopped, or could not be played, and not when the handler has finished writing it. The coordinator then MUST tell the handler what was played, with `Played`.
- **G14.** Every turn MUST end in exactly one way. The person MUST see or hear something at the end, also if a component fails. There is one exception: speech that was not meant for the assistant (`OUTCOME_NOT_ADDRESSED`) ends silently.
- **G15.** A handler MUST act at most once for each turn.
- **G16.** An answer MUST go to the handler that asked, also when the handler spoke first.
- **G17.** A turn that waits for something outside VAP MUST NOT block the satellite. The person can ask something else. The result is spoken later.
- **G18.** The coordinator decides when a conversation ends. It MUST then tell the handlers that took part, with `EndConversation`.
- **G19.** Any component that hears audio can report that speech started or ended. The coordinator decides what to do with this, and can choose to trust one source.

VAP does not set how long a silence ends the speech, how long a conversation stays open, or how to choose between satellites.

## When a component fails or leaves

- **G20.** If a recognizer, synthesizer or keyword detector disappears, the coordinator MAY use another one.
- **G21.** If a handler disappears, the coordinator MUST follow this table:

| Situation | What the coordinator does |
|---|---|
| The request was never sent | It MAY try another handler |
| The request was sent, but no ending arrived | It MUST NOT try another handler, because the first may have acted |
| The same handler returns within the time limit | It sends the same turn again, with `HandleStart.sent_before` |
| It does not return in time | The turn fails, and the coordinator tells the person that the result is not known |

[HANDLERS.md](HANDLERS.md) says what the handler must remember.

## Several coordinators

One coordinator is the recommended setup, but VAP does not require it.

- **G22.** A coordinator that receives a request from another coordinator acts as its handler. The first coordinator still controls the satellite.
- **G23.** A coordinator that passes on a request MUST keep the turn, and add its own identity, made from its key (P20), to the end of `HandleStart.passed_through`. It also keeps `HandleStart.sent_before`.
- **G24.** A coordinator that finds itself in the list MUST answer `OUTCOME_NOT_MINE`. If the list is full (8), it MUST NOT pass the request on.
- **G25.** `HandleStart.time_limit_ms` MUST get shorter at every step.
- **G26.** A satellite MUST use only one coordinator at a time. It can know others. It MAY change if one fails, or by choice between turns. A conversation does not move with it: the new coordinator starts a new one.

Version 1 does not solve one case: two satellites with different coordinators hear the same person, and both answer.

So if several smart speakers each contain a coordinator, they should all use one of them, or another shared one. The one inside can be a fallback (G26). It should then offer only what the device can do alone, such as timers, because version 1 has no way to share pairings and settings between coordinators. Roles inside one program can talk to each other in any way. Two programs on one device can use [a Unix socket](TRANSPORT.md#on-the-same-device).

## Adapters

An adapter connects VAP to another system. It is an ordinary component. It can act as satellites, as a speech service, or as a handler. Nothing in VAP depends on an adapter.

- **G27.** Each device behind an adapter MUST have its own identity and its own connection.
- **G28.** An adapter MUST set `DescribeRequest.adapter`, and say whether the link behind it is encrypted.
- **G29.** An adapter MUST claim only what the other side can do. For example, it MUST NOT invent playback reports.
- **G30.** If an adapter cannot tell whether an action happened, it MUST answer `OUTCOME_FAILED`, and not `OUTCOME_NOT_MINE`.
- **G31.** An adapter MUST keep the identity of a turn if the other system allows it. If not, it SHOULD refuse a request that matches one that it is still waiting for.

Identifiers from the other system belong in the adapter, or in a context item.

## Small and large devices

The contract must fit a microcontroller, and must not hold back a speaker with a full operating system. So it has a small **core**, and optional **layers**.

Code without a heap often reserves the largest size of every field, also for fields that are not used. So a limit in the core costs memory on every device.

- **G32.** Within a version, no core message of a satellite may grow. Each layer sets its own limits.
- **G33.** A layer MUST use calls and messages of its own. It MUST NOT add a field to a core message, except for one that says that a component has the layer. The core MUST NOT need a layer, and a layer MUST be used only if both sides have it.
- **G34.** Without a layer, everything else MUST still work, perhaps less well.
- **G35.** A component MAY reserve less than the limits for what it sends, and leave out calls for roles and layers that it does not have. For what it receives, it MUST accept the limits in the contract, unless a rule lets it state a smaller one (S30, P9).

A layer belongs to this specification, and each one adds a combination to test. So there should be few. Anyone can make an [extension](EXTENSIONS.md).

## Audio formats

- **G36.** Every component that sends or takes audio, and every coordinator, MUST support 16 kHz mono `CODEC_PCM_S16LE`. A component MUST list it for each direction that it uses. All other formats are optional. So any two parts can always work together. There is one exception: a component whose only formats come from an extension (E8), such as a device that sends features and never sound. A coordinator without that extension cannot use its audio.
- **G37.** The coordinator chooses the format of each stream, from those that the component listed. If two components use different formats, the coordinator converts, or uses 16 kHz mono PCM for both. A component does not need to know what another one uses.
- **G38.** An Opus packet MUST NOT hold more than 60 ms, and SHOULD hold 20 ms. A receiver that lists Opus MUST accept every length up to 60 ms.

## Settings

People should not notice that VAP has many parts. The coordinator already keeps the names, the permissions and the active keywords.

- **G39.** A user MUST NOT have to make the same VAP setting on each device. The coordinator sends it, and the device uses the last value that it got while the coordinator cannot be reached. A new value replaces it. Where the coordinator keeps its settings is its own choice, for example in a file or a central service.

A device can still have settings that VAP does not cover, such as its Wi-Fi network.
