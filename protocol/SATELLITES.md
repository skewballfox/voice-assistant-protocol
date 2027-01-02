# Satellites

This document describes what passes between a satellite and its coordinator. The messages are in [`satellite.proto`](proto/vap/v1alpha1/satellite.proto).

## What every satellite must do

There are no classes of satellite. Every satellite uses the **core**: connecting, and listening or speaking. Each optional **layer** adds calls of its own, and has a file of its own. `SatelliteAbilities` says which ones a satellite has.

| Layer | Adds | File | Ability |
|---|---|---|---|
| Keywords | Choosing the active keywords, and reporting one without audio | [`keywords.proto`](proto/vap/v1alpha1/keywords.proto) | `has_keywords` |
| Text | Showing captions and the transcript | [`text.proto`](proto/vap/v1alpha1/text.proto) | `shows_text` |
| Own recognizer | Sending text instead of audio, or next to it | [`listen_text.proto`](proto/vap/v1alpha1/listen_text.proto) | `sends_transcripts` |

Layers do not depend on each other. A small device with a display can have the text layer, and a large speaker can go without it. A simple audio streamer with one built-in keyword needs no layer at all. [GENERAL.md](GENERAL.md#small-and-large-devices) has the rules for layers.

- **S1.** A satellite MUST stop playing when the stream ends or the connection is lost. It MAY first play the audio that it already holds if the stream ended normally.
- **S2.** A satellite MUST be able to stop, by itself, anything that it can start by itself.
- **S3.** A satellite with a button or a local "stop" keyword MUST stop its own sound at once, and only then tell the coordinator.
- **S4.** `SatelliteAbilities.stop_controls` says how a person can stop playback without the network. If it is empty, the coordinator MUST NOT repeat a sound until it is stopped on that satellite.

Hearing keywords during playback is optional.

## Listen

The satellite calls `Listen` when it detects a "listen" keyword, when a button is pressed, or when the coordinator asks. A satellite that cannot detect keywords can also call it [when it hears speech](#satellites-that-cannot-detect-keywords).

| From the satellite | From the coordinator |
|---|---|
| `ListenStart`: why it started, the format, and where the keyword ends in the audio | `Assigned`: its part, and the turn |
| `Audio` | `StopListening` |
| `SpeechEvent`, if it detects speech | |

- **S5.** `ListenStart` MUST be the first message.
- **S6.** The satellite MAY send audio at once, before it has a part. Until it is `PART_PRIMARY`, it MUST NOT show or play anything that says it was chosen.
- **S7.** The coordinator MUST give every listening satellite a part, also if there is only one. It can change the part later.

| Part | What the satellite does |
|---|---|
| `PART_PRIMARY` | Sends audio, shows that it is listening, and plays the reply. If it [can only listen](#satellites-that-can-only-listen), a partner shows and plays |
| `PART_SUPPORTING` | Sends audio silently |
| `PART_RELEASED` | Stops. This is a normal result, and not an error |

- **S8.** A turn MUST have at most one primary satellite at a time.
- **S9.** Only a satellite with `can_support` can be supporting. It MUST set `Audio.sample_index` on all audio. It SHOULD set `Audio.capture_time_us`.
- **S10.** After `PART_RELEASED`, the coordinator MUST ignore audio that is still on its way.
- **S11.** The satellite MUST NOT choose the conversation or the turn. It cannot know whether another satellite heard the same person.
- **S12.** A gap in the audio is lost audio, and not an error.
- **S13.** After `StopListening`, the satellite MUST stop sending audio, and end its side of the call.

The end of one stream does not end the conversation.

### Layer: own recognizer

- **S14.** A satellite with `sends_transcripts` can send text with `ListenText`. It can use this alone, or next to `Listen`. It starts with `ListenTextStart`. The same `ListenStart.listen` number shows that both belong together. The text is separate because audio can be lost, and text must not be.
- **S15.** If the coordinator marked the answer as private, the satellite MUST NOT show or keep the transcript.

### What the satellite does not send

A satellite does not send its room, its name for people, or the address of a screen. The coordinator and the handlers know its identity, and can keep these themselves.

It sends nothing else about a request either. If a device knows something that changes with each request, such as the direction of a voice, an [extension](EXTENSIONS.md) can carry it, with the same `listen` number.

## Speak

The coordinator calls `Speak` to play audio. It can do this at any time, also without a request.

- **S16.** `SpeakStart` MUST be the first message. The coordinator MUST give each `Speak` a higher number than the one before, in `SpeakStart.speak`. The numbers start again after each `Connect`.
- **S17.** The satellite MUST report how much it really **played**, and not how much it received, with `SpeakUp.played_ms`. It MUST send a last `SpeakUp` with `end`. If a keyword ended the playback, a satellite with the keywords layer MUST set `keyword_id`.
- **S18.** `StopSpeaking` stops the `Speak` with that number, and all before it. The satellite then sends its last `SpeakUp`. It MUST remember the highest number that was stopped. If a `Speak` with that number or a lower one arrives later, it MUST NOT play it, and ends it with `PLAYBACK_END_STOPPED`. So a stop works when it overtakes the start, and a repeated stop does not end a later `Speak`. The coordinator stops sending audio before it calls `StopSpeaking`.
- **S19.** With `SpeakStart.then_listen`, the satellite starts `Listen` with `STARTED_BY_COORDINATOR` and the given turn, as soon as the audio has been played to the end. `StartListening` does the same without speech.

### Speed

- **S20.** The coordinator MUST send audio at the speed at which it is played, plus a small lead. The lead MUST NOT be larger than `playback_buffer_bytes`.
- **S21.** The satellite SHOULD also limit the sender in its reports, as [TRANSPORT.md](TRANSPORT.md) describes. The limit then decides the speed. It also pauses the sender when playback pauses.

The best lead depends on the network and on the device. 16 KB holds about half a second of 16 kHz PCM, or about 5 seconds of Opus at 24 kbit/s, before overhead.

## State

- **S22.** The coordinator SHOULD send `ShowState` when the state changes, so that the device can use lights or sounds. `STATE_DONE` and `STATE_FAILED` are for replies with no speech.

## Layer: text

- **S23.** The coordinator MUST send `ShowText` only to a satellite with `shows_text`. It is only for the text of the current turn: captions, or what the person has said so far. VAP has no layouts, buttons or pictures.

## Layer: keywords

A **keyword** is a word or phrase that a device detects by itself. A wake word is a keyword whose behaviour is "listen".

A satellite with this layer lists its keywords in `KeywordAbilities`. Each has a number, which the satellite chooses. The coordinator chooses which are active, with `SetKeywords`:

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

## Limits and order in the layers

- **S30.** The coordinator MUST NOT send more than the satellite can take: at most `KeywordAbilities.max_active` entries in `SetKeywords`, and at most `TextAbilities.max_text_bytes` in `ShowText`. It shortens a longer text at the end of a character.
- **S31.** The coordinator MUST wait for the answer to a `ShowText` before it sends the next one to the same satellite. Otherwise an older text could replace a newer one. It MAY leave out texts that are out of date by then.

## Microphone

- **S32.** While a satellite is listening because the coordinator asked (`StartListening`, or `SpeakStart.then_listen`), it MUST show a light or something on a screen the whole time. If it has neither, it MUST play a sound before it sends audio. If it cannot do that either, its partner does (S50). The coordinator cannot turn this off. In all other cases, the satellite SHOULD show when it sends audio, within the limits of S6.
- **S33.** `ListenStart.format` MUST be `DescribeSatelliteResponse.listen_format`. The coordinator MUST choose it from `SatelliteAbilities.sends`. If it is absent, the coordinator cannot use the satellite's audio (G36), and the satellite MUST NOT call `Listen`.

## Changing your mind

A person can press a button, or say a "stop" keyword, before the reply starts. What it means depends on the moment:

| Moment | Meaning | What the satellite does |
|---|---|---|
| While listening | "Never mind" | Calls `CancelTurn` |
| After listening, before any sound of the reply | "Do not do it" | Calls `CancelTurn` |
| While it plays the reply | "Be quiet" | Stops the sound (S3). The action goes on |

- **S34.** A satellite with a button SHOULD let a person cancel in the first two cases. It calls `CancelTurn` with the number in `ListenStart.listen`. It MUST NOT use this number for another `Listen` in the same connection.
- **S35.** When a person cancels while the satellite is listening, it MUST stop sending audio at once, call `CancelTurn`, and end `Listen` only after the answer. If a satellite ends `Listen` without this, the person has finished speaking, for example by releasing a button. The coordinator then uses what it has heard. A lost connection means neither.
- **S36.** After `CancelTurn`, the coordinator MUST NOT send the request to a handler, or to another one. If a handler already has it, H42 applies. The coordinator MUST ignore a number that it does not know, a turn that has ended, and a satellite that is not `PART_PRIMARY` for the turn. If nothing was done, showing `STATE_IDLE` or playing a short sound is enough for the person.

A satellite can offer "press to talk" and "press to cancel" with one button, for example with a short press while it is listening. That is the choice of the device.

## Satellites that cannot detect keywords

Such a satellite does not have to send audio all the time. If it has a button, that is enough. If it can tell speech from silence, it can start when someone speaks, and the coordinator looks for the keyword:

1. The satellite hears speech, and calls `Listen` with `STARTED_BY_SPEECH`. It SHOULD include a little audio from before, so that the start of the keyword is not lost.
2. The coordinator gives the audio to a keyword detector.
3. If there is a keyword, the satellite becomes `PART_PRIMARY`, and everything goes on as usual. If not, it is released, and nobody notices.

- **S37.** A satellite MUST NOT use `STARTED_BY_SPEECH` without `PERMISSION_LISTEN_ON_SPEECH`, and the coordinator MUST release one that does. When the coordinator asks the user for this permission, it MUST say that what people say near the device is sent to the coordinator.
- **S38.** Until a keyword is found, the coordinator MUST give this audio only to a keyword detector, and MUST NOT keep or log it. The only exception is a user who has chosen to have no wake word.
- **S39.** The coordinator SHOULD wait until the speech has ended before it releases the satellite, because the keyword can come later in the same speech. After it is released, the satellite MUST wait for new speech.

A device that can only send audio all the time belongs behind an adapter, which finds the keywords itself. A satellite with a small and less accurate detector does not need any of this: it uses `STARTED_BY_KEYWORD`, and the coordinator can check the audio and release it.

## Private text on a screen

This is part of the text layer.

- **S40.** The coordinator MUST set `ShowTextRequest.private` for private text (H43). It MUST replace or clear this text when the conversation ends, or earlier. The satellite MUST NOT keep or log it, and MUST remove it from the screen if the connection is lost.

## When the coordinator cannot be reached

Every turn must end with a sign (G14). If the coordinator is what failed, only the satellite can give it. The sign means "I cannot reach the assistant". It does not say that nothing was done.

- **S41.** A satellite MUST have a sign for this that differs from how it shows `STATE_FAILED`, so that people can tell the two problems apart. It SHOULD be a light or something on a screen, because several satellites may give it at once. If it has neither, it MUST be a short sound. A satellite that can only listen (S48) gives no sign, but still follows S42, S43 and S45 otherwise. Words, such as "I cannot reach the assistant", are optional.
- **S42.** When a person starts to speak to it, the satellite MUST give the sign if it has no connection, or if nothing arrives from the coordinator for 2 seconds while it listens. It MUST then stop sending audio, and treat this as cancelled (S35).
- **S43.** If the coordinator answers, but sends no `Assigned` within `DescribeSatelliteResponse.max_assign_wait_ms` after the start of `Listen`, the satellite MUST do the same. So a coordinator that hangs does not keep a person waiting. Without the field, the limit is 10 seconds.
- **S44.** After listening, the satellite waits until the reply starts, or the coordinator shows `STATE_IDLE`, `STATE_DONE` or `STATE_FAILED`. If nothing arrives for 5 seconds during this time, it MUST send the message of C12, unless one is already open. If nothing arrives for 2 more seconds, it MUST give the sign. The turn does not end because of this: if the coordinator comes back in time, it goes on as usual. A slow handler is not a reason for the sign.
- **S45.** After S42 or S43, the satellite MUST delete the audio, and MUST NOT send it later. Nobody expects "turn on the oven" to happen ten minutes after they gave up.
- **S46.** S42 and S43 do not apply to `STARTED_BY_SPEECH`, because the person may not have spoken to the assistant. The satellite then gives no sign.
- **S47.** While a satellite has no connection, it SHOULD show this all the time, with something quiet such as a dim light. It MUST NOT repeat a sound for this.

| What failed | Who tells the person | How |
|---|---|---|
| The coordinator cannot be reached | The satellite | Its own sign (S41) |
| The coordinator cannot reach something else | The coordinator | It says what is missing (C22) |
| The coordinator cannot speak either | The coordinator | `STATE_FAILED` |

## Satellites that can only listen

A microphone in the ceiling may have no speaker, no light and no screen: `SatelliteAbilities.plays` is empty, and `shows_state` is not set. It can hear a person, but cannot answer, or show that it is listening. So it needs a **partner**: another satellite nearby that does this for it. VAP does not know where devices are, so the user chooses the partner, once, on the coordinator (G39).

- **S48.** The coordinator MUST use a satellite that can only listen together with a connected partner that can show its state or play sound. If there is none, it MUST release the satellite, and MUST NOT use its audio. As `PART_SUPPORTING` it needs no partner, because the primary satellite shows and plays.
- **S49.** The satellite that listens is `PART_PRIMARY`, and the partner does everything that a person sees or hears. The coordinator sends `ShowState` and `Speak` for the turn to the partner. So the partner also follows S44, from `STATE_THINKING` on, and the satellite that listens does not. To listen again after speech, it waits until the partner has played it, and then uses `StartListening`, and not `SpeakStart.then_listen`.
- **S50.** Before the coordinator calls `StartListening` on a satellite that can only listen, it MUST send the partner `STATE_LISTENING`, and wait for the answer. The partner MUST then follow S32, as if its own microphone were on. If the partner is lost meanwhile, the coordinator MUST stop the listening.
- **S51.** For a turn with a partner, `HandleStart.satellite` is the identity of the partner. A later announcement then goes to a device that can play it.

If the coordinator cannot be reached, the partner does not know that a person spoke. It can only show that it has no connection (S47).

A satellite with a light and no speaker can show what it is doing, so these rules do not apply. The coordinator MAY still play its replies on another satellite that the user chose.
