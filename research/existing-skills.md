# What existing voice skills do

We read the code and documents of existing voice assistants on 2026-12-24, to find features that VAP could not carry. This page says what was done about each one.

Links to code point to a fixed version, so the lines do not move. Statements about VAP are our own reading of the draft.

## Summary

- **Eight features were missing from the draft.** All eight are now in it.
- **None needed a new role.** Seven are in the messages for handlers and speech services. One is an extension.
- **Small satellites pay nothing.** The core messages of a satellite did not grow.
- **Five more features work only partly or are undecided,** and two are left for after version 1.

## What was missing

| # | Feature | Used by | What the draft had | Now in the draft |
|---|---|---|---|---|
| 1 | Announcements with sound | Home Assistant takes a media file and a chime [1]. ioBroker plays audio files [2]. An OVOS alarm can have its own audio file [3] | An announcement was one text of at most 1,024 bytes | An announcement has parts, with text, sound or both |
| 2 | Announcements on every speaker | Home Assistant, which leaves out the device that asked [4]. ioBroker [2]. Google [5] | An announcement named one satellite, or let the coordinator choose one | `AnnounceToAll`, which can leave out one satellite. `HandleStart.announcement` links a reply to it |
| 3 | Questions with expected answers | Home Assistant matches the answer to given sentences [6]. Alexa accepts up to 100 temporary values [7]. Apple's App Intents can ask a person to choose from a list [8] | A question had only text and a private mark | `ExpectedAnswer`, and the meaning of the answer |
| 4 | Recognizers that know only certain sentences | Speech-to-Phrase, which takes names from Home Assistant, and the answers of its questions [9] | A recognizer could get only 128 words or names for each call | `SetPhrases` |
| 5 | Large sets of example values | Alexa allows a skill model of 1.5 MB [10] | 64 examples for each slot | A slot can continue over several messages |
| 6 | Several meanings in one request | Wyoming [11] | A request had one meaning | Up to eight `Meaning` messages |
| 7 | "A short sound is enough", with the text still sent | Wyoming [12] | Without a screen, the text had to be spoken | `PRESENTATION_SHOW_OR_SOUND` |
| 8 | One skill gives a task to another, and gets control back | Alexa Skill Connections [13] | There was no message for it | The `vap/handoff` extension |

**Numbers 1 to 4 matter most,** because current open projects use them.

## What works only partly, or is undecided

| Feature | Used by | State in VAP |
|---|---|---|
| Choosing the voice, language or style of a reply | Alexa has tags for it [14]. openHAB takes a voice and a volume [15]. Hubitat does too [16]. An OVOS plugin translates replies into the person's language [17] | A handler can send its own audio. It cannot ask the synthesizer for a voice or language |
| Dictation without pauses | An OVOS skill switches to continuous listening [18] | Only with repeated questions, or the experimental live extension |
| Doing something after a sentence was spoken, in the middle of a reply | Two OVOS skills wait for their speech to end [19][20] | VAP says what was played only at the end of the turn |
| Taking back a question | OVOS [21] | The draft does not say whether a handler can end the turn while a question is open |
| Volume, and a light for waiting notifications | An OVOS skill sets the volume [22]. Echo devices have a yellow light [23] | Not decided whether this belongs in VAP |

## What is left for after version 1

These are already planned for later, but products use them now:

- **Sending wake word models to a device.** Home Assistant offers them to ESPHome devices [24]. Linux Voice Assistant downloads them [25], and ioBroker sends them too [26].
- **Timers that run on the device.** Linux Voice Assistant counts down and rings without Home Assistant [27]. The planned "stored sounds" extension covers the ringing, but not the countdown or a paused timer.

## What already fits

- **Follow-up questions without a wake word:** Wyoming's `continue_conversation` [12] becomes a `Question`.
- **Yes or no questions and choices:** OVOS has functions for both [29]. A `Question` covers them.
- **Checking a wake word on the server:** Linux Voice Assistant sends audio at once, and plays no sound for it [28]. If the wake word is refused, `PART_RELEASED` covers this. Rule S6 is stricter than this product, which already tells its lights and buttons that it is listening.

## What was not counted

Music, calls and screen layouts. VAP leaves them out on purpose.

## Limits of this search

- **It is not complete.** We read the code of a few projects and a sample of their skills. No search can show that nothing else is missing.
- **Not covered:** SmartThings, Tuya, Jeedom and Domoticz, because their documents did not load or did not answer the question. Homebridge, Homey and Xiaomi were not examined.
- **Gladys** uses Wyoming only for speech output, and showed nothing new.
- **We read documents and code, and ran none of these products.**
- **When this was written, the fixes were tested only on paper:** the contract compiles, and the example conversations follow its rules.

## Sources

Read on 2026-12-24, and number 23 on 2027-01-01.

1. [Home Assistant: satellite actions][1], from line 1
2. [ioBroker.assistant: announcements][2]
3. [OVOS alerts skill][3]
4. [Home Assistant: broadcast][4]
5. [Google: broadcast voice messages][5]
6. [Home Assistant: asking a question][6]
7. [Alexa: dynamic entities][7]
8. [Apple: `requestDisambiguation`][8]
9. [Speech-to-Phrase documentation][9]
10. [Alexa: limits of an interaction model][10]
11. [Wyoming: multiple intents][11]
12. [Wyoming: intent handling][12]
13. [Alexa: Skill Connections][13]
14. [Alexa: speech markup][14]
15. [openHAB: `VoiceManager`][15]
16. [Hubitat: `SpeechSynthesis` capability][16]
17. [OVOS translation plugin][17]
18. [OVOS dictation skill][18]
19. [OVOS timer skill][19]
20. [OVOS dictation skill, spoken start][20]
21. [OVOS: ending a question][21]
22. [OVOS volume skill][22]
23. [Amazon: Echo light colours][23]
24. [Home Assistant: ESPHome satellites][24]
25. [Linux Voice Assistant: wake words][25]
26. [ioBroker.assistant: wake word models][26]
27. [Linux Voice Assistant: timers without Home Assistant][27]
28. [Linux Voice Assistant: checking a wake word][28]
29. [OVOS: yes or no, and choices][29]

[1]: https://github.com/home-assistant/core/blob/a02ad2186b107cf000c4cd89dab037050d0f3e59/homeassistant/components/assist_satellite/services.yaml#L1
[2]: https://github.com/ioBroker/ioBroker.assistant/blob/cbe25b8534a8990c194d9f73452ae854d6cf45ed/README.md?plain=1#L55-L57
[3]: https://github.com/OpenVoiceOS/ovos-skill-alerts/blob/f9e8b7ab372221cd8b7dd2190c6ff14fef6e19ff/__init__.py#L2028-L2059
[4]: https://github.com/home-assistant/core/blob/a02ad2186b107cf000c4cd89dab037050d0f3e59/homeassistant/components/assist_satellite/intent.py#L36-L47
[5]: https://support.google.com/googlehome/answer/7531913?hl=en&co=GENIE.Platform%3DAndroid
[6]: https://github.com/home-assistant/core/blob/a02ad2186b107cf000c4cd89dab037050d0f3e59/homeassistant/components/assist_satellite/entity.py#L351-L416
[7]: https://developer.amazon.com/en-US/docs/alexa/custom-skills/use-dynamic-entities-for-customized-interactions.html
[8]: https://developer.apple.com/documentation/appintents/intentparameter/requestdisambiguation(among:dialog:)
[9]: https://github.com/OHF-Voice/apps/blob/0d25d0d3a29b07c5afd1201982f362aaf30ac41d/speech-to-phrase/DOCS.md?plain=1#L18-L28
[10]: https://developer.amazon.com/en-US/docs/alexa/custom-skills/create-the-interaction-model-for-your-skill.html#limits
[11]: https://github.com/OHF-Voice/wyoming/blob/25b6a6286ab829c2530e7a1ef2bda811ec1c183d/README.md?plain=1#L283
[12]: https://github.com/OHF-Voice/wyoming/blob/25b6a6286ab829c2530e7a1ef2bda811ec1c183d/README.md?plain=1#L296-L297
[13]: https://developer.amazon.com/en-US/docs/alexa/custom-skills/use-skill-connections-to-request-tasks.html
[14]: https://developer.amazon.com/en-US/docs/alexa/custom-skills/speech-synthesis-markup-language-ssml-reference.html
[15]: https://github.com/openhab/openhab-core/blob/89581ecc6b38cd05627905a45533af26a361cd13/bundles/org.openhab.core.voice/src/main/java/org/openhab/core/voice/VoiceManager.java#L109
[16]: https://docs2.hubitat.com/en/developer/driver/capability-list
[17]: https://github.com/OpenVoiceOS/ovos-bidirectional-translation-plugin/blob/fddb7d944f001b0e44623a22ab28395d2d14964e/README.md?plain=1#L13
[18]: https://github.com/OpenVoiceOS/ovos-skill-dictation/blob/b6a3fd3ebdb64ba4426dfbd1430769189fd3570e/__init__.py#L17
[19]: https://github.com/OpenVoiceOS/skill-ovos-timer/blob/7fa2f1cfe4c3208b8e215b23229cc24b1a13675e/__init__.py#L482-L496
[20]: https://github.com/OpenVoiceOS/ovos-skill-dictation/blob/b6a3fd3ebdb64ba4426dfbd1430769189fd3570e/__init__.py#L136
[21]: https://github.com/OpenVoiceOS/OVOS-workshop/blob/3da6283f0e781edb1bc7dd375b4d7f87c427853f/ovos_workshop/skills/ovos.py#L2159
[22]: https://github.com/OpenVoiceOS/ovos-skill-volume/blob/bf244fe253f96d6e55e2ada8541c9c2fb971c55d/__init__.py#L69
[23]: https://www.amazon.com/gp/help/customer/display.html?nodeId=GKLDRFT7FP4FZE56
[24]: https://github.com/home-assistant/core/blob/a02ad2186b107cf000c4cd89dab037050d0f3e59/homeassistant/components/esphome/assist_satellite.py#L270
[25]: https://github.com/OHF-Voice/linux-voice-assistant/blob/eed86e1fc5f15ed7a1dbe59bcb79b0429909a3d7/docs/behavior.md?plain=1#L93
[26]: https://github.com/ioBroker/ioBroker.assistant/blob/cbe25b8534a8990c194d9f73452ae854d6cf45ed/README.md?plain=1#L212
[27]: https://github.com/OHF-Voice/linux-voice-assistant/blob/eed86e1fc5f15ed7a1dbe59bcb79b0429909a3d7/docs/behavior.md?plain=1#L263
[28]: https://github.com/OHF-Voice/linux-voice-assistant/blob/eed86e1fc5f15ed7a1dbe59bcb79b0429909a3d7/docs/behavior.md?plain=1#L122
[29]: https://github.com/OpenVoiceOS/OVOS-workshop/blob/3da6283f0e781edb1bc7dd375b4d7f87c427853f/ovos_workshop/skills/ovos.py#L2423-L2443
