# Research behind VAP

The specification says what VAP does. This directory says why, with the evidence. You do not need it to build something that uses VAP.

| Question | Answer so far | Evidence |
|---|---|---|
| Which format should define the messages? | Protobuf, without gRPC | [Protobuf or AsyncAPI](bench/formats/README.md) |
| Is QUIC better than TCP as the optional transport? | Never clearly worse, and clearly better on 10 of 48 made-up networks | [Transports on many networks](bench/sweep/README.md) |
| Can "stop" be quick over UDP? | Yes, with rule X33. It was never clearly slower than QUIC | [Stops with rule X33](bench/sweep/README.md#stops-with-rule-x33) |
| When should a lost message be sent again? | After the measured round trip, and at least 200 ms (X34) | [Ordinary messages](bench/sweep/README.md#when-to-send-an-ordinary-message-again) |
| Is there room for another voice protocol? | Yes, if it offers encryption, several satellites and adapters for what exists | [The smart home ecosystem](ecosystem.md) |
| What is wrong with Wyoming? | Mainly no encryption, no request IDs and no schema | [Wyoming compared with VAP](wyoming.md) |
| Can VAP carry what today's assistants do? | Eight gaps were found and closed. Five features work only partly | [Existing skills](existing-skills.md) |
| Does it fit current research? | The roles do. Requests with images are not covered | [Current research](current-research.md) |
| What replaces P-256? | **Not decided** | [Options for encryption](encryption-options.md) |

[Transport measurements](transport.md) says what is still to be measured. No benchmark has run on a small device yet.

[`bench`](bench/README.md) has the benchmarks, and the commands to run them again.
