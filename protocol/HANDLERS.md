# Handlers

This document describes what passes between the coordinator and a handler: the program that answers. A handler can be a language model, a script, a smart home system behind an adapter, or another coordinator. The messages are in [`handler.proto`](proto/vap/v1alpha1/handler.proto).

## A request

The coordinator calls `Handle` once for each turn. `HandleStart` has:

- the turn
- the input: text, audio, or both, as the handler said it takes
- the language, if it is known
- the satellite's identity, and context if there is any
- optionally, a guess at who is speaking, and one or more structured meanings
- a time limit, and the coordinators that the request has passed through

Rules:

- **H1.** `HandleStart` MUST be the first message. It MUST have `text`, `audio` or both.
- **H2.** A handler MUST get audio only if it asked for it, and the user allowed it. The same is true for `speaker`.
- **H3.** A guess at who is speaking is not proof. The handler decides what it is enough for.
- **H4.** When the audio of an input is complete, the coordinator MUST send `SPEECH_EVENT_ENDED`. A handler that hears the end first can report it, and the coordinator decides.

## A reply

The handler sends any number of `ReplyPart` messages, and then exactly one ending.

- **H5.** Parts are numbered from 1. Several messages can continue the same part. The handler SHOULD send text as soon as it has it.
- **H6.** A part has text, audio, or both. Audio is allowed only if `HandleStart.reply_format` is present. If a part has both, the text says what the audio says.
- **H7.** `ReplyPart.presentation` says whether to speak the part, show it, or both. If the satellite cannot show text, the coordinator MUST speak a part that is only to be shown, unless the handler's reply also has a spoken part. With `PRESENTATION_SHOW_OR_SOUND`, it MUST NOT speak the part, and plays a short sound or shows `STATE_DONE`. So `PRESENTATION_SHOW` does not keep text from being spoken, and neither does a private mark (H43). It also means only the satellite that answers, and not another display.

| Ending | Meaning | What the coordinator does |
|---|---|---|
| `OUTCOME_DONE` | Handled. The reply can be empty | Plays the reply, or shows that it is done |
| `OUTCOME_NOT_MINE` | The handler did nothing | MAY try another handler |
| `OUTCOME_FAILED` | It tried, or it cannot tell | MUST NOT try another handler. It tells the person |
| `OUTCOME_CANCELLED` | It was cancelled, and nothing was done | Tells or shows the person that nothing was done |
| `OUTCOME_NOT_AN_ANSWER` | The person said something else | Treats what the person said as a new request, in a new turn |
| `OUTCOME_NOT_ADDRESSED` | The speech was not meant for the assistant | Stops silently, and tries nobody else |

- **H8.** A handler MUST answer `OUTCOME_NOT_MINE` or `OUTCOME_NOT_ADDRESSED` only if it has done nothing. Otherwise two handlers could act on one request.
- **H9.** `OUTCOME_NOT_AN_ANSWER` is allowed only after a `Question` was answered. The action that the question was about MUST NOT happen.
- **H10.** After the ending, the handler MUST send nothing more in the call.

### After the ending

A handler often finishes long before its reply has been played.

- **H11.** After `OUTCOME_DONE`, the coordinator MUST send `Played` when the reply was played, was stopped, or could not be played. A language model needs this, so that it knows what the person heard. An empty reply counts as complete.
- **H12.** If the person interrupts while the handler is still replying, the coordinator MUST send `StopReply`, and not `Cancel`. The handler MUST send no more parts. It goes on with the action, and ends as usual. The coordinator then sends `Played`, if anything was played. See [Stopping a reply or an action](#stopping-a-reply-or-an-action).
- **H13.** The handler ends the call after `Played`, or after an ending with nothing to play.

`Played` counts parts of the reply. For a reply in audio, `played_ms` gives the time.

## While a turn is open

### Asking the person

- **H14.** With `Question`, the turn pauses until the person answers. The coordinator MUST answer with one `Answer`, also if there is no answer: `SUPPLY_REFUSED` if the person did not answer, or `SUPPLY_NOT_AVAILABLE` if no satellite can listen. After `StillWorking.waiting`, the person may have gone. So a later question MUST be asked only if the handler has `PERMISSION_START_LISTENING`. Otherwise the result is `SUPPLY_NOT_AVAILABLE`.
- **H15.** If the answer will be private, the handler MUST set `Question.private`. A mark on the answer would be too late. The coordinator MUST tell the satellite and the recognizer before the person speaks. It MUST NOT log the answer, or show it on any screen.

### Asking for a named item

A handler can need something that VAP does not know, such as the result of a voice match. It asks with `NeedItem`, and gives the name.

- **H16.** The coordinator MUST answer every `NeedItem` with one `ItemResult`:

| Result | Meaning |
|---|---|
| `SUPPLY_PROVIDED` | Here it is. The handler decides whether it is enough |
| `SUPPLY_REFUSED` | The person said no, or did not answer |
| `SUPPLY_NOT_AVAILABLE` | Nothing here can provide it |
| `SUPPLY_TURNED_OFF_BY_USER` | The user chose not to have this |

- **H17.** If the coordinator does not know the name, or does not understand the request, it MUST answer `SUPPLY_NOT_AVAILABLE`. It MUST NOT report "turned off" as "provided".
- **H18.** A handler SHOULD list the names that it uses in `HandlerAbilities.item_names`. The coordinator SHOULD let the user allow or block each one. The result for a blocked item is `SUPPLY_TURNED_OFF_BY_USER`.

The coordinator can answer from context items that other components attached. An [extension](EXTENSIONS.md) can define a name and how to provide it.

### Approval

The handler decides which actions need approval, how to get it, and whether it is enough. With the core, it can:

- ask "are you sure?", or for a PIN, with a `Question`
- read an item that another component attached, or ask for one
- contact a phone or another system itself, while the turn waits

The optional [approval extension](extensions/APPROVAL.md) lets the coordinator do this for all handlers.

### Taking time

- **H19.** A handler that needs more than a few seconds SHOULD send `StillWorking`, so that the person does not think that the assistant has failed.
- **H20.** If it waits for something outside VAP, such as a phone, it MUST set `waiting`. The satellite is then free for other requests.
- **H21.** The time limit does not run while the turn waits for a person, or for something outside VAP. The coordinator SHOULD have its own, longer limit for this. When a limit ends, it sends `Cancel`, and H40 and H41 apply.

## Doing things only once

- **H22.** If a request arrives again with the same turn, the handler MUST NOT act again. If it is still working on it, it goes on in the new call. If it has finished, it MUST send the same ending, and SHOULD send the same reply. The coordinator MUST set `HandleStart.sent_before` if it sent the turn to this handler before and got no ending. A handler that does not know such a turn, for example after a restart, may have acted already. It MUST answer `OUTCOME_FAILED`, unless doing it twice does no harm, such as telling the time.
- **H23.** A handler MUST remember finished turns, and their endings, for at least `HandleStart.time_limit_ms` after the ending. It MUST remember them when the connection is lost. A handler whose actions cost money or cannot be undone SHOULD also remember them after a restart.

## Speaking without a request

Timers, reminders and results that took a long time use `Announce`. VAP knows nothing about timers.

An announcement starts with `AnnounceStart`. Its content follows in parts, as in a reply (H5, H6), so it can be long, and can have text, sound or both. `Announce` is for one satellite, and `AnnounceToAll` is for all of them. An alarm sound, a chime before the text and a recorded message are all parts with audio. `DescribeHandlerResponse.announce_formats` says which formats the coordinator takes.

- **H24.** The coordinator MUST check that the user allows this handler to start speaking (`PERMISSION_START_SPEAKING`). With `then_listen`, it MUST also check `PERMISSION_START_LISTENING`. If one is missing, it plays nothing, and answers `ANNOUNCE_END_NOT_ALLOWED`.
- **H25.** The coordinator MUST use another satellite only if `other_satellite_allowed` is set. Otherwise it answers `ANNOUNCE_END_NOT_AVAILABLE`. A private reminder should not move to another room.
- **H26.** If the satellite is busy, urgent speech interrupts. Other speech waits, until `useful_for_s` has passed.
- **H27.** If the same `id` arrives again from the same handler, the coordinator MUST NOT say it twice. `Announce` and `AnnounceToAll` share these.
- **H28.** What the person says after an announcement is a new turn, and goes to the handler that announced it. The coordinator MUST then set `HandleStart.announcement` to the `id` of the announcement, if that satellite played it. The coordinator decides how long this lasts. If the person said something else, the handler answers `OUTCOME_NOT_MINE`.
- **H29.** The handler cancels the call to stop an announcement, for example when a timer is stopped in another way.

## Choosing a handler

- **H30.** `CanHandle` is optional. The coordinator can ask how well a handler could answer. The handler MUST do nothing yet.

Trying handlers in order, or using one handler for everything, works too.

## Announcing on all satellites

- **H31.** With `AnnounceToAll`, the coordinator plays the announcement on every satellite that can play it now, except `AnnounceToAllStart.except_satellite`. It MUST respect what the user set for each satellite. The handler does not learn which satellites exist, only how many played it. H24 and H26 to H29 apply here too.
- **H32.** The satellites MUST NOT listen after such an announcement, because many microphones would be on at once. A person who wants to reply starts a new request, for example with a wake word. H28 links it to the announcement, so the handler can pass the reply on to the satellite that the announcement came from. Several people can reply.
- **H33.** If a person stops a repeated announcement on one satellite, the coordinator MUST stop it on all of them.

## Meanings and expected answers

- **H34.** `HandleStart.meanings` and `Answer.meanings` say how many `Meaning` messages follow. The coordinator MUST send exactly that many, directly after the start or the answer.
- **H35.** A handler that gets several meanings MUST answer for all of them. If it did only some, its reply says so. It answers `OUTCOME_NOT_MINE` only if it did none. If the meanings are for different handlers, the coordinator sends them as separate turns, one after the other.
- **H36.** Before a `Question`, a handler MAY send `ExpectedAnswer` messages. If the answer fits one, the coordinator SHOULD send a `Meaning` with its name and slots. It MUST always send the text or the audio too. A handler MUST also accept an answer without a meaning, because the coordinator may not support this, or the person may say something else.
- **H37.** For a private question, the coordinator MUST NOT log expected answers, or keep them after the answer.

## Stopping a reply or an action

"Be quiet" and "do not do it" are different. A person who talks over "I am ordering your coffee" may still want the coffee.

| Message | Meaning | What the handler does |
|---|---|---|
| `StopReply` | The person does not want to hear more | Sends no more parts. The action goes on |
| `Cancel` | The action should not happen | Starts nothing new, and stops what it still can |

- **H38.** The coordinator MUST send `Cancel` only if it knows that the person wants to stop the action, or if a time limit ended. If it cannot tell, it sends only `StopReply`. Words such as "cancel that" can also go to the handler as a new request.
- **H39.** After `StopReply`, the coordinator ignores parts that are still on their way. It MUST answer an open or a later `Question` with `SUPPLY_REFUSED`.
- **H40.** After `Cancel`, the ending MUST say what really happened: `OUTCOME_CANCELLED` only if nothing was done or everything was undone, `OUTCOME_DONE` if it was all done, and `OUTCOME_FAILED` if it was partly done or the handler cannot tell.
- **H41.** If a turn was cancelled and the ending is not `OUTCOME_CANCELLED`, the coordinator MUST tell the person, because they may think that nothing happened. If no ending arrives, this counts as `OUTCOME_FAILED`.
- **H42.** When a satellite calls `CancelTurn` and a handler has the request, the coordinator MUST send `Cancel`, and MUST NOT play parts of the reply. If a question is open, it first answers with `SUPPLY_REFUSED`. If the handler has already sent its ending, it is too late to cancel. The coordinator then plays the reply as usual, so that the person knows what happened.

## Private replies

Some replies should not be kept, such as a bank balance. The handler knows which of its actions are private, and marks the reply with `ReplyPart.private`. Here, private means that nobody keeps or logs it. It does not mean that nobody else in the room hears it, because VAP does not know who is there. A handler can ask first, or use a phone.

- **H43.** A handler MUST set `ReplyPart.private` no later than in the first message with private content. From then on, the rest of the turn is private, also if later parts do not set it: parts, questions and answers. H15 and H37 apply to every later question, as if `Question.private` were set. In an announcement, the rest of the announcement is private.
- **H44.** The coordinator MUST NOT log a private turn, or store any of it after the conversation, also not the request and the parts before the mark. The mark can come late, so the coordinator MUST wait with logs until the turn ends, or delete what it wrote. This also applies if the user turned logs on. A coordinator that passes on a request (G23) MUST pass on the mark too.
- **H45.** The coordinator MUST give private text only to a `Synthesize` call with `SynthesizeStart.private`. If one is already open without it, the coordinator starts another. The user can choose which synthesizers may get private text. If none of them is available, the coordinator MUST NOT use a different one. It shows the text, if the satellite can, or tells the person that it cannot read the reply aloud.

`Question.private` alone makes only the answer private, and not the turn. So a PIN is never kept, but "unlock the door" can be.

| The person asks | Private reply? | Why |
|---|---|---|
| "What is my bank balance?" | Yes | The reply holds private data |
| "Unlock the door" | Usually not | It may need approval, but "The door is unlocked" is not private |
