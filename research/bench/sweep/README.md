# Which transport, on Wi-Fi that nobody has measured?

There is no single "realistic" home network. So this test makes 48 very different ones, and asks whether the answer changes.

- **If one transport is better almost everywhere,** nobody needs to record a network first.
- **If it depends on the network,** the results show which settings matter.

## Results

Run on 2026-12-24. The numbers are in [`tables.md`](tables.md), and [`results.json`](results.json) has each network.

**QUIC was never clearly worse than TCP. It was clearly better on 10 of the 48 networks, and there was no clear difference on 38.** On 5 of the 10, both repeats agreed. On the other 5, only one of them did.

What decided it was the average share of packets lost. This grouping was chosen after seeing the results:

| Average loss | Networks | QUIC clearly better | In both repeats |
|---|---|---|---|
| Under 1% | 26 | 0 | 0 |
| 1% to 3% | 10 | 3 | 0 |
| Over 3% | 12 | 7 | 5 |

The five had 3.9% to 17% loss. So the choice matters only in homes that still lose about 4% or more after the Wi-Fi has resent what it can. None of the public data showed how common that is.

**CoAP over UDP was the best for audio and the worst for stopping:**

| Compared with QUIC, on 48 networks | Audio clearly better | Audio clearly worse | Stop clearly faster | Stop clearly slower |
|---|---|---|---|---|
| CoAP with its normal 2 to 3 seconds before resending | 12 | 0 | 0 | 33 |
| CoAP that resends after 200 ms | 11 | 0 | 0 | 8 |

- **CoAP's normal timing is too slow for a stop.** Resending after 200 ms was clearly better on 32 networks, and never clearly worse.
- **[CoAP's standard][coap] does not allow less than 1 second** unless the sender measures the round trip or controls congestion in another way.
- **The test makes this look worse than it is.** It sends a stop every 0.3 to 1 second, one at a time, so one lost stop also delays the next ones. It also lacks rule X32, which should help.
- **QUIC probably does worse with audio because it slows down after losses,** and this CoAP does not. That was not tested. It also means that this CoAP is less considerate to other traffic.

## Stops with rule X33

Run on 2026-12-24, after the first results. The numbers are in [`stop.md`](stop.md).

Rule X33 of [`TRANSPORT.md`](../../../protocol/TRANSPORT.md) sends a stop as an unacknowledged request, and sends it again after 40 ms, until a response arrives. This test uses the same networks and the same rule for "clearly better". It also adds stops **in the same direction as the audio**, as when the coordinator stops a reply. The first sweep had only the other direction.

| X33 compared with | Direction of the stop | Stop clearly faster | Stop clearly slower | Audio and stop together: clearly better | Clearly worse |
|---|---|---|---|---|---|
| QUIC | From the coordinator | 4 of 48 networks | 0 | 11 | 0 |
| QUIC | From the satellite | 2 | 0 | 11 | 0 |
| CoAP that resends after 200 ms | From the coordinator | 10 | 0 | 10 | 0 |
| CoAP that resends after 200 ms | From the satellite | 10 | 0 | 10 | 0 |

- **Every one of its 11,520 stops arrived.** 95% took at most 267 ms from the coordinator, and 266 ms from the satellite. With QUIC, it was 320 and 275 ms.
- **It costs about 3 more packets for each stop** than resending after 200 ms. On ordinary networks that are not busy, it is about 0.1. On busy or poor ones it is 2 to 4, because the response often takes more than 40 ms.
- **The comparison with resending after 200 ms is not quite fair.** That one sends one message at a time, so with a stop every 0.3 to 1 second, a lost one also delays the next.
- **The audio goes on after a stop here.** A real coordinator stops sending first, so the queue would be shorter.
- **The stops from the satellite are compared with the raw data of the first sweep,** from the same day and the same networks, but not the same minutes.
- **48 runs at a time, and not 24.** The relay was still never more than 10 ms late.

## When to send an ordinary message again

Run on 2026-12-28. The numbers are in [`timing.md`](timing.md).

Rule X33 is only for stops. Other reliable messages, such as starts, ends and transcripts, use CoAP's normal 2 to 3 seconds. This test looks for something better that a microcontroller can run. A simulation in virtual time compared 45 rules. The chosen one was then measured with real sockets, like the others.

**The chosen rule** is in [`core/src/timing.rs`](../core/src/timing.rs):

1. Wait for the mean round trip, plus 4 times its variation, plus 100 ms for a slow answer. Wait at least 200 ms, and 1 s before anything was measured.
2. Double the wait after each copy, up to 1 s, or up to the wait of step 1 if that is longer.
3. Add up to a quarter at random to each wait.
4. Send no more copies after 10 s.

It needs no division, 20 bytes for each connection, and 246 bytes of code on a Cortex-M4.

| Measured, from the satellite | 95th percentile | 99th | Never arrived |
|---|---|---|---|
| CoAP's normal timing | never | never | 622 of 5760 |
| The chosen rule | 630 ms | 2.1 s | 3 |
| Resending after a fixed 200 ms | 382 ms | 1.9 s | 7 |

- **It was clearly faster than CoAP's normal timing on 32 of 48 networks,** and never clearly slower.
- **A fixed 200 ms was a little faster:** clearly on 5 networks in each direction, and clearly slower on 3 in one of them. But in the simulation, with 300 ms of internet in between, it sent about one needless copy of every message. The chosen rule sent 0.03 or fewer.
- **It is not a replacement for X33,** which was clearly faster on 13 networks.
- **The longest wait matters more than how fast it grows.** Without one, the 99th percentile was worse everywhere.
- **Other growth than doubling makes no difference with that longest wait.** "Log" and "loglog" backoff let a crowd finish sooner [in theory][backoff], and they did without a longest wait: with 200 devices and a quick coordinator, 95% were ready after 7.6 and 11 s, against 17.5 s with doubling. With 1 s as the longest wait, all three took 6.9 s, because doubling from 200 ms gets there in three steps. Doubling is one shift, without a logarithm.
- **Random waits matter for a crowd,** and hardly for one device. With 50 devices at once, 95% were ready after 2.4 s, and after 5.1 s without them. If all devices have the same random numbers, it takes 5.6 s.
- **Starting at a random time within 2 s is better still.** A quick coordinator then lost no packets.
- **10 s is too short for connecting.** With 50 devices and 100 ms of work for each message, 22% gave up.

**Limits:** the messages come every 0.3 to 1 s, one at a time, so on a very bad network one lost message delays many others. From the coordinator, the 99th percentile was 7.1 s for this reason, against 2.1 s with a fixed 200 ms. The rule was chosen from the simulation, on the same networks that then measured it. The crowd was only simulated, and its coordinator is a guess. With a longest wait of 1 s, a congested network gets more packets than with CoAP's normal timing.

## Run it

From `bench`:

```sh
just sweep         # about 12 minutes
just sweep-report  # writes results.json and tables.md again from the raw data
just stop          # X33, about 6 minutes. It needs the raw data of the sweep
just stop-report   # writes stop.json and stop.md again
just timing        # when to send other messages again, about 4 minutes. It needs the raw data of both
```

The raw data goes to `results/sweep`, which git ignores. The networks are the same every time, but the times vary a little between runs.

## The networks

Each network switches between good and bad moments, in both directions at once. In half of them, other devices also fill the access point's queue with downloads. A setting is spread evenly over its range on a logarithmic scale, so small values are as likely as large ones.

| Setting | Range | Where the range comes from |
|---|---|---|
| `every`: time between bad moments | 20 ms to 10 s | A microwave oven disturbs Wi-Fi in pulses, with about 11 ms between them ([measured][pulses]). The rest is a guess |
| `lasts`: length of a bad moment | 5 to 500 ms | Guess |
| `delay`: extra delay then | 1 to 300 ms | On a campus with 47,000 devices, the median Wi-Fi delay was 3 ms, the 90th percentile 20 ms, and the 99th 250 ms ([measured][campus]) |
| `badloss`: packets lost then | 1% to 60% | About 10% of the wireless calls from offices had 5-second periods with more than 10% loss. Homes were better ([measured][calls]) |
| `loss`: packets lost at other times | 0.01% to 2% | More than 10% of those calls lost over 1% on average (same source) |
| `queue`: the access point's queue | 20 to 500 ms | Guess |

Two groups are reported separately. A network is **ordinary** if a ping there and back would take at most 20 ms in 90% of cases, and at most 250 ms in 99%. Those are the campus figures. All others are **poor**. **Busy** means that there are also downloads.

## The rule

It was fixed after short pilots of the equipment, and before the full run. One transport is **clearly better** on a network if it wins at least one of these, and the other transport wins neither:

- At most half as much audio is late or lost, and the difference is at least 0.5% of the audio.
- The 95th percentile of the time to stop is at most half, and the difference is at least 50 ms.

Audio is late after 200 ms. The marks in `report` use the 99th percentile for stops. Here, each network has only about 120 stops for each transport, so that would depend on one or two of them.

## Public data

None of the data found had what a replay needs: the delay and the loss of each packet, in both directions, for a small steady stream in a home.

| Source | Why it is not used |
|---|---|
| [NemFi][nemfi] (traces under the MIT licence, some with a weak signal) | It records how much a full link can carry. The trace that was opened has send times and loss rates, but no delays |
| [ESP32-S3 one-way delays][esp] | Two devices in a laboratory. It needs an account, so it was not opened |
| [CRAWDAD, UCSD][crawdad] | A university building. It needs an account, so it was not opened |

## Limits

- **The networks are made up.** The results show how the transports react to delay, loss and queues. They do not show how often a real home has them.
- **The share of networks is not a share of homes.**
- **Loss does not depend on the size of a packet.** In reality, long packets are hit more often by pulses such as those of a microwave oven.
- **The downloads never lose packets at random,** only when the queue is full. Real Wi-Fi resends most lost frames, and without this the queue stayed almost empty.
- **The CoAP candidates do not have rule X32** of [`TRANSPORT.md`](../../../protocol/TRANSPORT.md), which repeats a stop while audio keeps arriving.
- **The QUIC candidate sends its own simple messages,** and not CoAP.
- **The test's own relay was up to 10 ms late,** and under 6 ms in 95% of the runs. The smallest difference that counts for a stop is 50 ms.
- **Two repeats are few.** Networks near the limits of the rule can change sides if the test runs again.
- **This says nothing about an ESP32:** its radio, its antenna or its memory.

[backoff]: https://www3.cs.stonybrook.edu/~bender/pub/SPAA05-backoff.pdf
[coap]: https://www.rfc-editor.org/rfc/rfc7252#section-4.8.1
[pulses]: https://arxiv.org/pdf/1107.5468
[campus]: https://microsoft.com/en-us/research/wp-content/uploads/2017/01/mobisys_2016b.pdf
[calls]: https://networks.cs.northwestern.edu/publications/surecall.pdf
[nemfi]: https://gitlab.inria.fr/mabhishe/nemfi
[esp]: https://ieee-dataport.org/documents/calibrated-one-way-wi-fi-latency-measurement-esp32-s3-iot-nodes-using-gnsspps
[crawdad]: https://ieee-dataport.org/open-access/crawdad-ucsdcse
