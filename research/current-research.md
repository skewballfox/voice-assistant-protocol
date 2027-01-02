# Does current research fit VAP?

We looked for work on voice assistants, ambient computing and smart homes that VAP would block. The search was done on 2026-12-24, and compared with the draft again on 2027-01-01.

*Read* means that we read the relevant part of the paper. *Abstract* means only its abstract. What it means for VAP is our judgement.

## Summary

- **The roles hold up.** Nothing that we found needs different roles.
- **Five things would have blocked current work.** Four are now in the draft. Requests with images are not.
- **The most important one is accepting messages from newer versions,** because it lets VAP adapt to what this search missed.

## What would have blocked current work

| Work | What blocked it | Now in the draft |
|---|---|---|
| **Anything newer than version 1** | The first test contract refused new enum values and new kinds of message | A receiver ignores what it does not know, and each enum says what to do with an unknown value (G8 to G11) |
| **Models that listen while they talk.** DuplexSLA ([1], *read*) handles interruptions, pauses and "uh-huh" inside the model. Gander ([2], *read*) and LiveAct ([3], *abstract*) are similar | The coordinator decides the turns, and a turn is one request and one reply | The experimental [live conversation extension](../protocol/extensions/LIVE_CONVERSATION.md) |
| **Speech that was not for the assistant.** Side talk ([4], *abstract*), interruptions by a third person ([5], *abstract*), and television ([6], *abstract*). With several people, an agent must also decide whether to speak at all ([7], *read*) | The person always had to see or hear something at the end of a turn | `OUTCOME_NOT_ADDRESSED`, which ends silently (G14) |
| **Speech recognition on the satellite.** Oído runs open-vocabulary English recognition on an ESP32-S3 with external RAM, faster than real time ([8], *abstract*) | A satellite could send only audio | The layer for an own recognizer (S14) |
| **Requests that include what the person sees.** OmniSmartHome pairs speech with images and spatial audio ([9], *abstract*) | A request has no images | **Not covered.** It could be added later without breaking version 1 |

## Smaller gaps

| Gap | State in the draft |
|---|---|
| Replies in audio, and how much of them was played. OpenAI's Realtime API reports this in milliseconds ([10]) | Covered (H6, H11) |
| Devices with several microphones | Covered: audio formats have a number of channels |
| Formats that are not sound, such as compact features ([11], *abstract*) | Covered by extensions (E8) |
| Lining up audio from several satellites, whose clocks drift ([12], *read*) | Each piece of audio can have a position and a capture time (S9). Combining it is planned after version 1 |
| Listening that starts by gaze or something else | Covered: `STARTED_BY_OTHER` |
| New keywords as text, for open-vocabulary detectors ([13], title only) | Covered, as an optional ability (S29) |
| Who spoke which words in a transcript | Not covered. A field can be added later |

## What already fits

| Work | Why it fits |
|---|---|
| Assistants that speak first, such as ProAgent ([14], *abstract*) | A handler can ask to speak. When to speak is its own decision |
| Slow tools and agents | A turn that waits does not block the satellite (G17) |
| Work split between glasses, phone and cloud, such as JOVE-ICE ([15], *read*) | Coordinators can be chained (G22) |
| Choosing the nearest device, such as Alexa's arbitration ([16], *abstract*) | The coordinator chooses. VAP does not say how |
| Knowing the speaker, and memory, such as PERSIST ([17], *abstract*) | This belongs to handlers and verifiers |

## Limits of this search

- It covered arXiv and the web, but not Google Scholar. Work published only by IEEE, ACM or ISCA may be missing.
- Most papers were read only as abstracts. Many are preprints, and we did not check their results.
- No search can show that nothing else conflicts.

## Sources

1. [DuplexSLA][1]
2. [Multimodal Duplex Interaction Agent (Gander)][2]
3. [LiveAct][3]
4. [WearVox][4]
5. [Still Between Us?][5]
6. [PromptShield Home][6]
7. [Adaptive Turn-Taking for Real-time Multi-Party Voice Agents][7]
8. [Oído][8]
9. [OmniSmartHome][9]
10. [OpenAI: Realtime conversations][10]
11. [Task-Specific Audio Coding for Machines][11]
12. [Sample Rate Offset Compensated Acoustic Echo Cancellation][12]
13. [PromptKWS][13]
14. [ProAgent][14]
15. [JOVE-ICE][15]
16. [End-to-end Alexa Device Arbitration][16]
17. [PERSIST][17]

[1]: https://arxiv.org/abs/2605.20755
[2]: https://arxiv.org/abs/2609.08977
[3]: https://arxiv.org/abs/2612.32383
[4]: https://arxiv.org/abs/2601.02391
[5]: https://arxiv.org/abs/2604.17358
[6]: https://arxiv.org/abs/2608.05495
[7]: https://arxiv.org/abs/2606.13544
[8]: https://arxiv.org/abs/2610.13447
[9]: https://arxiv.org/abs/2609.32569
[10]: https://developers.openai.com/api/docs/guides/realtime-conversations.md
[11]: https://arxiv.org/abs/2507.12701
[12]: https://arxiv.org/abs/2507.05399
[13]: https://arxiv.org/abs/2608.28640
[14]: https://arxiv.org/abs/2512.06721
[15]: https://arxiv.org/abs/2611.33735
[16]: https://arxiv.org/abs/2112.04914
[17]: https://arxiv.org/abs/2610.07725
