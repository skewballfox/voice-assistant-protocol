# Research behind VAP

The specification says what VAP does. This directory says why, with the evidence. You do not need it to build something that uses VAP.

| Question | Answer so far | Evidence |
|---|---|---|
| Which format should define the messages? | Protobuf, without gRPC | [Protobuf or AsyncAPI](bench/formats/README.md) |
| Is QUIC better than TCP as the optional transport? | Never clearly worse, and clearly better on 10 of 48 made-up networks | [Transports on many networks](bench/sweep/README.md) |
| Can "stop" be quick over UDP? | Yes, with rule X33. It was never clearly slower than QUIC | [Stops with rule X33](bench/sweep/README.md#stops-with-rule-x33) |
| When should a lost message be sent again? | After the measured round trip, and at least 200 ms (X34) | [Ordinary messages](bench/sweep/README.md#when-to-send-an-ordinary-message-again) |
| What replaces P-256? | **Not decided** | [Options for encryption](encryption-options.md) |

Nothing here has been measured on a small device yet.

[`bench`](bench/README.md) has the benchmarks, and the commands to run them again.
