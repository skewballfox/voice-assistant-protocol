<!-- Written by timing.py. The README of this directory explains it. -->
# Measured

Reliable messages sent every 0.3 to 1 second, with real sockets. `coap-resend` waits 2 to 3 s, `coap-resend-fast` 200 to 300 ms.

## From the satellite, against the audio

The test's own relay was never more than 5.4 ms late.

| Transport | Median | 95th percentile | 99th | Never arrived | Audio late or lost | Packets |
|---|---|---|---|---|---|---|
| `coap-timed` | 19 ms | 630 ms | 2.1 s | 3 of 5760 | 9.46% | 174,985 |
| `coap-resend` | 44 ms | never | never | 622 of 5760 | 9.56% | 173,557 |
| `coap-resend-fast` | 20 ms | 382 ms | 1.9 s | 7 of 5760 | 9.53% | 176,717 |
| `coap-repeat` | 17 ms | 266 ms | 455 ms | 0 of 5760 | 9.33% | 192,934 |
| `quic-datagram` | 17 ms | 275 ms | 536 ms | 0 of 5760 | 14.55% | 256,908 |

| `coap-timed` against | Clearly faster | Clearly slower | No clear difference |
|---|---|---|---|
| `coap-resend` | 32 | 0 | 16 |
| `coap-resend-fast` | 3 | 5 | 40 |
| `coap-repeat` | 0 | 13 | 35 |
| `quic-datagram` | 0 | 13 | 35 |

## From the coordinator, beside the audio

The test's own relay was never more than 4.9 ms late.

| Transport | Median | 95th percentile | 99th | Never arrived | Audio late or lost | Packets |
|---|---|---|---|---|---|---|
| `coap-timed` | 19 ms | 789 ms | 7.1 s | 19 of 5760 | 9.30% | 175,120 |
| `coap-resend-fast` | 16 ms | 402 ms | 2.1 s | 4 of 5760 | 8.73% | 176,964 |
| `coap-repeat` | 14 ms | 267 ms | 504 ms | 0 of 5760 | 9.26% | 193,571 |
| `quic-datagram` | 20 ms | 320 ms | 650 ms | 0 of 5760 | 14.23% | 259,002 |

| `coap-timed` against | Clearly faster | Clearly slower | No clear difference |
|---|---|---|---|
| `coap-resend-fast` | 0 | 5 | 43 |
| `coap-repeat` | 0 | 13 | 35 |
| `quic-datagram` | 0 | 10 | 38 |

# Simulated

## Is the simulation right?

The same load in both. Real / simulated, for the satellite's messages:

| Transport | Median | 95th percentile | 99th | Never arrived |
|---|---|---|---|---|
| `coap-resend` | 44 ms / 37 ms | never / 30.7 s | never / never | 10.80% / 4.95% |
| `coap-resend-fast` | 20 ms / 5 ms | 382 ms / 424 ms | 1.9 s / 1.7 s | 0.12% / 0.02% |
| `coap-repeat` | 17 ms / 5 ms | 266 ms / 362 ms | 455 ms / 637 ms | 0.00% / 0.00% |
| `coap-timed` | 19 ms / 6 ms | 630 ms / 938 ms | 2.1 s / 3.1 s | 0.05% / 0.03% |

## One connection

A message every 1 to 5 s, over the 48 networks. "Needless" copies came after one that was answered.

### At home, beside nothing else

| Rule | Median | 95th percentile | 99th | 99.9th | Never arrived | Copies for each message | Needless | Longest from first to last copy |
|---|---|---|---|---|---|---|---|---|
| `coap` | 5 ms | 2.8 s | 21.3 s | 107.6 s | 0 | 0.084 | 0.000 | 43.2 s |
| `fixed-1000` | 4 ms | 1.1 s | 4.5 s | 29.6 s | 0 | 0.089 | 0.001 | 22.5 s |
| `fixed-500` | 4 ms | 508 ms | 1.0 s | 8.0 s | 0 | 0.098 | 0.007 | 11.2 s |
| `fixed-200` | 4 ms | 324 ms | 551 ms | 2.0 s | 1 | 0.230 | 0.136 | 4.4 s |
| `x33` | 4 ms | 290 ms | 423 ms | 752 ms | 0 | 1.784 | 1.662 | 1.4 s |
| `chosen` | 4 ms | 376 ms | 970 ms | 2.3 s | 0 | 0.099 | 0.006 | 6.9 s |
| `base` | 4 ms | 388 ms | 1.1 s | 4.1 s | 0 | 0.098 | 0.007 | 8.2 s |
| `backoff-half` | 4 ms | 375 ms | 840 ms | 3.4 s | 0 | 0.097 | 0.007 | 9.3 s |
| `backoff-none` | 4 ms | 346 ms | 646 ms | 1.6 s | 0 | 0.103 | 0.009 | 4.7 s |
| `backoff-triple` | 4 ms | 394 ms | 1.5 s | 4.9 s | 0 | 0.096 | 0.007 | 9.4 s |
| `backoff-twice-then-double` | 4 ms | 360 ms | 728 ms | 2.4 s | 0 | 0.099 | 0.008 | 9.5 s |
| `cap-1000` | 4 ms | 376 ms | 963 ms | 2.3 s | 0 | 0.100 | 0.006 | 6.9 s |
| `cap-1000-first-500` | 4 ms | 378 ms | 911 ms | 2.3 s | 0 | 0.100 | 0.007 | 6.9 s |
| `cap-1000-half` | 4 ms | 368 ms | 763 ms | 1.8 s | 0 | 0.097 | 0.007 | 5.7 s |
| `cap-1000-ignore` | 4 ms | 351 ms | 746 ms | 2.0 s | 0 | 0.099 | 0.007 | 5.9 s |
| `cap-1000-jitter-each` | 4 ms | 386 ms | 1.1 s | 2.7 s | 0 | 0.096 | 0.005 | 5.5 s |
| `cap-1000-jitter-none` | 4 ms | 370 ms | 885 ms | 2.2 s | 0 | 0.103 | 0.009 | 8.0 s |
| `cap-1000-twice` | 4 ms | 356 ms | 713 ms | 1.6 s | 0 | 0.101 | 0.008 | 7.7 s |
| `cap-500` | 4 ms | 373 ms | 656 ms | 1.5 s | 0 | 0.106 | 0.014 | 3.4 s |
| `cap-none` | 4 ms | 397 ms | 1.6 s | 24.2 s | 4 | 0.096 | 0.006 | 9.6 s |
| `floor-100` | 4 ms | 385 ms | 1.1 s | 4.5 s | 0 | 0.100 | 0.008 | 9.4 s |
| `floor-300` | 4 ms | 393 ms | 1.2 s | 4.0 s | 0 | 0.098 | 0.006 | 8.9 s |
| `floor-50` | 4 ms | 385 ms | 1.1 s | 4.5 s | 0 | 0.100 | 0.008 | 9.4 s |
| `floor-500` | 4 ms | 513 ms | 1.6 s | 4.6 s | 0 | 0.094 | 0.004 | 9.2 s |
| `jitter-decorrelated` | 4 ms | 422 ms | 1.8 s | 4.9 s | 0 | 0.094 | 0.001 | 9.5 s |
| `jitter-each` | 4 ms | 395 ms | 1.3 s | 5.3 s | 0 | 0.093 | 0.005 | 9.8 s |
| `jitter-full` | 4 ms | 326 ms | 627 ms | 2.0 s | 0 | 0.332 | 0.233 | 6.0 s |
| `jitter-none` | 4 ms | 381 ms | 873 ms | 3.3 s | 0 | 0.100 | 0.010 | 7.6 s |
| `jitter-once` | 4 ms | 395 ms | 1.4 s | 4.6 s | 0 | 0.094 | 0.005 | 9.0 s |
| `largest-of-8` | 4 ms | 393 ms | 1.2 s | 4.6 s | 0 | 0.097 | 0.005 | 9.8 s |
| `log` | 4 ms | 357 ms | 682 ms | 1.6 s | 0 | 0.099 | 0.008 | 3.8 s |
| `log-cap-none` | 4 ms | 356 ms | 688 ms | 1.9 s | 0 | 0.100 | 0.008 | 4.8 s |
| `loglog` | 4 ms | 368 ms | 768 ms | 2.0 s | 0 | 0.100 | 0.007 | 5.6 s |
| `loglog-cap-none` | 4 ms | 364 ms | 774 ms | 2.8 s | 0 | 0.098 | 0.007 | 7.7 s |
| `nlogn` | 4 ms | 375 ms | 955 ms | 2.3 s | 0 | 0.099 | 0.006 | 6.9 s |
| `nlogn-cap-none` | 4 ms | 399 ms | 1.8 s | 14.9 s | 6 | 0.097 | 0.006 | 9.8 s |
| `no-extra` | 4 ms | 376 ms | 1.0 s | 4.5 s | 0 | 0.115 | 0.019 | 9.7 s |
| `no-extra-floor-100` | 4 ms | 343 ms | 761 ms | 3.9 s | 0 | 0.146 | 0.051 | 8.7 s |
| `unclear-first` | 4 ms | 724 ms | 3.0 s | 7.6 s | 0 | 0.091 | 0.003 | 9.3 s |
| `unclear-ignore` | 4 ms | 356 ms | 764 ms | 2.6 s | 0 | 0.098 | 0.007 | 8.3 s |
| `window-double` | 4 ms | 384 ms | 1.1 s | 8.4 s | 2 | 0.101 | 0.010 | 9.6 s |
| `window-double-1000` | 4 ms | 361 ms | 801 ms | 2.2 s | 0 | 0.101 | 0.010 | 8.6 s |
| `window-log` | 4 ms | 339 ms | 607 ms | 1.5 s | 0 | 0.101 | 0.011 | 5.2 s |
| `window-loglog` | 4 ms | 360 ms | 721 ms | 3.2 s | 0 | 0.104 | 0.010 | 9.2 s |
| `window-loglog-1000` | 4 ms | 345 ms | 648 ms | 1.5 s | 0 | 0.102 | 0.010 | 6.0 s |

### At home, beside audio in the same direction

| Rule | Median | 95th percentile | 99th | 99.9th | Never arrived | Copies for each message | Needless | Longest from first to last copy |
|---|---|---|---|---|---|---|---|---|
| `coap` | 16 ms | 2.9 s | 23.3 s | 152.6 s | 1 | 0.087 | 0.000 | 44.5 s |
| `fixed-1000` | 8 ms | 1.1 s | 4.7 s | 25.9 s | 1 | 0.093 | 0.002 | 22.2 s |
| `fixed-500` | 7 ms | 580 ms | 1.5 s | 12.7 s | 0 | 0.124 | 0.030 | 10.8 s |
| `fixed-200` | 7 ms | 385 ms | 763 ms | 2.0 s | 0 | 0.298 | 0.193 | 4.4 s |
| `x33` | 7 ms | 343 ms | 565 ms | 1.1 s | 0 | 2.037 | 1.892 | 3.4 s |
| `chosen` | 7 ms | 407 ms | 1.0 s | 2.5 s | 0 | 0.113 | 0.015 | 5.5 s |
| `base` | 7 ms | 409 ms | 1.1 s | 4.0 s | 0 | 0.111 | 0.015 | 9.5 s |
| `backoff-half` | 7 ms | 407 ms | 978 ms | 2.5 s | 0 | 0.113 | 0.015 | 7.2 s |
| `backoff-none` | 7 ms | 407 ms | 898 ms | 2.1 s | 0 | 0.115 | 0.016 | 4.1 s |
| `backoff-triple` | 7 ms | 411 ms | 1.2 s | 4.8 s | 0 | 0.111 | 0.015 | 9.6 s |
| `backoff-twice-then-double` | 7 ms | 408 ms | 956 ms | 2.8 s | 0 | 0.116 | 0.016 | 9.7 s |
| `cap-1000` | 7 ms | 408 ms | 980 ms | 2.2 s | 0 | 0.116 | 0.018 | 4.9 s |
| `cap-1000-first-500` | 7 ms | 408 ms | 911 ms | 2.1 s | 0 | 0.117 | 0.018 | 4.9 s |
| `cap-1000-half` | 7 ms | 407 ms | 983 ms | 2.1 s | 0 | 0.115 | 0.018 | 5.1 s |
| `cap-1000-ignore` | 7 ms | 408 ms | 959 ms | 2.0 s | 0 | 0.115 | 0.018 | 5.6 s |
| `cap-1000-jitter-each` | 7 ms | 409 ms | 1.2 s | 3.0 s | 0 | 0.113 | 0.012 | 9.3 s |
| `cap-1000-jitter-none` | 7 ms | 404 ms | 880 ms | 2.2 s | 0 | 0.128 | 0.028 | 6.1 s |
| `cap-1000-twice` | 7 ms | 408 ms | 904 ms | 1.9 s | 0 | 0.118 | 0.019 | 6.2 s |
| `cap-500` | 7 ms | 406 ms | 780 ms | 1.6 s | 0 | 0.146 | 0.050 | 3.4 s |
| `cap-none` | 7 ms | 410 ms | 1.2 s | 8.1 s | 2 | 0.109 | 0.015 | 9.7 s |
| `floor-100` | 7 ms | 409 ms | 1.1 s | 4.5 s | 0 | 0.112 | 0.016 | 9.5 s |
| `floor-300` | 7 ms | 409 ms | 1.1 s | 4.5 s | 0 | 0.108 | 0.014 | 9.5 s |
| `floor-50` | 7 ms | 409 ms | 1.1 s | 4.5 s | 0 | 0.112 | 0.016 | 9.5 s |
| `floor-500` | 7 ms | 560 ms | 1.7 s | 5.6 s | 1 | 0.106 | 0.009 | 9.8 s |
| `jitter-decorrelated` | 7 ms | 463 ms | 1.7 s | 3.9 s | 0 | 0.098 | 0.003 | 8.2 s |
| `jitter-each` | 7 ms | 416 ms | 1.4 s | 5.8 s | 1 | 0.109 | 0.010 | 9.9 s |
| `jitter-full` | 7 ms | 387 ms | 730 ms | 1.9 s | 0 | 0.444 | 0.336 | 5.8 s |
| `jitter-none` | 7 ms | 407 ms | 1.0 s | 3.9 s | 0 | 0.121 | 0.024 | 8.5 s |
| `jitter-once` | 7 ms | 410 ms | 1.2 s | 3.7 s | 0 | 0.103 | 0.010 | 8.8 s |
| `largest-of-8` | 7 ms | 410 ms | 1.3 s | 4.0 s | 0 | 0.106 | 0.007 | 9.3 s |
| `log` | 7 ms | 407 ms | 900 ms | 1.9 s | 0 | 0.116 | 0.018 | 4.6 s |
| `log-cap-none` | 7 ms | 406 ms | 928 ms | 2.4 s | 0 | 0.113 | 0.015 | 6.9 s |
| `loglog` | 7 ms | 407 ms | 923 ms | 2.1 s | 0 | 0.117 | 0.018 | 5.5 s |
| `loglog-cap-none` | 7 ms | 408 ms | 987 ms | 3.0 s | 0 | 0.115 | 0.015 | 7.6 s |
| `nlogn` | 7 ms | 408 ms | 954 ms | 2.1 s | 0 | 0.115 | 0.018 | 4.3 s |
| `nlogn-cap-none` | 7 ms | 409 ms | 1.2 s | 4.7 s | 0 | 0.111 | 0.015 | 9.2 s |
| `no-extra` | 6 ms | 406 ms | 992 ms | 3.6 s | 0 | 0.140 | 0.042 | 9.2 s |
| `no-extra-floor-100` | 7 ms | 402 ms | 950 ms | 3.7 s | 0 | 0.185 | 0.081 | 9.2 s |
| `unclear-first` | 7 ms | 444 ms | 2.2 s | 6.0 s | 2 | 0.107 | 0.011 | 9.5 s |
| `unclear-ignore` | 7 ms | 408 ms | 1.0 s | 3.1 s | 0 | 0.114 | 0.015 | 8.8 s |
| `window-double` | 7 ms | 408 ms | 1.1 s | 10.7 s | 1 | 0.123 | 0.025 | 9.4 s |
| `window-double-1000` | 7 ms | 405 ms | 889 ms | 2.0 s | 0 | 0.127 | 0.029 | 5.5 s |
| `window-log` | 7 ms | 403 ms | 839 ms | 2.1 s | 0 | 0.123 | 0.025 | 4.6 s |
| `window-loglog` | 7 ms | 406 ms | 879 ms | 2.3 s | 0 | 0.126 | 0.025 | 8.8 s |
| `window-loglog-1000` | 7 ms | 404 ms | 842 ms | 1.8 s | 0 | 0.129 | 0.029 | 4.7 s |

### With 300 ms of internet in between, beside nothing else

| Rule | Median | 95th percentile | 99th | 99.9th | Never arrived | Copies for each message | Needless | Longest from first to last copy |
|---|---|---|---|---|---|---|---|---|
| `coap` | 157 ms | 15.2 s | 103.5 s | 146.9 s | 0 | 0.103 | 0.000 | 45.0 s |
| `fixed-1000` | 154 ms | 1.4 s | 14.1 s | 39.9 s | 1 | 0.101 | 0.002 | 22.4 s |
| `fixed-500` | 154 ms | 695 ms | 2.2 s | 15.0 s | 0 | 0.191 | 0.091 | 11.1 s |
| `fixed-200` | 154 ms | 474 ms | 758 ms | 2.6 s | 0 | 1.073 | 0.964 | 4.4 s |
| `x33` | 154 ms | 452 ms | 573 ms | 911 ms | 0 | 5.441 | 5.307 | 2.4 s |
| `chosen` | 154 ms | 664 ms | 1.6 s | 3.6 s | 0 | 0.109 | 0.004 | 7.9 s |
| `base` | 154 ms | 763 ms | 3.3 s | 10.3 s | 0 | 0.104 | 0.004 | 10.0 s |
| `backoff-half` | 154 ms | 731 ms | 2.5 s | 8.3 s | 0 | 0.109 | 0.004 | 9.4 s |
| `backoff-none` | 154 ms | 591 ms | 1.4 s | 3.5 s | 0 | 0.105 | 0.005 | 6.5 s |
| `backoff-triple` | 154 ms | 817 ms | 3.8 s | 10.4 s | 0 | 0.106 | 0.004 | 9.9 s |
| `backoff-twice-then-double` | 154 ms | 682 ms | 1.9 s | 7.4 s | 0 | 0.108 | 0.004 | 9.3 s |
| `cap-1000` | 154 ms | 645 ms | 1.6 s | 3.3 s | 0 | 0.110 | 0.007 | 6.7 s |
| `cap-1000-first-500` | 154 ms | 645 ms | 1.5 s | 3.2 s | 0 | 0.110 | 0.007 | 6.6 s |
| `cap-1000-half` | 154 ms | 652 ms | 1.5 s | 3.4 s | 0 | 0.112 | 0.007 | 9.0 s |
| `cap-1000-ignore` | 154 ms | 649 ms | 1.5 s | 4.0 s | 0 | 0.112 | 0.007 | 8.7 s |
| `cap-1000-jitter-each` | 154 ms | 717 ms | 1.7 s | 4.2 s | 0 | 0.107 | 0.004 | 9.7 s |
| `cap-1000-jitter-none` | 154 ms | 602 ms | 1.3 s | 3.0 s | 0 | 0.115 | 0.013 | 8.8 s |
| `cap-1000-twice` | 154 ms | 642 ms | 1.4 s | 3.9 s | 0 | 0.110 | 0.007 | 6.7 s |
| `cap-500` | 154 ms | 574 ms | 887 ms | 1.8 s | 0 | 0.244 | 0.138 | 4.1 s |
| `cap-none` | 154 ms | 1.2 s | 18.4 s | never | 21 | 0.102 | 0.004 | 9.7 s |
| `floor-100` | 154 ms | 763 ms | 3.3 s | 10.3 s | 0 | 0.104 | 0.004 | 10.0 s |
| `floor-300` | 154 ms | 763 ms | 3.3 s | 10.3 s | 0 | 0.104 | 0.004 | 10.0 s |
| `floor-50` | 154 ms | 763 ms | 3.3 s | 10.3 s | 0 | 0.104 | 0.004 | 10.0 s |
| `floor-500` | 154 ms | 796 ms | 3.6 s | 10.3 s | 0 | 0.106 | 0.004 | 10.0 s |
| `jitter-decorrelated` | 154 ms | 1.0 s | 2.8 s | 6.8 s | 0 | 0.100 | 0.000 | 9.4 s |
| `jitter-each` | 154 ms | 876 ms | 3.6 s | 10.4 s | 0 | 0.106 | 0.003 | 9.8 s |
| `jitter-full` | 154 ms | 557 ms | 1.5 s | 3.3 s | 0 | 0.614 | 0.505 | 7.0 s |
| `jitter-none` | 154 ms | 700 ms | 2.7 s | 8.6 s | 0 | 0.113 | 0.009 | 9.7 s |
| `jitter-once` | 154 ms | 843 ms | 3.1 s | 8.3 s | 0 | 0.104 | 0.003 | 9.5 s |
| `largest-of-8` | 154 ms | 1.1 s | 3.9 s | 9.4 s | 0 | 0.102 | 0.001 | 9.7 s |
| `log` | 154 ms | 611 ms | 1.4 s | 2.7 s | 0 | 0.107 | 0.007 | 6.8 s |
| `log-cap-none` | 154 ms | 672 ms | 1.7 s | 9.1 s | 0 | 0.109 | 0.004 | 9.8 s |
| `loglog` | 154 ms | 622 ms | 1.5 s | 3.4 s | 0 | 0.110 | 0.007 | 6.7 s |
| `loglog-cap-none` | 154 ms | 700 ms | 2.6 s | 11.9 s | 2 | 0.105 | 0.004 | 9.9 s |
| `nlogn` | 154 ms | 645 ms | 1.6 s | 3.3 s | 0 | 0.110 | 0.007 | 6.7 s |
| `nlogn-cap-none` | 154 ms | 1.5 s | 22.3 s | never | 22 | 0.101 | 0.004 | 9.8 s |
| `no-extra` | 154 ms | 653 ms | 3.0 s | 7.8 s | 1 | 0.142 | 0.036 | 9.1 s |
| `no-extra-floor-100` | 154 ms | 653 ms | 3.0 s | 7.8 s | 1 | 0.142 | 0.036 | 9.1 s |
| `unclear-first` | 154 ms | 1.8 s | 4.9 s | 9.5 s | 0 | 0.102 | 0.001 | 9.6 s |
| `unclear-ignore` | 154 ms | 668 ms | 2.0 s | 7.4 s | 0 | 0.105 | 0.004 | 9.6 s |
| `window-double` | 154 ms | 874 ms | 13.1 s | never | 22 | 0.106 | 0.009 | 9.9 s |
| `window-double-1000` | 154 ms | 600 ms | 1.2 s | 3.2 s | 0 | 0.113 | 0.012 | 8.1 s |
| `window-log` | 154 ms | 618 ms | 1.4 s | 4.3 s | 0 | 0.115 | 0.010 | 9.1 s |
| `window-loglog` | 154 ms | 652 ms | 2.0 s | 11.0 s | 1 | 0.115 | 0.009 | 9.6 s |
| `window-loglog-1000` | 154 ms | 601 ms | 1.3 s | 3.1 s | 0 | 0.117 | 0.013 | 9.1 s |

### With 300 ms of internet in between, beside audio in the same direction

| Rule | Median | 95th percentile | 99th | 99.9th | Never arrived | Copies for each message | Needless | Longest from first to last copy |
|---|---|---|---|---|---|---|---|---|
| `coap` | 172 ms | 12.7 s | 55.5 s | 107.4 s | 1 | 0.103 | 0.000 | 44.6 s |
| `fixed-1000` | 161 ms | 1.5 s | 9.6 s | 37.3 s | 0 | 0.119 | 0.013 | 22.4 s |
| `fixed-500` | 157 ms | 755 ms | 2.5 s | 17.2 s | 2 | 0.263 | 0.160 | 11.2 s |
| `fixed-200` | 157 ms | 540 ms | 937 ms | 3.6 s | 1 | 1.136 | 1.030 | 4.4 s |
| `x33` | 157 ms | 492 ms | 719 ms | 1.2 s | 0 | 5.619 | 5.481 | 5.4 s |
| `chosen` | 157 ms | 691 ms | 1.8 s | 4.4 s | 0 | 0.128 | 0.028 | 9.0 s |
| `base` | 158 ms | 770 ms | 2.7 s | 7.3 s | 0 | 0.129 | 0.027 | 9.7 s |
| `backoff-half` | 158 ms | 729 ms | 2.2 s | 6.8 s | 0 | 0.128 | 0.028 | 9.8 s |
| `backoff-none` | 157 ms | 673 ms | 1.5 s | 3.4 s | 0 | 0.130 | 0.029 | 7.7 s |
| `backoff-triple` | 158 ms | 781 ms | 3.2 s | 8.8 s | 0 | 0.126 | 0.027 | 9.8 s |
| `backoff-twice-then-double` | 157 ms | 728 ms | 2.0 s | 8.0 s | 0 | 0.130 | 0.029 | 9.9 s |
| `cap-1000` | 157 ms | 706 ms | 1.6 s | 3.5 s | 0 | 0.146 | 0.042 | 6.4 s |
| `cap-1000-first-500` | 157 ms | 700 ms | 1.6 s | 3.7 s | 0 | 0.146 | 0.043 | 6.4 s |
| `cap-1000-half` | 157 ms | 703 ms | 1.6 s | 3.6 s | 0 | 0.148 | 0.042 | 7.7 s |
| `cap-1000-ignore` | 157 ms | 692 ms | 1.5 s | 3.3 s | 0 | 0.143 | 0.042 | 5.6 s |
| `cap-1000-jitter-each` | 158 ms | 773 ms | 1.8 s | 4.2 s | 0 | 0.131 | 0.026 | 9.1 s |
| `cap-1000-jitter-none` | 157 ms | 644 ms | 1.4 s | 3.3 s | 0 | 0.192 | 0.089 | 8.9 s |
| `cap-1000-twice` | 157 ms | 681 ms | 1.4 s | 3.1 s | 0 | 0.144 | 0.042 | 8.0 s |
| `cap-500` | 157 ms | 659 ms | 1.0 s | 1.8 s | 0 | 0.345 | 0.242 | 3.9 s |
| `cap-none` | 158 ms | 917 ms | 8.6 s | 25.7 s | 10 | 0.125 | 0.027 | 10.0 s |
| `floor-100` | 158 ms | 770 ms | 2.7 s | 7.3 s | 0 | 0.129 | 0.027 | 9.7 s |
| `floor-300` | 158 ms | 770 ms | 2.7 s | 7.3 s | 0 | 0.129 | 0.027 | 9.7 s |
| `floor-50` | 158 ms | 770 ms | 2.7 s | 7.3 s | 0 | 0.129 | 0.027 | 9.7 s |
| `floor-500` | 158 ms | 813 ms | 2.9 s | 8.2 s | 0 | 0.130 | 0.023 | 9.7 s |
| `jitter-decorrelated` | 158 ms | 1.1 s | 3.1 s | 8.8 s | 0 | 0.106 | 0.005 | 9.9 s |
| `jitter-each` | 158 ms | 853 ms | 3.1 s | 9.7 s | 0 | 0.116 | 0.015 | 9.9 s |
| `jitter-full` | 157 ms | 558 ms | 1.1 s | 2.7 s | 0 | 0.948 | 0.838 | 4.9 s |
| `jitter-none` | 158 ms | 678 ms | 2.0 s | 5.8 s | 0 | 0.170 | 0.068 | 9.3 s |
| `jitter-once` | 158 ms | 850 ms | 3.1 s | 9.0 s | 0 | 0.122 | 0.016 | 9.5 s |
| `largest-of-8` | 158 ms | 981 ms | 3.0 s | 7.6 s | 0 | 0.102 | 0.002 | 9.8 s |
| `log` | 157 ms | 679 ms | 1.4 s | 2.7 s | 0 | 0.142 | 0.042 | 6.3 s |
| `log-cap-none` | 157 ms | 696 ms | 1.8 s | 4.9 s | 0 | 0.131 | 0.028 | 8.9 s |
| `loglog` | 157 ms | 685 ms | 1.5 s | 3.2 s | 0 | 0.144 | 0.042 | 5.4 s |
| `loglog-cap-none` | 158 ms | 739 ms | 2.9 s | 12.5 s | 2 | 0.129 | 0.027 | 10.0 s |
| `nlogn` | 157 ms | 703 ms | 1.6 s | 3.5 s | 0 | 0.145 | 0.042 | 8.2 s |
| `nlogn-cap-none` | 158 ms | 876 ms | 6.1 s | 20.5 s | 3 | 0.125 | 0.027 | 9.8 s |
| `no-extra` | 157 ms | 638 ms | 1.9 s | 7.0 s | 0 | 0.244 | 0.141 | 9.5 s |
| `no-extra-floor-100` | 157 ms | 638 ms | 1.9 s | 7.0 s | 0 | 0.244 | 0.141 | 9.5 s |
| `unclear-first` | 160 ms | 1.2 s | 4.3 s | 9.4 s | 0 | 0.122 | 0.020 | 9.7 s |
| `unclear-ignore` | 158 ms | 749 ms | 2.3 s | 7.4 s | 0 | 0.132 | 0.028 | 10.0 s |
| `window-double` | 158 ms | 803 ms | 8.4 s | 24.5 s | 9 | 0.170 | 0.067 | 10.0 s |
| `window-double-1000` | 157 ms | 646 ms | 1.4 s | 3.2 s | 0 | 0.192 | 0.088 | 5.8 s |
| `window-log` | 157 ms | 646 ms | 1.5 s | 4.5 s | 0 | 0.174 | 0.071 | 6.5 s |
| `window-loglog` | 157 ms | 677 ms | 2.0 s | 9.8 s | 2 | 0.176 | 0.070 | 9.2 s |
| `window-loglog-1000` | 157 ms | 642 ms | 1.3 s | 3.0 s | 0 | 0.193 | 0.088 | 8.8 s |

### The round trip goes from 20 to 800 ms halfway, beside nothing else

| Rule | Median | 95th percentile | 99th | 99.9th | Never arrived | Copies for each message | Needless | Longest from first to last copy |
|---|---|---|---|---|---|---|---|---|
| `coap` | 401 ms | 7.2 s | 52.8 s | 114.7 s | 0 | 0.096 | 0.000 | 44.9 s |
| `fixed-1000` | 401 ms | 1.6 s | 18.4 s | 43.0 s | 1 | 0.122 | 0.025 | 22.4 s |
| `fixed-500` | 401 ms | 763 ms | 2.1 s | 18.6 s | 1 | 0.563 | 0.466 | 11.1 s |
| `fixed-200` | 401 ms | 647 ms | 869 ms | 3.5 s | 0 | 1.061 | 0.958 | 4.4 s |
| `x33` | 401 ms | 597 ms | 806 ms | 1.1 s | 0 | 4.548 | 4.421 | 2.4 s |
| `chosen` | 401 ms | 823 ms | 3.0 s | 8.3 s | 0 | 0.118 | 0.018 | 9.4 s |
| `base` | 401 ms | 1.0 s | 4.3 s | 10.5 s | 1 | 0.115 | 0.015 | 9.9 s |
| `backoff-half` | 401 ms | 872 ms | 3.6 s | 8.8 s | 0 | 0.120 | 0.023 | 9.6 s |
| `backoff-none` | 401 ms | 660 ms | 1.1 s | 3.2 s | 0 | 1.136 | 1.037 | 9.3 s |
| `backoff-triple` | 401 ms | 1.1 s | 4.4 s | 10.7 s | 0 | 0.110 | 0.012 | 9.8 s |
| `backoff-twice-then-double` | 401 ms | 813 ms | 3.0 s | 9.4 s | 0 | 0.207 | 0.109 | 9.8 s |
| `cap-1000` | 401 ms | 787 ms | 1.8 s | 4.3 s | 0 | 0.160 | 0.061 | 8.9 s |
| `cap-1000-first-500` | 401 ms | 784 ms | 1.7 s | 4.3 s | 0 | 0.161 | 0.062 | 8.9 s |
| `cap-1000-half` | 401 ms | 770 ms | 1.7 s | 3.8 s | 0 | 0.164 | 0.067 | 8.9 s |
| `cap-1000-ignore` | 401 ms | 672 ms | 1.2 s | 2.7 s | 0 | 0.724 | 0.624 | 6.7 s |
| `cap-1000-jitter-each` | 401 ms | 804 ms | 1.9 s | 4.1 s | 0 | 0.135 | 0.039 | 6.4 s |
| `cap-1000-jitter-none` | 401 ms | 771 ms | 1.6 s | 3.5 s | 0 | 0.213 | 0.112 | 6.8 s |
| `cap-1000-twice` | 401 ms | 743 ms | 1.6 s | 3.6 s | 0 | 0.250 | 0.151 | 6.7 s |
| `cap-500` | 401 ms | 708 ms | 1.0 s | 1.7 s | 0 | 0.659 | 0.558 | 4.2 s |
| `cap-none` | 401 ms | 2.3 s | 26.6 s | never | 24 | 0.110 | 0.016 | 9.9 s |
| `floor-100` | 401 ms | 1.0 s | 4.1 s | 10.5 s | 0 | 0.116 | 0.016 | 9.2 s |
| `floor-300` | 401 ms | 1.1 s | 4.1 s | 9.9 s | 0 | 0.113 | 0.014 | 9.3 s |
| `floor-50` | 401 ms | 1.0 s | 4.1 s | 10.5 s | 0 | 0.116 | 0.016 | 9.2 s |
| `floor-500` | 401 ms | 1.2 s | 4.6 s | 10.8 s | 1 | 0.108 | 0.008 | 9.8 s |
| `jitter-decorrelated` | 401 ms | 1.2 s | 3.7 s | 9.9 s | 0 | 0.106 | 0.008 | 9.5 s |
| `jitter-each` | 401 ms | 1.2 s | 5.1 s | 13.0 s | 2 | 0.109 | 0.013 | 9.9 s |
| `jitter-full` | 401 ms | 724 ms | 1.8 s | 3.0 s | 0 | 0.574 | 0.473 | 5.4 s |
| `jitter-none` | 401 ms | 824 ms | 3.3 s | 10.1 s | 0 | 0.119 | 0.021 | 9.7 s |
| `jitter-once` | 401 ms | 1.1 s | 4.1 s | 11.4 s | 0 | 0.107 | 0.012 | 10.0 s |
| `largest-of-8` | 401 ms | 1.2 s | 4.6 s | 10.0 s | 1 | 0.111 | 0.013 | 9.4 s |
| `log` | 401 ms | 757 ms | 1.6 s | 4.0 s | 0 | 0.192 | 0.094 | 7.7 s |
| `log-cap-none` | 401 ms | 821 ms | 3.1 s | 16.0 s | 0 | 0.147 | 0.051 | 8.8 s |
| `loglog` | 401 ms | 766 ms | 1.6 s | 3.7 s | 0 | 0.168 | 0.071 | 8.9 s |
| `loglog-cap-none` | 401 ms | 976 ms | 7.2 s | 28.9 s | 2 | 0.123 | 0.026 | 9.9 s |
| `nlogn` | 401 ms | 785 ms | 1.7 s | 3.9 s | 0 | 0.160 | 0.061 | 8.9 s |
| `nlogn-cap-none` | 401 ms | 2.2 s | 21.9 s | never | 21 | 0.109 | 0.015 | 10.0 s |
| `no-extra` | 401 ms | 972 ms | 4.3 s | 11.5 s | 0 | 0.129 | 0.027 | 10.0 s |
| `no-extra-floor-100` | 401 ms | 866 ms | 3.7 s | 8.8 s | 0 | 0.156 | 0.053 | 9.4 s |
| `unclear-first` | 401 ms | 2.1 s | 5.6 s | 13.5 s | 1 | 0.106 | 0.008 | 9.6 s |
| `unclear-ignore` | 401 ms | 703 ms | 1.4 s | 5.3 s | 0 | 0.711 | 0.610 | 9.1 s |
| `window-double` | 401 ms | 1.6 s | 31.2 s | 103.4 s | 18 | 0.116 | 0.022 | 10.0 s |
| `window-double-1000` | 401 ms | 773 ms | 1.6 s | 3.8 s | 0 | 0.211 | 0.111 | 7.6 s |
| `window-log` | 401 ms | 808 ms | 2.9 s | 12.5 s | 0 | 0.162 | 0.063 | 9.1 s |
| `window-loglog` | 401 ms | 824 ms | 4.0 s | 21.0 s | 3 | 0.131 | 0.034 | 10.0 s |
| `window-loglog-1000` | 401 ms | 763 ms | 1.6 s | 3.9 s | 0 | 0.222 | 0.122 | 7.6 s |

### The round trip goes from 20 to 800 ms halfway, beside audio in the same direction

| Rule | Median | 95th percentile | 99th | 99.9th | Never arrived | Copies for each message | Needless | Longest from first to last copy |
|---|---|---|---|---|---|---|---|---|
| `coap` | 401 ms | 7.1 s | 59.8 s | 112.3 s | 1 | 0.096 | 0.002 | 44.4 s |
| `fixed-1000` | 401 ms | 1.7 s | 13.9 s | 39.0 s | 1 | 0.221 | 0.120 | 22.2 s |
| `fixed-500` | 401 ms | 882 ms | 2.4 s | 17.5 s | 3 | 0.594 | 0.496 | 11.2 s |
| `fixed-200` | 401 ms | 723 ms | 1.3 s | 3.9 s | 1 | 1.154 | 1.045 | 4.5 s |
| `x33` | 401 ms | 648 ms | 977 ms | 1.7 s | 0 | 4.726 | 4.585 | 3.4 s |
| `chosen` | 401 ms | 1.1 s | 3.2 s | 8.4 s | 1 | 0.167 | 0.064 | 9.2 s |
| `base` | 401 ms | 1.3 s | 4.1 s | 10.3 s | 1 | 0.161 | 0.057 | 9.2 s |
| `backoff-half` | 401 ms | 1.1 s | 3.5 s | 8.4 s | 0 | 0.162 | 0.060 | 9.0 s |
| `backoff-none` | 401 ms | 1.0 s | 2.8 s | 8.1 s | 0 | 0.170 | 0.067 | 9.0 s |
| `backoff-triple` | 401 ms | 1.3 s | 4.1 s | 10.6 s | 0 | 0.159 | 0.056 | 9.6 s |
| `backoff-twice-then-double` | 401 ms | 1.0 s | 3.0 s | 8.8 s | 0 | 0.166 | 0.064 | 9.5 s |
| `cap-1000` | 401 ms | 930 ms | 1.9 s | 3.9 s | 0 | 0.311 | 0.209 | 5.8 s |
| `cap-1000-first-500` | 401 ms | 900 ms | 1.9 s | 3.9 s | 0 | 0.310 | 0.210 | 6.6 s |
| `cap-1000-half` | 401 ms | 896 ms | 2.0 s | 4.3 s | 0 | 0.311 | 0.210 | 9.2 s |
| `cap-1000-ignore` | 401 ms | 924 ms | 1.9 s | 4.1 s | 0 | 0.313 | 0.210 | 6.5 s |
| `cap-1000-jitter-each` | 401 ms | 963 ms | 2.1 s | 5.3 s | 0 | 0.244 | 0.142 | 7.5 s |
| `cap-1000-jitter-none` | 401 ms | 838 ms | 1.7 s | 3.3 s | 0 | 0.406 | 0.304 | 6.0 s |
| `cap-1000-twice` | 401 ms | 900 ms | 1.9 s | 4.2 s | 0 | 0.316 | 0.212 | 9.1 s |
| `cap-500` | 401 ms | 798 ms | 1.3 s | 2.2 s | 0 | 0.835 | 0.734 | 3.9 s |
| `cap-none` | 401 ms | 2.0 s | 16.3 s | 61.4 s | 19 | 0.156 | 0.055 | 9.9 s |
| `floor-100` | 401 ms | 1.2 s | 4.0 s | 10.3 s | 2 | 0.162 | 0.059 | 9.1 s |
| `floor-300` | 401 ms | 1.3 s | 4.0 s | 11.0 s | 1 | 0.157 | 0.056 | 9.3 s |
| `floor-50` | 401 ms | 1.2 s | 4.0 s | 10.3 s | 2 | 0.162 | 0.059 | 9.1 s |
| `floor-500` | 401 ms | 1.4 s | 4.3 s | 9.6 s | 0 | 0.154 | 0.052 | 9.4 s |
| `jitter-decorrelated` | 401 ms | 1.5 s | 4.0 s | 8.6 s | 0 | 0.115 | 0.015 | 9.2 s |
| `jitter-each` | 401 ms | 1.5 s | 5.0 s | 15.6 s | 0 | 0.131 | 0.030 | 9.6 s |
| `jitter-full` | 401 ms | 795 ms | 1.7 s | 4.0 s | 0 | 0.880 | 0.769 | 7.4 s |
| `jitter-none` | 401 ms | 1.1 s | 3.2 s | 8.8 s | 0 | 0.244 | 0.141 | 9.3 s |
| `jitter-once` | 401 ms | 1.4 s | 4.7 s | 12.4 s | 0 | 0.132 | 0.029 | 9.6 s |
| `largest-of-8` | 401 ms | 1.8 s | 5.0 s | 10.3 s | 2 | 0.115 | 0.011 | 9.6 s |
| `log` | 401 ms | 888 ms | 1.9 s | 4.5 s | 0 | 0.318 | 0.214 | 9.0 s |
| `log-cap-none` | 401 ms | 1.1 s | 3.8 s | 9.5 s | 1 | 0.166 | 0.060 | 9.6 s |
| `loglog` | 401 ms | 910 ms | 2.0 s | 4.0 s | 0 | 0.314 | 0.211 | 8.8 s |
| `loglog-cap-none` | 401 ms | 1.2 s | 5.4 s | 21.7 s | 2 | 0.159 | 0.058 | 9.7 s |
| `nlogn` | 401 ms | 905 ms | 1.9 s | 3.9 s | 0 | 0.309 | 0.208 | 6.5 s |
| `nlogn-cap-none` | 401 ms | 1.7 s | 14.6 s | 40.8 s | 6 | 0.152 | 0.055 | 9.9 s |
| `no-extra` | 401 ms | 1.2 s | 3.6 s | 9.6 s | 0 | 0.239 | 0.137 | 8.9 s |
| `no-extra-floor-100` | 401 ms | 1.2 s | 3.9 s | 9.8 s | 0 | 0.269 | 0.168 | 9.4 s |
| `unclear-first` | 401 ms | 1.8 s | 5.9 s | 11.9 s | 1 | 0.141 | 0.036 | 9.4 s |
| `unclear-ignore` | 401 ms | 1.2 s | 3.6 s | 8.3 s | 1 | 0.171 | 0.063 | 8.3 s |
| `window-double` | 401 ms | 1.5 s | 20.5 s | 54.4 s | 18 | 0.239 | 0.138 | 9.8 s |
| `window-double-1000` | 401 ms | 907 ms | 1.9 s | 4.3 s | 0 | 0.406 | 0.295 | 6.0 s |
| `window-log` | 401 ms | 992 ms | 2.7 s | 12.9 s | 0 | 0.254 | 0.151 | 9.0 s |
| `window-loglog` | 401 ms | 1.1 s | 3.8 s | 15.8 s | 4 | 0.248 | 0.144 | 9.8 s |
| `window-loglog-1000` | 401 ms | 886 ms | 1.8 s | 4.6 s | 0 | 0.406 | 0.298 | 8.6 s |

## 50 devices at once

Each sends 3 messages to a coordinator that holds 8 packets, one after the other. Without the limit of 10 s, except in the last column.

### 5 ms of work for each message

| Rule | 95% ready after | With the same random numbers in each device | If they start within 2 s | Packets for each device | If they start within 2 s | Gave up, with the limit |
|---|---|---|---|---|---|---|
| `coap` | 3.0 s | never | 1.9 s | 3.84 | 3.00 | 0% |
| `fixed-1000` | 3.8 s | never | 1.9 s | 4.02 | 3.00 | 0% |
| `fixed-500` | 2.2 s | never | 1.9 s | 4.36 | 3.00 | 0% |
| `fixed-200` | 1.1 s | never | 1.9 s | 4.60 | 3.00 | 0% |
| `x33` | 2.4 s | 2.4 s | 1.9 s | 9.06 | 3.00 | 0% |
| `chosen` | 2.4 s | 5.6 s | 1.9 s | 4.36 | 3.00 | 0% |
| `base` | 3.6 s | 10.1 s | 1.9 s | 4.35 | 3.00 | 0% |
| `backoff-half` | 3.0 s | 9.5 s | 1.9 s | 4.35 | 3.00 | 0% |
| `backoff-none` | 2.4 s | 5.6 s | 1.9 s | 4.36 | 3.00 | 0% |
| `backoff-triple` | 3.6 s | 10.1 s | 1.9 s | 4.35 | 3.00 | 0% |
| `backoff-twice-then-double` | 2.4 s | 9.0 s | 1.9 s | 4.36 | 3.00 | 0% |
| `cap-1000` | 2.4 s | 5.6 s | 1.9 s | 4.36 | 3.00 | 0% |
| `cap-1000-first-500` | 2.9 s | 5.1 s | 1.9 s | 4.62 | 3.00 | 0% |
| `cap-1000-half` | 2.4 s | 5.6 s | 1.9 s | 4.36 | 3.00 | 0% |
| `cap-1000-ignore` | 2.4 s | 5.6 s | 1.9 s | 4.36 | 3.00 | 0% |
| `cap-1000-jitter-each` | 2.6 s | 6.1 s | 1.9 s | 4.02 | 3.00 | 0% |
| `cap-1000-jitter-none` | 5.1 s | 5.1 s | 1.9 s | 5.61 | 3.00 | 0% |
| `cap-1000-twice` | 2.4 s | 5.6 s | 1.9 s | 4.36 | 3.00 | 0% |
| `cap-500` | 2.3 s | 3.4 s | 1.9 s | 4.36 | 3.00 | 0% |
| `cap-none` | 3.6 s | 36.1 s | 1.9 s | 4.35 | 3.00 | 0% |
| `floor-100` | 3.6 s | 10.1 s | 1.9 s | 4.36 | 3.00 | 0% |
| `floor-300` | 3.6 s | 10.1 s | 1.9 s | 4.35 | 3.00 | 0% |
| `floor-50` | 3.6 s | 10.1 s | 1.9 s | 4.36 | 3.00 | 0% |
| `floor-500` | 3.6 s | 10.1 s | 1.9 s | 4.35 | 3.00 | 0% |
| `jitter-decorrelated` | 5.8 s | 8.6 s | 1.9 s | 4.16 | 3.00 | 0% |
| `jitter-each` | 3.9 s | 11.0 s | 1.9 s | 4.02 | 3.00 | 0% |
| `jitter-full` | 1.0 s | 4.7 s | 1.9 s | 4.10 | 3.13 | 0% |
| `jitter-none` | 9.1 s | 9.1 s | 1.9 s | 5.61 | 3.00 | 2% |
| `jitter-once` | 3.5 s | 9.1 s | 1.9 s | 4.02 | 3.00 | 0% |
| `largest-of-8` | 3.6 s | 10.1 s | 1.9 s | 4.35 | 3.00 | 0% |
| `log` | 2.4 s | 5.6 s | 1.9 s | 4.36 | 3.00 | 0% |
| `log-cap-none` | 2.6 s | 7.2 s | 1.9 s | 4.36 | 3.00 | 0% |
| `loglog` | 2.4 s | 5.6 s | 1.9 s | 4.36 | 3.00 | 0% |
| `loglog-cap-none` | 2.8 s | 10.9 s | 1.9 s | 4.35 | 3.00 | 0% |
| `nlogn` | 2.4 s | 5.6 s | 1.9 s | 4.36 | 3.00 | 0% |
| `nlogn-cap-none` | 3.6 s | 31.5 s | 1.9 s | 4.35 | 3.00 | 0% |
| `no-extra` | 3.6 s | 10.1 s | 1.9 s | 4.35 | 3.00 | 0% |
| `no-extra-floor-100` | 3.6 s | 10.1 s | 1.9 s | 4.38 | 3.00 | 0% |
| `unclear-first` | 3.6 s | 10.1 s | 1.9 s | 4.35 | 3.00 | 0% |
| `unclear-ignore` | 3.6 s | 10.1 s | 1.9 s | 4.35 | 3.00 | 0% |
| `window-double` | 3.7 s | 30.8 s | 1.9 s | 4.56 | 3.00 | 0% |
| `window-double-1000` | 3.5 s | 6.0 s | 1.9 s | 4.75 | 3.00 | 0% |
| `window-log` | 3.7 s | 7.4 s | 1.9 s | 4.70 | 3.00 | 0% |
| `window-loglog` | 3.9 s | 10.5 s | 1.9 s | 4.65 | 3.00 | 0% |
| `window-loglog-1000` | 3.5 s | 6.0 s | 1.9 s | 4.75 | 3.00 | 0% |

### 100 ms of work for each message

| Rule | 95% ready after | With the same random numbers in each device | If they start within 2 s | Packets for each device | If they start within 2 s | Gave up, with the limit |
|---|---|---|---|---|---|---|
| `coap` | 22.6 s | never | 22.1 s | 4.96 | 4.71 | 0% |
| `fixed-1000` | 23.2 s | never | 22.6 s | 5.63 | 5.22 | 2% |
| `fixed-500` | never | never | never | 6.63 | 6.68 | 24% |
| `fixed-200` | never | never | never | 6.51 | 6.80 | 60% |
| `x33` | 16.1 s | 16.1 s | 14.8 s | 28.91 | 27.51 | 32% |
| `chosen` | 14.8 s | 14.7 s | 14.8 s | 8.58 | 7.74 | 22% |
| `base` | 14.9 s | 16.0 s | 14.8 s | 6.38 | 5.87 | 28% |
| `backoff-half` | 14.6 s | 15.8 s | 14.8 s | 6.54 | 6.06 | 19% |
| `backoff-none` | 14.8 s | 14.7 s | 14.8 s | 8.60 | 7.79 | 22% |
| `backoff-triple` | 14.9 s | 15.9 s | 14.8 s | 6.39 | 5.87 | 28% |
| `backoff-twice-then-double` | 14.8 s | 16.5 s | 14.8 s | 6.70 | 6.25 | 22% |
| `cap-1000` | 14.7 s | 14.7 s | 14.8 s | 8.69 | 7.96 | 23% |
| `cap-1000-first-500` | 14.7 s | 14.7 s | 14.8 s | 9.21 | 8.48 | 21% |
| `cap-1000-half` | 14.7 s | 14.7 s | 14.8 s | 8.71 | 7.96 | 23% |
| `cap-1000-ignore` | 14.7 s | 14.6 s | 14.8 s | 8.71 | 7.97 | 23% |
| `cap-1000-jitter-each` | 14.7 s | 14.8 s | 14.8 s | 8.25 | 7.42 | 21% |
| `cap-1000-jitter-none` | 14.8 s | 14.8 s | 14.7 s | 9.58 | 8.29 | 24% |
| `cap-1000-twice` | 14.7 s | 14.6 s | 14.8 s | 8.71 | 7.97 | 23% |
| `cap-500` | 14.7 s | 15.0 s | 14.8 s | 15.92 | 14.31 | 22% |
| `cap-none` | 37.3 s | 73.5 s | 21.1 s | 6.07 | 5.40 | 45% |
| `floor-100` | 14.9 s | 16.0 s | 14.8 s | 6.38 | 5.87 | 28% |
| `floor-300` | 14.9 s | 16.0 s | 14.8 s | 6.38 | 5.87 | 28% |
| `floor-50` | 14.9 s | 16.0 s | 14.8 s | 6.38 | 5.87 | 28% |
| `floor-500` | 14.9 s | 16.0 s | 14.8 s | 6.38 | 5.87 | 28% |
| `jitter-decorrelated` | 14.8 s | 16.0 s | 14.7 s | 6.47 | 5.90 | 21% |
| `jitter-each` | 15.3 s | 15.7 s | 14.8 s | 6.23 | 5.61 | 26% |
| `jitter-full` | 14.7 s | 15.7 s | 14.7 s | 11.55 | 10.56 | 21% |
| `jitter-none` | 16.3 s | 16.3 s | 14.7 s | 7.00 | 6.12 | 34% |
| `jitter-once` | 15.2 s | 16.3 s | 14.7 s | 6.68 | 6.01 | 24% |
| `largest-of-8` | 14.9 s | 16.0 s | 14.8 s | 6.43 | 5.97 | 28% |
| `log` | 14.7 s | 14.6 s | 14.8 s | 8.70 | 7.97 | 23% |
| `log-cap-none` | 14.9 s | 16.3 s | 14.8 s | 7.26 | 6.65 | 21% |
| `loglog` | 14.7 s | 14.7 s | 14.8 s | 8.71 | 7.96 | 23% |
| `loglog-cap-none` | 17.8 s | 22.6 s | 17.4 s | 6.57 | 6.01 | 35% |
| `nlogn` | 14.7 s | 14.7 s | 14.8 s | 8.69 | 7.96 | 23% |
| `nlogn-cap-none` | 33.2 s | 50.8 s | 21.9 s | 6.05 | 5.38 | 45% |
| `no-extra` | 14.9 s | 16.0 s | 14.8 s | 6.41 | 5.89 | 28% |
| `no-extra-floor-100` | 14.9 s | 16.0 s | 14.8 s | 6.41 | 5.89 | 28% |
| `unclear-first` | 14.9 s | 16.0 s | 14.8 s | 6.38 | 5.87 | 28% |
| `unclear-ignore` | 14.9 s | 16.0 s | 14.8 s | 6.43 | 5.90 | 28% |
| `window-double` | 15.7 s | 47.4 s | 16.4 s | 5.82 | 5.50 | 28% |
| `window-double-1000` | 14.7 s | 14.8 s | 14.7 s | 8.65 | 7.73 | 22% |
| `window-log` | 14.7 s | 16.9 s | 14.7 s | 7.53 | 6.91 | 21% |
| `window-loglog` | 14.7 s | 24.0 s | 14.9 s | 6.68 | 6.26 | 23% |
| `window-loglog-1000` | 14.7 s | 14.8 s | 14.7 s | 8.57 | 7.74 | 22% |
