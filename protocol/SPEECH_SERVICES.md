# Speech services

This document describes the keyword detector, the recognizer and the synthesizer. Each one offers a service to the coordinator. The messages are in [`speech.proto`](proto/vap/v1alpha1/speech.proto).

A service that is inside the satellite or the coordinator does not use these messages.

## Shared rules

- **V1.** The start message MUST be the first message of each call.
- **V2.** The coordinator MUST use only formats, languages, voices and keywords that the service listed in its description.
- **V3.** A speech service only converts. It MUST NOT act on what it hears. So the coordinator can always send the same work to another one.
- **V4.** The coordinator stops a service by cancelling the call.

## Keyword detector

`Detect` receives audio, and gives a `DetectOut` for each keyword: which one, and where it starts and ends in the audio. The stream can stay open for as long as the coordinator wants. It can check a keyword that a satellite has found, or find one for a [satellite that cannot](SATELLITES.md#satellites-that-cannot-detect-keywords).

## Recognizer

`Recognize` receives audio, and gives text.

- **V5.** Each `Transcript` replaces the one before it. The last one MUST have `final` set.
- **V6.** If `RecognizeStart.private` is set, the recognizer MUST NOT keep or log the audio or the text. The coordinator sets this before any audio is sent.
- **V7.** A recognizer with `detects_speech` SHOULD send a `SpeechEvent` when speech starts and ends.
- **V8.** A recognizer that also identifies the speaker MAY set `Transcript.speaker`, or attach a context item. This is a guess, and not proof.

`RecognizeStart.hints` can list names that the person may say. A recognizer with no use for them ignores them.

## Synthesizer

`Synthesize` receives text, whole or in parts, and gives audio.

- **V9.** The synthesizer MUST start as soon as it can use the first part, and not wait for all of them.
- **V10.** `SynthesizeOut.part` MUST say which text part the audio belongs to. One `SynthesizeOut` MUST NOT hold audio of two parts. The coordinator needs this to tell the handler what was played.
- **V11.** `SynthesizeOut.text_bytes` is optional, for a synthesizer that knows which words it has spoken.

## Phrases for a recognizer

Some recognizers know only certain sentences, or work better if they know what to expect. They set `accepts_phrases`. The coordinator then sends the sentences with `SetPhrases`. It can take them from the intents of handlers, and from the answers that a question expects.

- **V12.** `SetPhrases` replaces one numbered set. The recognizer MUST answer `SET_PHRASES_RESULT_READY` only when it can use the set. This can take time, so the coordinator SHOULD send sets before they are needed.
- **V13.** Phrases are only a help, unless the recognizer has `only_phrases`. A recognizer with `only_phrases` MUST give an empty final text if nothing fits, and not the nearest phrase.
- **V14.** The coordinator MUST send the sets again after every `Connect`.

## Private text

- **V15.** If `SynthesizeStart.private` is set, the synthesizer MUST NOT keep or log the text or the audio, also not to answer faster the next time. The coordinator follows H45.
