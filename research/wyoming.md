# Wyoming, and what VAP does differently

[Wyoming](https://github.com/OHF-Voice/wyoming) connects speech services and satellites, mainly for Home Assistant. [Its issue #37][issue] lists seven problems and proposes a successor. This page compares the two protocols on each.

Wyoming was read on 2026-12-22. Links to its code point to that version. VAP is the version 1 draft, which is not final.

| Problem in the issue | Wyoming | VAP version 1 draft |
|---|---|---|
| No live transcripts | **Solved since.** It streams transcripts [from version 1.7.0][changelog]. Each one replaces the last | The same: each transcript replaces the last (V5) |
| No request IDs | [The format has none][readme] | Every request has a turn, which never changes (G3) |
| Data in two places | In the header, a second block, or [both][readme] | One protobuf message |
| No protocol version | It sends [the version of its Python package][event] | Both sides agree a version when they connect (C6) |
| Weak specification | A longer README, but [no schema in it][readme] | A protobuf contract with limits, numbered rules, and examples that are checked |
| No security | None, ["by design"][security] | Always encrypted, and both sides prove who they are (P1). [The method is not final](encryption-options.md) |
| PCM only | [Still PCM][readme] | Opus and others are optional. Everyone supports 16 kHz PCM, so any two parts can work together (G36) |

**What Wyoming does better:** it is simple, and it has working services and users today. VAP plans to use those through an adapter, and does not ask them to change.

**Why not WebRTC?** The issue proposes it. It [requires encrypted media][webrtc], but it also brings [connection setup for crossing between networks][ice]. VAP's satellites talk directly to a coordinator, usually on the same network, so none of the fixes needs it. This is our judgement.

[issue]: https://github.com/OHF-Voice/wyoming/issues/37
[changelog]: https://github.com/OHF-Voice/wyoming/blob/25b6a6286ab829c2530e7a1ef2bda811ec1c183d/CHANGELOG.md?plain=1#L88-L90
[readme]: https://github.com/OHF-Voice/wyoming/blob/25b6a6286ab829c2530e7a1ef2bda811ec1c183d/README.md
[event]: https://github.com/OHF-Voice/wyoming/blob/25b6a6286ab829c2530e7a1ef2bda811ec1c183d/wyoming/event.py#L16-L17
[security]: https://github.com/OHF-Voice/wyoming/blob/25b6a6286ab829c2530e7a1ef2bda811ec1c183d/SECURITY.md
[webrtc]: https://www.rfc-editor.org/rfc/rfc8827#section-6.5
[ice]: https://www.rfc-editor.org/rfc/rfc8445#section-1
