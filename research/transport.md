# Transport measurements

What was measured for [the transport rules](../protocol/TRANSPORT.md), and what is still open. The rules themselves are there.

The transports were compared on [48 made-up networks](bench/sweep/README.md), with different delays, losses and queues. **Nothing has been measured on a real network or a small device yet.**

## Questions

| Question | Answer so far | What is left |
|---|---|---|
| Is QUIC clearly better than TCP as the optional transport? | Never clearly worse. Clearly better on 10 of 48 networks, all with more than 1% loss. No clear difference on the others | Nothing for version 1, which [leaves it out](#why-quic-is-not-in-version-1) |
| Does resending work well enough over UDP? | For audio, yes: never clearly worse than QUIC or TCP | Nothing |
| Can a stop be quick enough over UDP? | [Yes, with X33](bench/sweep/README.md#stops-with-rule-x33). It was clearly faster than QUIC on 4 of 48 networks, and never clearly slower. CoAP's normal timing was clearly slower than QUIC on 33 | X32, for a stop by the receiver of audio |
| When should other messages be sent again? | [As in X34](bench/sweep/README.md#when-to-send-an-ordinary-message-again). It was clearly faster than CoAP's normal timing on 32 networks, and never clearly slower | A real network |
| How large should the lead for playback be? | Not answered | The delays in the same results |
| Does it fit on an ESP32-C3? | Not answered | Tests on the chip |

X33 covers `StopSpeaking` and `CancelTurn`. Other confirmable messages follow X34.

**The benchmark's QUIC candidates send their own simple messages, and not CoAP.** So the results compare the transports, and leave out the few bytes that CoAP adds.

## Why QUIC is not in version 1

Earlier drafts had CoAP over QUIC as an option ([the last one](https://github.com/skewballfox/voice-assistant-protocol/blob/d1917c1/protocol/TRANSPORT.md#how-each-message-is-carried)). We left it out on 2027-01-02:

- With X33, CoAP over UDP was never clearly worse than QUIC for audio or stops on the made-up networks.
- It needed a second kind of key, a second set of tests, and a design of our own, because we found no standard for CoAP over QUIC. Nobody had built it.
- A handler at home can reach a service on the internet with that service's own protocol.

**What could change this:** direct links over the internet, or very large messages. Neither was measured. Over UDP, a large message travels in blocks of 1,024 bytes, one for each round trip. By our estimate, 100 KB takes about 5 seconds if a round trip takes 50 ms. It can come back as [an extension](../protocol/EXTENSIONS.md#the-list).

## Size

Measured with the CoAP and OSCORE code in [`bench/core`](bench/core), without UDP and IP headers:

| Sent | Total |
|---|---|
| 60 bytes of audio, as a field of the streamed message | 92 bytes |
| The same, in a message inside another message, as in VAP | 94 bytes |
| 1,024 bytes of audio | 1,057 bytes |

A Thread radio frame has 102 bytes left after its largest header, so Thread is very tight. Version 1 does not support it.

## Real networks

A recording of a real network is a check, and not a requirement. It saves the timing of the network, and not sound. [The benchmark](bench/README.md#record-your-own-wi-fi) has the commands. One of 5 minutes with a weak signal is the most useful, because loss made the difference.
