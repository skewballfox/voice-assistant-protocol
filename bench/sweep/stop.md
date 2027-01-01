48 networks, 2 runs of 40 seconds for each line and network. The test's own relay was never more than 10.0 ms late.

## Stops from the coordinator, with the audio (`StopSpeaking`)

| Networks | Number | Transport | Median | 95th percentile | 99th | Never arrived | Audio late or lost | Packets |
|---|---|---|---|---|---|---|---|---|
| all | 48 | `quic-datagram` | 20 ms | 320 ms | 650 ms | 0 of 5760 | 14.23% | 259,002 |
| all | 48 | `coap-resend-fast` | 16 ms | 402 ms | 2059 ms | 4 of 5760 | 8.73% | 176,964 |
| all | 48 | `coap-repeat` | 14 ms | 267 ms | 504 ms | 0 of 5760 | 9.26% | 193,571 |
| ordinary | 10 | `quic-datagram` | 3 ms | 37 ms | 96 ms | 0 of 1200 | 0.44% | 56,674 |
| ordinary | 10 | `coap-resend-fast` | 3 ms | 228 ms | 2582 ms | 1 of 1200 | 0.22% | 35,856 |
| ordinary | 10 | `coap-repeat` | 3 ms | 45 ms | 94 ms | 0 of 1200 | 0.21% | 35,986 |
| ordinary, busy | 20 | `quic-datagram` | 44 ms | 289 ms | 429 ms | 0 of 2400 | 14.17% | 101,504 |
| ordinary, busy | 20 | `coap-resend-fast` | 35 ms | 274 ms | 438 ms | 0 of 2400 | 8.38% | 70,311 |
| ordinary, busy | 20 | `coap-repeat` | 33 ms | 250 ms | 368 ms | 0 of 2400 | 9.14% | 80,392 |
| poor | 14 | `quic-datagram` | 18 ms | 514 ms | 903 ms | 0 of 1680 | 24.57% | 80,396 |
| poor | 14 | `coap-resend-fast` | 14 ms | 1000 ms | 5764 ms | 3 of 1680 | 14.77% | 56,639 |
| poor | 14 | `coap-repeat` | 11 ms | 395 ms | 799 ms | 0 of 1680 | 15.74% | 61,303 |
| poor, busy | 4 | `quic-datagram` | 40 ms | 285 ms | 635 ms | 0 of 480 | 12.75% | 20,428 |
| poor, busy | 4 | `coap-resend-fast` | 38 ms | 306 ms | 769 ms | 0 of 480 | 10.62% | 14,158 |
| poor, busy | 4 | `coap-repeat` | 36 ms | 275 ms | 572 ms | 0 of 480 | 9.85% | 15,890 |

| `coap-repeat` against | Networks | Clearly better | Clearly worse | Each wins one | No clear difference | Stop clearly faster | Stop clearly slower |
|---|---|---|---|---|---|---|---|
| `quic-datagram` | all | 11 | 0 | 0 | 37 | 4 | 0 |
| `quic-datagram` | ordinary | 2 | 0 | 0 | 8 | 0 | 0 |
| `quic-datagram` | ordinary, busy | 4 | 0 | 0 | 16 | 1 | 0 |
| `quic-datagram` | poor | 3 | 0 | 0 | 11 | 2 | 0 |
| `quic-datagram` | poor, busy | 2 | 0 | 0 | 2 | 1 | 0 |
| `coap-resend-fast` | all | 10 | 0 | 0 | 38 | 10 | 0 |
| `coap-resend-fast` | ordinary | 3 | 0 | 0 | 7 | 3 | 0 |
| `coap-resend-fast` | ordinary, busy | 1 | 0 | 0 | 19 | 1 | 0 |
| `coap-resend-fast` | poor | 5 | 0 | 0 | 9 | 5 | 0 |
| `coap-resend-fast` | poor, busy | 1 | 0 | 0 | 3 | 1 | 0 |

## Stops from the satellite, against the audio (`CancelTurn`)

| Networks | Number | Transport | Median | 95th percentile | 99th | Never arrived | Audio late or lost | Packets |
|---|---|---|---|---|---|---|---|---|
| all | 48 | `quic-datagram` | 17 ms | 275 ms | 536 ms | 0 of 5760 | 14.55% | 256,908 |
| all | 48 | `coap-resend-fast` | 20 ms | 382 ms | 1889 ms | 7 of 5760 | 9.53% | 176,717 |
| all | 48 | `coap-repeat` | 17 ms | 266 ms | 455 ms | 0 of 5760 | 9.33% | 192,934 |
| ordinary | 10 | `quic-datagram` | 3 ms | 24 ms | 96 ms | 0 of 1200 | 0.46% | 56,351 |
| ordinary | 10 | `coap-resend-fast` | 3 ms | 342 ms | 5687 ms | 7 of 1200 | 0.22% | 35,878 |
| ordinary | 10 | `coap-repeat` | 3 ms | 24 ms | 54 ms | 0 of 1200 | 0.27% | 35,952 |
| ordinary, busy | 20 | `quic-datagram` | 43 ms | 258 ms | 412 ms | 0 of 2400 | 14.81% | 100,480 |
| ordinary, busy | 20 | `coap-resend-fast` | 43 ms | 278 ms | 427 ms | 0 of 2400 | 10.31% | 70,218 |
| ordinary, busy | 20 | `coap-repeat` | 47 ms | 287 ms | 390 ms | 0 of 2400 | 9.55% | 80,407 |
| poor | 14 | `quic-datagram` | 12 ms | 401 ms | 779 ms | 0 of 1680 | 24.35% | 79,893 |
| poor | 14 | `coap-resend-fast` | 10 ms | 778 ms | 2986 ms | 0 of 1680 | 14.96% | 56,570 |
| poor | 14 | `coap-repeat` | 7 ms | 323 ms | 644 ms | 0 of 1680 | 15.09% | 60,638 |
| poor, busy | 4 | `quic-datagram` | 33 ms | 298 ms | 657 ms | 0 of 480 | 14.11% | 20,184 |
| poor, busy | 4 | `coap-resend-fast` | 40 ms | 373 ms | 840 ms | 0 of 480 | 9.87% | 14,051 |
| poor, busy | 4 | `coap-repeat` | 39 ms | 285 ms | 590 ms | 0 of 480 | 10.66% | 15,937 |

| `coap-repeat` against | Networks | Clearly better | Clearly worse | Each wins one | No clear difference | Stop clearly faster | Stop clearly slower |
|---|---|---|---|---|---|---|---|
| `quic-datagram` | all | 11 | 0 | 0 | 37 | 2 | 0 |
| `quic-datagram` | ordinary | 1 | 0 | 0 | 9 | 0 | 0 |
| `quic-datagram` | ordinary, busy | 4 | 0 | 0 | 16 | 0 | 0 |
| `quic-datagram` | poor | 4 | 0 | 0 | 10 | 2 | 0 |
| `quic-datagram` | poor, busy | 2 | 0 | 0 | 2 | 0 | 0 |
| `coap-resend-fast` | all | 10 | 0 | 0 | 38 | 10 | 0 |
| `coap-resend-fast` | ordinary | 2 | 0 | 0 | 8 | 2 | 0 |
| `coap-resend-fast` | ordinary, busy | 1 | 0 | 0 | 19 | 1 | 0 |
| `coap-resend-fast` | poor | 6 | 0 | 0 | 8 | 6 | 0 |
| `coap-resend-fast` | poor, busy | 1 | 0 | 0 | 3 | 1 | 0 |
