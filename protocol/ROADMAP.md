# Roadmap to version 1

What is still open in the draft, and what must happen before version 1 is final. This page has no rules.

## Decisions to make first

The first can change messages and keys, which is hard after version 1. Neither stops a first implementation.

| Question | State |
|---|---|
| **Which encryption and pairing method?** | The method in [SECURITY.md](SECURITY.md) uses P-256, which must be replaced. [The options are compared](../research/encryption-options.md). The choice needs a security review, and tests on an ESP32-C3 |
| **Does version 1 need QUIC?** | It is optional in the draft. With rule X33, a stop over UDP is as quick, so the reason for QUIC must come from elsewhere, such as links over the internet. [What was measured](../research/transport.md) |

## Questions with a default

The draft already has an answer to each of these. They can change if someone finds a reason.

| Question | Default in this draft |
|---|---|
| Is the ESP32-C3 without external RAM the right smallest target? | Yes |
| How long must a handler remember finished turns? | At least the time limit of the request (H23) |
| How long may a sleeping device be silent? | Up to an hour is suggested (C11 to C13) |
| Is one confirmable CoAP message at a time enough? | Yes, but a stop does not wait (X33), and a lost message is sent again after 200 ms or more, and not 2 to 3 seconds (X34) |
| Could the paths `/u` and `/d` clash with others, or should methods have short numbers? | Short paths, and full names |
| Which registered names and numbers are needed? | Placeholders for the "live" option and the QUIC protocol name. CoAP messages have no content format, because none is registered for protobuf |
| Can a sleeping device be called? | No special rule. It must be awake to answer |
| Can the last message of a stream also end it, to save a packet? | No |
| When does a satellite say that it cannot reach the coordinator? | After 2 seconds with no answer, with a check after 5 quiet seconds while it waits for the reply (S42, S44). Not measured yet on real Wi-Fi |
| Who decides that someone has finished speaking? | The coordinator, from what any component reports (G19) |
| Are "likely" and "strong" enough for identity? | Yes |
| Can one approval cover similar actions for a short time? | No |
| Are approval checks on if the user has not chosen? | Setup should ask once |
| How do visitors and children fit in? | Not covered |
| Two satellites with different coordinators hear the same person | Not solved in version 1 |

[Existing skills](../research/existing-skills.md#what-works-only-partly-or-is-undecided) lists features of other assistants that VAP covers only partly.

## Before version 1 is final

1. Settle the two decisions above, and measure rule X32. [Transport measurements](../research/transport.md) has the results so far.
2. Build two calls over CoAP: live speech to text, and a request to a handler. If either needs a rule for one method only, or a rule that only VAP could use, reconsider the design.
3. Test pairing, encryption and audio together on an ESP32-C3.
4. Get a security review.
5. Test approval with one voice matcher, spoken confirmation, and two unrelated handlers.
6. Build the conformance tester, and write one client by hand from this text alone.
7. Connect existing speech services with an adapter, and test two very different handlers. One of them should not be a smart home system.
