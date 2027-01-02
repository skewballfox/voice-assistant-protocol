# Live conversation extension

**Name:** `vap/live`. **Status:** experimental. It can change in any version, because the models that need it change quickly. The messages are in [`live.proto`](../proto/vap/live/v1alpha1/live.proto).

Some speech models listen while they talk, and decide by themselves when to speak. In the core, the coordinator decides this. With this extension, one long conversation carries audio both ways, and the handler marks the turns.

## How it works

The coordinator makes two calls for each conversation:

| Call | Carries | Delivery |
|---|---|---|
| `Converse` | The start, the marks for turns, text, and what was played | Reliable |
| `ConverseAudio` | Audio, both ways | Live |

They are separate because lost audio is acceptable, but a lost mark is not. The conversation's identity joins them.

## Rules

- **L1.** The coordinator can stop the handler's speech at any time with `LiveSilence`, and the conversation by cancelling both calls. The handler MUST obey.
- **L2.** The handler MUST mark each turn with `LiveTurnStarted` and `LiveTurnEnded`. The numbers go up.
- **L3.** The rule that a handler acts only once for each turn applies to each marked turn.
- **L4.** The coordinator MUST report how much was really played, with `LivePlayed`.
- **L5.** The handler SHOULD send the text of both sides, so that the coordinator can show captions.
- **L6.** The handler needs `PERMISSION_RECEIVE_AUDIO`.
- **L7.** The person can always stop the conversation on the satellite, as with any other sound.
- **L8.** Private answers, private replies and the approval extension are not possible in a live conversation yet. The handler MUST NOT ask for a PIN there. It MUST refuse an action that needs them, or get approval outside VAP.
- **L9.** If one of the two calls ends, the other MUST end too.
