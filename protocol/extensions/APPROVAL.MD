# Approval extension

**Name:** `vap/approval`. **Status:** draft. The messages are in [`approval.proto`](../proto/vap/approval/v1alpha1/approval.proto).

With the core, each handler gets approval by itself. With this extension, the coordinator does it for them, using shared verifiers. "What is the weather?" still needs no extra messages.

**Before this is final,** it must work with one voice matcher, spoken confirmation, and two unrelated handlers. If these need special cases, it stays experimental. This must not delay the core.

## Two things to prove

| | Question | Values |
|---|---|---|
| **Intent** | Did someone mean this exact action? | Not confirmed, confirmed |
| **Identity** | How sure is it who they are? | Unknown, likely, strong |

They are separate. A voice match can show who spoke, but not that the request was understood correctly. A spoken "yes" shows intent, but not who said it.

| Action | Intent | Identity |
|---|---|---|
| Weather, lights | Not confirmed | Unknown |
| Delete a list | Confirmed | Unknown |
| Read a private message | Not confirmed | Likely |
| Small purchase | Confirmed | Likely |
| Large purchase, unlock a door | Confirmed | Strong |

## How it works

1. The handler works out what the person wants, and does nothing yet.
2. It sends a `NeedItem` with the name `vap/approval`. The bytes are a `NeedApproval`: the action, a description, what it needs, and how long the offer lasts.
3. The coordinator adds the user's own rules, which can ask for more.
4. It looks at the evidence that it already has. If that is not enough, it asks for more.
5. It answers with an `ItemResult`. If it is `SUPPLY_PROVIDED`, the item is an `Approval` that says what was proved, and how.
6. The handler acts only if this is enough.

The core needs no change for this. If the coordinator does not have this extension, it answers `SUPPLY_NOT_AVAILABLE`, as for any unknown name.

## Verifiers

A verifier is a service that gives evidence. It offers `Verify`, and describes itself with `VerifierAbilities` in `DescribeExtension`.

| Kind | How it works | Examples |
|---|---|---|
| **Observe** | Uses what is already there | A voice match on the audio of the request, a camera in the room |
| **Ask** | The person must do something | A phone |

The coordinator can do some of this itself, such as asking "is that right?" and hearing "yes".

- **A1.** The method is an open name. VAP does not define methods, scores or how a person is enrolled.
- **A2.** A verifier sends only its conclusion. Video, voice models and face data MUST stay in the verifier.
- **A3.** A component MUST NOT act as a verifier until the user allows it. The user decides how far to trust each one. A verifier cannot call itself strong.
- **A4.** An easy request MUST NOT wait for a verifier.

## Combining evidence

The coordinator combines evidence with the user's rules, such as "voice and camera together count as strong".

- **A5.** If verifiers name different people, identity is unknown.
- **A6.** By default, a voice match alone is at most likely. A recording or a copied voice can fool it. A spoken PIN is at most likely too, because others can hear it.

## Advice

Another component cannot see whether you follow these, so they are not rules. They still matter for safety.

- **With a language model, let the program around the model ask for approval, and not the model.** Text from a web page could trick the model into skipping it.
- **Do not multiply the scores of verifiers.** They measure in different ways, so the result would mean nothing.

## Rules

- **A7.** `NeedApproval` means that nothing has been done yet.
- **A8.** An approval is for one exact action. It works once. If anything changes, such as the price, the handler MUST ask again with a new `action`.
- **A9.** The description MUST say what will happen. The coordinator MUST show or speak it as given, and name the handler.
- **A10.** No answer means no. So does an interruption, or a lost connection.
- **A11.** A PIN for the coordinator goes only to the coordinator. It MUST NOT be in transcripts, logs, or messages to handlers.
- **A12.** While waiting, the coordinator MUST accept an answer only from the satellite that asked, or from a paired verifier.
- **A13.** The need is the strictest of three: what the handler asks for, what the user set for this handler, and what the user set for this satellite.
- **A14.** The user can turn approval off, for everything or for one handler. Then the coordinator MUST answer `SUPPLY_TURNED_OFF_BY_USER`. The handler then decides. Many go ahead, and a bank can still refuse.
- **A15.** If the coordinator does not understand what is needed, it MUST answer `SUPPLY_NOT_AVAILABLE`.
- **A16.** Reading something aloud can need approval too, such as a private message.
- **A17.** With several coordinators, the need goes back to the first one, which has the satellite. The others pass on the result. Each decides whether it trusts the coordinator that reports it.

An ordinary `Question` such as "are you sure?" is not approval in this sense, because the coordinator did not check it.

**A limit:** the coordinator cannot detect a handler that hides a sensitive action. See [SECURITY.MD](../SECURITY.MD).
