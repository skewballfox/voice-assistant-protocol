48 networks, 384 runs of 40 seconds. The test's own relay was never more than 10.0 ms late.

| Networks | Number | Transport | Audio late or lost | Stop: 95th percentile | 99th percentile |
|---|---|---|---|---|---|
| all | 48 | `tcp` | 17.57% | 319 ms | 700 ms |
| all | 48 | `quic-datagram` | 14.55% | 275 ms | 536 ms |
| all | 48 | `coap-resend` | 9.56% | never | never |
| all | 48 | `coap-resend-fast` | 9.53% | 382 ms | 1889 ms |
| ordinary | 10 | `tcp` | 8.76% | 66 ms | 245 ms |
| ordinary | 10 | `quic-datagram` | 0.46% | 24 ms | 96 ms |
| ordinary | 10 | `coap-resend` | 0.28% | never | never |
| ordinary | 10 | `coap-resend-fast` | 0.22% | 342 ms | 5687 ms |
| ordinary, busy | 20 | `tcp` | 15.97% | 288 ms | 435 ms |
| ordinary, busy | 20 | `quic-datagram` | 14.81% | 258 ms | 412 ms |
| ordinary, busy | 20 | `coap-resend` | 10.24% | 2270 ms | never |
| ordinary, busy | 20 | `coap-resend-fast` | 10.31% | 278 ms | 427 ms |
| poor | 14 | `tcp` | 27.04% | 487 ms | 1016 ms |
| poor | 14 | `quic-datagram` | 24.35% | 401 ms | 779 ms |
| poor | 14 | `coap-resend` | 14.84% | never | never |
| poor | 14 | `coap-resend-fast` | 14.96% | 778 ms | 2986 ms |
| poor, busy | 4 | `tcp` | 14.49% | 300 ms | 612 ms |
| poor, busy | 4 | `quic-datagram` | 14.11% | 298 ms | 657 ms |
| poor, busy | 4 | `coap-resend` | 10.89% | 1955 ms | 2768 ms |
| poor, busy | 4 | `coap-resend-fast` | 9.87% | 373 ms | 840 ms |

| Compared | Networks | First is clearly better | Second is clearly better | Each wins one | No clear difference |
|---|---|---|---|---|---|
| quic-datagram, tcp | all | 10 | 0 | 0 | 38 |
| quic-datagram, tcp | ordinary | 3 | 0 | 0 | 7 |
| quic-datagram, tcp | ordinary, busy | 2 | 0 | 0 | 18 |
| quic-datagram, tcp | poor | 4 | 0 | 0 | 10 |
| quic-datagram, tcp | poor, busy | 1 | 0 | 0 | 3 |
| quic-datagram, coap-resend | all | 22 | 1 | 11 | 14 |
| quic-datagram, coap-resend | ordinary | 4 | 0 | 1 | 5 |
| quic-datagram, coap-resend | ordinary, busy | 9 | 1 | 4 | 6 |
| quic-datagram, coap-resend | poor | 7 | 0 | 4 | 3 |
| quic-datagram, coap-resend | poor, busy | 2 | 0 | 2 | 0 |
| coap-resend, tcp | all | 1 | 19 | 14 | 14 |
| coap-resend, tcp | ordinary | 0 | 2 | 3 | 5 |
| coap-resend, tcp | ordinary, busy | 1 | 8 | 5 | 6 |
| coap-resend, tcp | poor | 0 | 6 | 5 | 3 |
| coap-resend, tcp | poor, busy | 0 | 3 | 1 | 0 |
| coap-resend-fast, coap-resend | all | 32 | 0 | 0 | 16 |
| coap-resend-fast, coap-resend | ordinary | 4 | 0 | 0 | 6 |
| coap-resend-fast, coap-resend | ordinary, busy | 13 | 0 | 0 | 7 |
| coap-resend-fast, coap-resend | poor | 11 | 0 | 0 | 3 |
| coap-resend-fast, coap-resend | poor, busy | 4 | 0 | 0 | 0 |
