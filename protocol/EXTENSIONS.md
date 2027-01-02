# Extensions

An extension adds an exchange that both sides must understand. The core works without it.

| Kind | Use it when | Example |
|---|---|---|
| **Optional ability** | One side can or cannot do something within an existing exchange | Hearing a keyword during playback |
| **Extension** | It adds an exchange, or an audio format | Approval |
| **Named context or item** | VAP only passes the data on | A voice match score |

## Rules

- **E1.** An extension has a name with its owner, such as `example.com/lip-sync`, and a version. Anyone can make one. The owner `vap` is reserved for this specification.
- **E2.** Both sides agree their extensions with `AgreeExtensions`, right after `Connect`. An extension MUST be used only if both have it, in a common version.
- **E3.** The core MUST NOT depend on an extension. Without it, everything still works, perhaps less well.
- **E4.** An extension is a separate protobuf package with its own services and messages. It can also define the bytes of a named item or context item.
- **E5.** An extension MUST NOT change what a core message means. An old receiver ignores a new field, and would then do the wrong thing. For example, it would ignore "play this at 7:00", and play it now.
- **E6.** An extension becomes an official part of this specification only after two independent implementations, and with its own conformance tests.
- **E7.** What an extension needs to say about a component goes in `DescribeExtension`, under the name of the extension.
- **E8.** An extension can add an audio format, also one that is not sound, such as compact features. In formats, it is `CODEC_OTHER` with a number in `AudioFormat.other`. The component chooses the number, and says in `DescribeExtension` what it means. Each number belongs to only one format of that component. Without the extension, the other side treats the format as not supported.

Too many extensions would split the ecosystem, because two devices could then share very little. The official list stays short.

## The list

| Extension | Name | Status |
|---|---|---|
| [Approval](extensions/APPROVAL.md) | `vap/approval` | Draft. The aim is to include it in version 1 |
| [Handoff](extensions/HANDOFF.md) | `vap/handoff` | Draft |
| [Live conversation](extensions/LIVE_CONVERSATION.md) | `vap/live` | Experimental |

**Planned after version 1,** and not defined yet:

- **Stored sounds:** a device plays an alarm at a set time, also if the network fails
- **Combined listening:** the coordinator combines the audio of several satellites
- **Coordinator cooperation:** coordinators agree which one answers, share pairings and settings so that a fallback needs no setup of its own, and perhaps move a conversation

**Possible after version 1,** if someone needs it. Nobody is working on this:

- **CoAP over QUIC:** for links over the internet, or very large messages. Both sides would agree on it and exchange its keys over their existing connection, so nobody has to pair again. Over UDP, nothing that was measured was clearly worse. [Why it was left out](../research/transport.md#why-quic-is-not-in-version-1)
