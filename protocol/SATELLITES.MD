# Satellites

This document describes what passes between a satellite and its coordinator. The messages are in [`satellite.proto`](proto/vap/v1alpha1/satellite.proto).

## What every satellite must do

There are no classes of satellite. Each one lists its abilities in `SatelliteAbilities`. A simple audio streamer with one keyword is a full satellite.

- **S1.** A satellite MUST stop playing when the stream ends or the connection is lost. It MAY first play the audio that it already holds if the stream ended normally.
- **S2.** A satellite MUST be able to stop, by itself, anything that it can start by itself.
- **S3.** A satellite with a button or a local "stop" keyword MUST stop its own sound at once, and only then tell the coordinator.
- **S4.** `SatelliteAbilities.stop_controls` says how a person can stop playback without the network. If it is empty, the coordinator MUST NOT repeat a sound until it is stopped on that satellite.

Hearing keywords during playback is optional.

## Listen

The satellite calls `Listen` when it detects a "listen" keyword, when a button is pressed, or when the coordinator asks.

| From the satellite | From the coordinator |
|---|---|
| `ListenStart`: why it started, the format, where the keyword ends in the audio, and context | `Assigned`: its part, and the turn |
| `Audio` | `Transcript`: the text so far, if the satellite can show it |
| `SpeechEvent`, if it detects speech | `StopListening` |

- **S5.** `ListenStart` MUST be the first message.
- **S6.** The satellite MAY send audio at once, before it has a part. Until it is `PART_PRIMARY`, it MUST NOT show or play anything that says it was chosen.
- **S7.** The coordinator MUST give every listening satellite a part, also if there is only one. It can change the part later.

| Part | What the satellite does |
|---|---|
| `PART_PRIMARY` | Sends audio, shows that it is listening, and plays the reply |
| `PART_SUPPORTING` | Sends audio silently |
| `PART_RELEASED` | Stops. This is a normal result, and not an error |

- **S8.** A turn MUST have at most one primary satellite at a time.
- **S9.** Only a satellite with `can_support` can be supporting. It MUST set `Audio.sample_index` on all audio. It SHOULD set `Audio.capture_time_us`.
- **S10.** After `PART_RELEASED`, the coordinator MUST ignore audio that is still on its way.
- **S11.** The satellite MUST NOT choose the conversation or the turn. It cannot know whether another satellite heard the same person.
- **S12.** A gap in the audio is lost audio, and not an error.
- **S13.** After `StopListening`, the satellite MUST stop sending audio, and end its side of the call.

The end of one stream does not end the conversation.

### A satellite with its own recognizer

- **S14.** A satellite with `sends_transcripts` can send text with `ListenText`. It can use this alone, or next to `Listen`. The same `ListenStart.listen` number shows that both belong together. The text is separate because audio can be lost, and text must not be.
- **S15.** If the coordinator marked the answer as private, the satellite MUST NOT show or keep the transcript.

### Context from the satellite

A satellite can attach named data in `ListenStart.context`. For example, a satellite with a screen can attach the address at which a handler can reach that screen with another protocol. VAP passes this on without reading it.

## Speak

The coordinator calls `Speak` to play audio. It can do this at any time, also without a request.

- **S16.** `SpeakStart` MUST be the first message.
- **S17.** The satellite MUST report how much it really **played**, and not how much it received, with `SpeakUp.played_ms`. It MUST send a last `SpeakUp` with `end`. If a keyword ended the playback, it MUST set `keyword_id`.
- **S18.** `StopSpeaking` stops the playback of that turn. The satellite then sends its last `SpeakUp`.
- **S19.** With `SpeakStart.then_listen`, the satellite starts `Listen` with `STARTED_BY_COORDINATOR` and the given turn, as soon as the audio has been played to the end. `StartListening` does the same without speech.

### Speed

- **S20.** The coordinator MUST send audio at the speed at which it is played, plus a small lead. The lead MUST NOT be larger than `playback_buffer_bytes`.
- **S21.** The satellite SHOULD also limit the sender in its reports, as [TRANSPORT.MD](TRANSPORT.MD) describes. The limit then decides the speed. It also pauses the sender when playback pauses.

The best lead depends on the network and on the device. 16 KB holds about half a second of 16 kHz PCM, or about 5 seconds of Opus at 24 kbit/s, before overhead.

## State and text

- **S22.** The coordinator SHOULD send `ShowState` when the state changes, so that the device can use lights or sounds. `STATE_DONE` and `STATE_FAILED` are for replies with no speech.
- **S23.** The coordinator MUST NOT send `ShowText`, or a `Transcript` in `ListenDown`, to a satellite without `shows_text`. So a small device needs no memory for them. The text is only for the text of the current turn, such as captions. VAP has no layouts, buttons or pictures.

## Keywords

A **keyword** is a word or phrase that a device detects by itself. A wake word is a keyword whose behaviour is "listen".

The satellite lists its keywords in `KeywordAbilities`. The coordinator chooses which are active, with `SetKeywords`:

| Setting | Values | Example |
|---|---|---|
| **Behaviour** | **Listen:** start sending audio | "Hey assistant" |
| | **Report:** tell the coordinator, and send no audio | "Next song" |
| | **Stop:** stop its own sound at once, then tell the coordinator | "Stop" |
| **When it is active** | Always, or only while the device plays sound | "Stop", only during playback |

- **S24.** `SetKeywords` replaces the complete set. The satellite MUST accept the whole set, or refuse it and say why. If it refuses, the earlier set stays active.
- **S25.** VAP defines only these behaviours. The coordinator decides what a keyword means. For example, it can choose a handler by keyword, or turn a reported keyword into a request with the text "next song".
For other situations, the coordinator changes the active set, for example when music starts.

- **S26.** A "stop" keyword MUST work without the network.
- **S27.** The coordinator MUST set the keywords again after every `Connect`.
- **S28.** A "report" sends no audio, so nobody can check it. It MUST NOT count as a confirmation, and SHOULD NOT be used for sensitive actions.
- **S29.** A new phrase is allowed only if the satellite has `accepts_new_phrases`. Version 1 has no way to send a detection model.
