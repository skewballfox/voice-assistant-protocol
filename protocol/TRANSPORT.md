# Protobuf calls over CoAP

**Status: provisional.** The [Rust SDK](https://github.com/skewballfox/vap-sdks) has built the part over UDP, and tested it without a real device. Nobody has built the part over Unix sockets. [Transport measurements](../research/transport.md) has the results so far, and what is still to be measured.

This document says how a protobuf service call becomes CoAP messages, and how those travel. **It is general.** Only a few rules mention VAP's own calls, such as X31. Anyone with small devices could use the rest, so it may become its own project.

## Layers

| Layer | What it is |
|---|---|
| Protobuf services | What is said. VAP's contract is in [`proto/`](proto) |
| **Calls** | This document: how a call starts, streams and ends |
| **CoAP** | The application protocol for everything |
| **UDP** | What carries CoAP. Between two programs on one device, a Unix socket can carry it instead |

- **X1.** Every implementation MUST support CoAP over UDP, protected with OSCORE.
- **X2.** An implementation MAY also carry the same CoAP messages over a Unix socket, [on the same device](#on-the-same-device). Everything else is the same, also OSCORE.

There is no gRPC, and no gRPC network stack.

Version 1 does not support Thread, because [its packets are too small](../research/transport.md#size).

## Calls

- **X3.** Either side can start a call, whichever side started the connection. The side that starts it is the **caller**, and the other is the **callee**. So every device MUST accept CoAP requests. It can use one socket for both roles.
- **X4.** A method is a path: `/` then the full service name, `/`, and the method name. For example, `/vap.v1alpha1.HandlerService/Handle`.
- **X5.** Each side says when it has finished sending, except in a direction that has only one message by the contract. There, a receiver MUST ignore an end. The callee ends the call with a status. Either side can cancel at any time.
- **X6.** The status codes are the 17 of gRPC ([list][status]). They are only for failed calls. An expected result, such as "no speech heard", belongs in the response message. The text of a status is for logs. A sender MUST NOT make it longer than 128 bytes, and a receiver MAY cut it.
- **X7.** A side MUST NOT answer a status or an error with another error.
- **X8.** An unknown method gets the status `UNIMPLEMENTED`.
- **X9.** When a new connection replaces an earlier one, all calls of the earlier one end.

### Reliable or live

Each direction of a streaming method is **reliable**, unless the contract says that it is **live**, with the options in [`delivery.proto`](proto/calls/v1alpha1/delivery.proto).

| | Reliable | Live |
|---|---|---|
| Messages | All arrive, in order | Can be lost, and late data is not worth waiting for |
| Example | A transcript | Audio |

In a live direction:

- **X10.** The first message MUST be sent reliably. It can hold settings, such as the audio format. It counts in the reports, but the sender does not send it again because of them.
- **X11.** The end MUST be sent reliably. It says how many messages were sent. The receiver MUST treat those that have not arrived as missing, also the last ones. After the end, the sender still resends, until everything has arrived or was given up, or the call ends.
- **X12.** A live message MUST NOT be longer than 1,100 bytes, so that it fits in one packet.
- **X13.** The receiver gives the application each message with its number. The application decides how long to wait for a missing one.

## Packets

A call with one message in each direction needs no packet: the CoAP request and response carry the protobuf messages. If such a message is empty, the CoAP message has no payload and no payload marker, because CoAP forbids a marker with nothing after it ([RFC 7252, section 3][coap]). Many answers in VAP are empty. In a streaming call, each CoAP payload is one packet:

```text
call number (varint) | message number x 4 + kind (varint) | content
```

Varints are encoded as in protobuf. Call numbers and message numbers have at most 32 bits. With the kind, the second varint has at most 34.

| Kind | Meaning | Message number | Content |
|---|---|---|---|
| 0 | Message | Its position, from 0 | The protobuf message |
| 1 | End of sending | How many were sent | Empty |
| 2 | Report | The next one expected: one more than the highest received | Which ones are missing, and optionally the limit |
| 3 | Status | How many were sent | Status code (varint), then a text in UTF-8 |

The content of a report is 8 or 12 bytes, with the highest byte first:

| Bytes | Meaning |
|---|---|
| 0 to 7 | Bit `i` is set if message `next - 1 - i` is missing |
| 8 to 11, optional | The limit: the highest message number that the sender may send |

- **X14.** The caller chooses the call number. Within a connection, each new call MUST use the next higher number, so that a late packet of an old call cannot reach a new one. After the highest number, it starts again from 1 and leaves out numbers that are still in use. If a start message uses the number of an older call, the older call ends. Each side has its own call numbers, so both can use number 1.
- **X15.** Messages in a reliable direction MUST be given to the application in the order of their numbers, and only once.

- **X16.** This is version 1 of the packet format. A later version that is not compatible MUST use other paths than `/u` and `/d`.

## CoAP messages

| Action | CoAP message |
|---|---|
| Single call | `POST /{service}/{method}`. The response has the answer |
| Start of a streaming call | The same path. The payload is a packet with message 0 |
| Caller sends more, ends or cancels | `POST /u` with a packet |
| Callee sends messages, reports or the status | `POST /d` with a packet, to the caller |

- **X17.** The caller cancels by sending a packet of kind 3 with the status `CANCELLED`.
- **X18.** A successful single call gets the response 2.04 (Changed). So does each packet on `/u` and `/d` that asks for a response. For a packet, it says only that the packet arrived, and it has no payload. A failed single call gets a 4.xx or 5.xx response. Its payload is the status code and text, as in kind 3. `UNIMPLEMENTED` is 5.01, `INVALID_ARGUMENT` 4.00, `UNAUTHENTICATED` 4.01, `PERMISSION_DENIED` 4.03, `NOT_FOUND` 4.04, and any other 5.00.
- **X19.** A receiver ignores a live message or a report for a call that it does not know. If the call starts later, resending recovers the message. The receiver MUST answer a reliable message or an end for such a call with `NOT_FOUND`, and the sender then ends the call. It answers a status with 2.04, because of X7.

### How each message is carried

| What | How |
|---|---|
| Format | [RFC 7252][coap], section 3 |
| Encryption | OSCORE |
| Single call | Confirmable request, except in X33 |
| Start, and reliable messages, ends and statuses of a streaming call | Confirmable |
| Live messages and reports | Non-confirmable, usually with the No-Response option ([RFC 7967][no-response]) |
| Large reliable messages | Block-wise transfer ([RFC 7959][block]), as in X39 to X42 |
| Speed limits | CoAP's own rules, with the times of X34 and X35, and X21 |

- **X20.** Not used any more. It was for CoAP over QUIC, which is [not part of version 1](EXTENSIONS.md#the-list).

### Rules for UDP

- **X21.** At least one live message in every 32 MUST ask for a response. CoAP limits how fast a device may send to one that never answers.
- **X22.** A side MUST NOT have more than one confirmable message at a time that is not confirmed yet ([RFC 7252, section 4.7][coap]). An answer also confirms it. A cancel, a stop or a status that ends a call early SHOULD go before other waiting messages. The status `OK` MUST NOT go before messages of its own call, because the call ends when it arrives. In a live direction, the callee sends it only when everything has arrived or was given up. A call as in X33 does not wait at all.

## Resending

- **X23.** The receiver of a live direction sends reports: at least every 160 ms while messages arrive, and every 40 ms while something is missing. It stops when nothing has arrived for 2 seconds, and starts again with the next message.
- **X24.** The sender resends a missing message if it still has it. If not, both go on without it. It SHOULD NOT resend the same message within 40 ms.
- **X25.** If no report arrives for 500 ms, the sender MUST stop sending new messages, except for one that asks for a report (X29).

These times can change after measurements.

## Slowing down the sender

A receiver with little memory can set a limit in its reports: "you may send up to message N".

- **X26.** The sender MUST NOT send messages above N, with one exception (X29). A receiver MUST ignore a message above N, and answer it with a report.
- **X27.** The receiver raises N as it uses the messages. To pause the sender, it stops raising N. N never goes down, so the sender uses the highest one that it has seen.
- **X28.** When the receiver raises N for a sender that had stopped, it MUST report this at once. It MAY leave 20 ms between two reports.
- **X29.** Any report can be lost. So while messages wait for a report, a sender that sends nothing else MUST ask for one, at least once a second.
    - It asks by sending the newest message that it still has and that N allows, also if it was sent before.
    - If it has none, it sends the oldest one that it has, although that is above N. This happens if N is 0, or if the first limit arrives late.
    - The receiver answers a message that it already had with a report too.
- **X30.** With a limit, the sender MUST keep each message until it is confirmed or given up. New messages wait for room.
- **X31.** A receiver that never sets a limit accepts any speed. A microphone cannot wait, so in `Listen` the coordinator MUST NOT set a limit for the satellite, and the satellite MUST ignore one. This is not about the satellite's memory: it chooses the size of its own microphone buffer, and replaces the oldest audio when that is full. If the coordinator is too slow, it drops audio itself (S12). In `Speak`, the satellite is the receiver, and sets a limit as in X26 if it needs one.

## Stopping quickly

"Stop" must not wait for a lost packet, or for the messages before it. Even with X34, a confirmable message waits at least 200 ms before it is sent again.

- **X32.** If a side gets a live message for a call that it has ended, it MUST send the status again, at most once every 40 ms. While messages keep arriving, each one is another chance to stop them. This helps the side that **receives** live messages. The side that sends them needs the next rule.
- **X33.** Over UDP, a single call whose method has protobuf's standard option `idempotency_level = IDEMPOTENT` is sent as a non-confirmable request, at once, and without waiting for other messages. Until a response arrives, the caller sends it again as a new request: four times with 40 ms between them, and then with waits that double, up to 1 second. It stops after 10 seconds, or when the connection is gone. The callee MUST answer each one. The contract MUST use the option only if several calls have the same effect as one, and only for small messages.

X33 goes beyond CoAP's default limits ([RFC 7252, section 4.7][coap]), which allow one open request at a time. So it is only for a few small packets.

## Sending other messages again

This is for confirmable messages over UDP, such as starts, ends and transcripts.

- **X34.** A confirmable message without an answer is sent again after a wait. A sender MUST NOT wait less than this, and SHOULD NOT wait longer:
    1. The first wait is the mean round trip, plus 4 times its mean variation ([RFC 6298][rto], section 2), plus 100 ms for a slow answer. It is at least 200 ms. Before anything was measured, it is 1 second.
    2. Each later wait is twice the one before, up to 1 second, or up to the wait of step 1 if that is longer.
    3. Each wait gets a random extra of up to a quarter. Devices MUST NOT share the same random numbers, for example because they all start with the same seed.
    4. A message that was sent more than once MUST NOT be used to measure, because nobody knows which copy was answered. After one, the next message starts with the last wait, until there is a new measurement. Responses to live messages (X21) SHOULD be measured too.
- **X35.** A sender SHOULD NOT send copies of a confirmable message more than 10 seconds after the first one. During pairing, the key exchange and `Connect`, this is 60 seconds, because many devices may want a busy coordinator at once.
- **X36.** If a confirmable message is still not confirmed after that, only its call fails, with the status `UNAVAILABLE`. The connection stays until nothing has arrived for the agreed time. In VAP, that is C13.
- **X37.** If the callee cannot answer a confirmable request within 100 ms, it MUST confirm it by then with an empty confirmation, and send the answer later. The caller can then send its next message. The description of a method can say how long the caller waits for the answer. Otherwise the caller chooses. If it gives up, the call fails with the status `DEADLINE_EXCEEDED`.
- **X38.** OSCORE cannot protect resets and empty confirmations, so anyone can forge them. A side MUST ignore a reset. An empty confirmation lets the next message go, but the sender SHOULD go on sending copies, with the times of X34 and X35, until a protected answer arrives.

CoAP's normal wait is 2 to 3 seconds. [RFC 7252, section 4.8.1][coap-timing] allows less only if the sender avoids congestion in another way. Here, that is the measuring, the doubling and one open message at a time. A library that only has CoAP's normal times still works, but one lost packet then delays everything behind it by seconds. There is [an example without division](../research/bench/core/src/timing.rs).

## Messages longer than one packet

- **X39.** A CoAP payload of a reliable message or a single call that is longer than 1,100 bytes MUST be sent with block-wise transfer ([RFC 7959][block]), in blocks of 1,024 bytes, or smaller ones if the receiver asks for them. Requests use the option Block1, and responses Block2. Shorter payloads are sent whole. OSCORE protects each block by itself, as an Inner Block ([RFC 8613, section 4.1.3.4][oscore-block]). Outer Block options MUST NOT be used.
- **X40.** Blocks are sent in order, and each is a confirmable message as in X22.
    - A side MUST NOT have more than one unfinished transfer that it sends.
    - Until it is finished, the sender MUST NOT send later reliable messages of the same call.
    - Cancels, stops, live messages, reports and messages of other calls MAY go between the blocks.
    - If the call ends, the transfer ends too.
- **X41.** The receiver gives the application a message only when all its blocks have arrived.
    - It MAY refuse a message that is longer than the contract allows, with the response 4.13. The call then fails with the status `RESOURCE_EXHAUSTED`.
    - It MAY forget an unfinished transfer when no block has arrived for 30 seconds, and answers later blocks with 4.08.
    - For a response, the callee MUST carry out the call only once, and keep the response until the caller has the last block, or has asked for no block for 30 seconds.
- **X42.** An implementation that never sends or receives a payload of more than 1,100 bytes does not need block-wise transfer. In VAP, this is so for a satellite without layers and extensions, as long as it uses only P-256 keys.

## On the same device

A handler and its coordinator can be two programs on one device. A Unix socket then needs no network, file permissions decide who can reach it, and a container needs only the socket's file.

- **X43.** The socket has the type `SOCK_SEQPACKET`. Each packet is one CoAP message, in the same form as over UDP, and protected with OSCORE. The rules for UDP apply, also to resending, which is then hardly ever needed. If the socket is full, a sender MUST NOT wait to send a live message. It counts as lost.
- **X44.** A side that closes the socket, or whose program ends, is gone at once. The other side does not wait for the agreed time.
- **X45.** The side that offers the socket SHOULD let only the users or containers that need it open the file. This is an extra protection, and proves nothing about who connects: all rules for keys and pairing still apply.

Not every system has this type of socket, and UDP always works (X1).

[status]: https://github.com/grpc/grpc/blob/master/doc/statuscodes.md
[coap]: https://www.rfc-editor.org/rfc/rfc7252
[coap-timing]: https://www.rfc-editor.org/rfc/rfc7252#section-4.8.1
[rto]: https://www.rfc-editor.org/rfc/rfc6298#section-2
[no-response]: https://www.rfc-editor.org/rfc/rfc7967
[block]: https://www.rfc-editor.org/rfc/rfc7959
[oscore-block]: https://www.rfc-editor.org/rfc/rfc8613#section-4.1.3.4
