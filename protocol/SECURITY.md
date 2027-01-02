# Security

This document covers encryption, identity, pairing, permissions and private data.

**Status:** the requirements are firm. The method for pairing and keys is a **proposal**. No security expert has reviewed it, and it has not been measured on the smallest target, an ESP32-C3.

**P-256 is provisional.** NIST deprecated it on 2026-12-30, so every use of it below is for development only, and must be replaced or joined by a newer method before version 1 is final. OSCORE is used for now, and DTLS may replace it. [The research on encryption](../research/encryption-options.md) compares the options.

There are three separate questions:

| Question | When | Can it be turned off? |
|---|---|---|
| Is this component genuine? | When it is paired, and at each connection | No |
| What may it do? | When it is added, and for each message | No, but the user chooses the answer |
| Did a person approve this action? | Only when an action needs it | Yes. See [HANDLERS.md](HANDLERS.md#approval) |

## Requirements

- **P1.** Every VAP connection MUST be encrypted, and both sides MUST prove who they are. There is no unencrypted mode, and no setting for one. The only exception is the pairing exchange below.
- **P2.** Identity is a key, and not an address or a name.
- **P3.** Each component MUST have its own keys. Two components MUST NOT share a key.
- **P4.** The user pairs each component once. A component can be paired with several coordinators.
- **P5.** The coordinator MUST prove itself first. A component MUST NOT reveal its identity to a network or coordinator that it does not know. Otherwise others could track a phone.
- **P6.** Either side MUST be able to remove a pairing alone, for example when a device is lost. The removed side can then no longer connect.
- **P7.** The method MUST work on the smallest supported device.

A device that cannot do this can connect through an adapter. The link behind the adapter is outside VAP, so the adapter says whether it is encrypted.

## Proposed method

### Keys

| Key | Who has it | Used for |
|---|---|---|
| EDHOC key | Every component and coordinator | Setting up OSCORE, for CoAP over UDP |
| TLS key | Only those that support QUIC | TLS 1.3, inside QUIC |

`KeyKind` names the use and the type of each key, so that new types can be added. The only type so far is P-256, for ES256 signatures. The EDHOC standard requires its implementations to support cipher suites with this ([RFC 9528, section 8][edhoc]), and TLS 1.3 requires it too ([RFC 8446, section 9.1][tls]).

**The two keys are separate** because neither standard says that sharing one key between them is safe. The second key makes the pairing larger, but only for a component that supports QUIC.

### Pairing

The component has a **pairing code**, for example printed on the device or shown by the program. The coordinator gets it from the user.

1. The user tells the coordinator to add a component. The component sends `RequestPairing`.
2. The coordinator calls `GetPairing`, at the address that the request came from.
3. Both run SPAKE2+ ([RFC 9383][spake]) with `StartPairing` and `FinishPairing`. This turns the short code into a strong key, without revealing the code. The coordinator is the prover, and the component is the verifier.
4. In `FinishPairing`, each side sends its `PairingRecord`, encrypted with that key: its name and its public keys. The identity follows from the key (P20).

Rules:

- **P8.** Pairing runs only over CoAP over UDP. The three pairing calls and `RequestPairing` are the only ones allowed without encryption. A component MUST refuse the pairing calls when it is not waiting to be paired, and a coordinator MUST refuse `RequestPairing` when the user is not adding a component.
- **P9.** The component lists the kinds of key that it supports in `GetPairingResponse.key_kinds`, the preferred ones first. For each use, the coordinator MUST choose the first kind that it also supports, and send one key of that kind. The component MUST answer with its keys of the same kinds. If they share no kind for EDHOC, the coordinator MUST stop the pairing, and SHOULD tell the user why. Each side MUST refuse a key that does not have the form and length of its kind. For received keys and records, a side MAY reserve only what the kinds that it supports need. Each side MUST check the other's SPAKE2+ confirmation before it sends or accepts a record.
- **P10.** The code MUST have at least 8 random digits. It MUST NOT be the same for all devices of a model. The component MUST count every `StartPairing` that it answers as an attempt, and not only a wrong `FinishPairing`: its answer already shows the other side whether the code was right, so someone who guesses never makes the next call. After each attempt without success, it MUST wait before it answers the next one: 1 second, and then twice as long each time, up to 1 minute. Until then, it MUST answer `StartPairing` with the status `RESOURCE_EXHAUSTED`, and MUST go on with an attempt that is already running. The coordinator MAY try again by itself. The wait starts again from 1 second only when a pairing succeeds or a person restarts the pairing on the component.

At one attempt a minute, a stranger has a chance of about 1 in 69,000 to find an 8-digit code in a whole day. A component SHOULD therefore stop waiting to be paired when nobody needs it. A stranger who keeps trying can still delay a pairing, but the component recovers by itself when they stop.

**Advice:** a device with a printed code should store only the SPAKE2+ verifier values, and not the code. Someone who reads its memory then does not learn the code.

[The exact values](#values-for-pairing) are at the end.

### Each connection

**CoAP over UDP:**

- **P11.** The component runs EDHOC as the initiator, over CoAP ([RFC 9528, appendix A.2.1][edhoc]), with method 0 (signatures on both sides) and cipher suite 2 or 3. The result sets up OSCORE ([RFC 8613][oscore]). Every other CoAP request and response MUST be protected with OSCORE, except the answer in C26. OSCORE cannot protect resets and empty confirmations, so they prove nothing (X38).
- **P12.** Each side is named only by a key identifier (`kid`): the first 8 bytes of the SHA-256 of its public key, in the form of `PublicKey.key`. This works for every kind of key. The `kid` never changes, also if the coordinator uses another identity (P21). If two known keys have the same `kid`, the receiver MUST try both.
- **P13.** OSCORE counters MUST NOT be used twice with the same key. A device that has not saved them MUST run EDHOC again after a restart. The replay window MUST have room for at least 1,024 messages. OSCORE's default is 32, but a message that is sent again keeps its counter, and up to about 1,000 newer messages can arrive before its last copy.

Both sides must also share [the exact bytes](#values-for-edhoc), which are at the end.

**CoAP over QUIC:**

- **P14.** The component is the TLS client. Both sides MUST use raw public keys ([RFC 7250][rpk]) and check them against the pairing. The coordinator MUST require a key from the component. OSCORE is not used.
- **P15.** Neither side may use 0-RTT data, because an attacker can replay it. Unencrypted parts of the TLS handshake MUST NOT contain the component's identity.

**Does this hide the component from unknown networks?** Yes, according to the standards. EDHOC protects the identity of the initiator against active attackers ([RFC 9528, section 9.1][edhoc]), and TLS 1.3 does the same for the client ([RFC 8446, appendix E.1][tls]). Both protect the coordinator only against passive ones. So someone on the home network can learn that a certain coordinator is there.

## Permissions

- **P16.** The user decides what each component may do. New permissions MUST be off until the user allows them.
- **P17.** The coordinator MUST enforce permissions itself.

| Permission | Allows a component to |
|---|---|
| `PERMISSION_RECEIVE_AUDIO` | Receive audio of people, and not only text |
| `PERMISSION_START_SPEAKING` | Speak without being asked |
| `PERMISSION_START_LISTENING` | Turn on a microphone without being asked, for example after an announcement |
| `PERMISSION_LISTEN_ON_SPEECH` | Send audio whenever a satellite hears speech, before a keyword is found (S37). What people say near it leaves the device |
| `PERMISSION_RECEIVE_SPEAKER` | Receive a guess at who is speaking |

A role also needs permission: a component can say that it is a recognizer, but the coordinator uses it only if the user allows it. The user can also allow or block each named item that a handler uses.

## Private data

- **P18.** If an answer is private, every component that hears, reads or shows it MUST be told before the person speaks. None of them may keep, log or show it. If a reply is private, every component that speaks or shows it MUST be told with the text or before it. None of them may keep or log it (H43 to H45, V15, S40).
- **P19.** A component MUST NOT log audio, transcripts or the text of replies, or store them after the conversation, unless the user turned this on. What the person asked to store, such as a dictated note, is not affected. A component MUST NOT send usage or diagnostic data to its maker or anyone else unless the user turned that on too, as a separate choice. Nothing private (P18) may be stored for logs or diagnostics, also not if the user turned them on.

A user may want to store only mistakes, for example to train a wake word. A coordinator can offer this as one setting. While it is on, the coordinator can hold the last few turns in memory for a short time. If the person says "I did not call you" or "I meant the kitchen", it stores the turn that was corrected, and the others are deleted. VAP has no messages for this.

## Identity, and pairing again

- **P20.** The identity of a component or coordinator is made from its EDHOC key: the `kid` of P12, as 16 lowercase hexadecimal digits. A component with EDHOC keys of several kinds uses the one from the pairing with that coordinator. So nobody can choose the identity of another component.
- **P21.** The coordinator uses this identity for the component, unless another key already has it, or P24 applies. If another key has it, the coordinator MUST choose a random one of the same form that is free. It MUST send the identity that it uses in every `ConnectResponse.identity`. The component uses that one with this coordinator only, and MUST NOT treat a different value as an error.
- **P22.** An identity belongs to one key at a time. The coordinator MUST NOT give it to another key, except as in P24, because handlers may remember it.
- **P23.** If a key that is already paired is paired again, it is the same component. The coordinator MUST keep its identity, name and permissions, and MUST NOT add a second one.
- **P24.** A new key is a new component, until the user says that it replaces an old one. The coordinator SHOULD ask this when pairing, and MAY suggest a component with a similar name that is not connected. It MUST NOT decide this itself, because a name proves nothing. If the user agrees, the new key gets the old identity and name. The coordinator MUST remove the old key and end its connection, and MUST show the user the permissions before they apply to the new key.
- **P25.** A component MUST NOT delete a pairing, or start waiting to be paired, because a connection failed or an unprotected message said so. Otherwise an attacker could cause it. Only a person can start this. The component SHOULD show that it cannot connect.

| What happened | What the person does | Result |
|---|---|---|
| The component lost its pairings, but not its key | Pairs it again | The same component (P23) |
| The coordinator lost the pairing | Pairs it again | The identity is the same, because it is made from the key, unless the coordinator had chosen another one. The name and the permissions must be set again |
| Factory reset, or damaged storage, so the key is new | Pairs it, and says which component it replaces | The old identity and name, with the new key (P24) |
| The same, but the person says that it is new | Pairs it | A new component. The old one stays until the user removes it |
| The device was replaced by another one | As after a factory reset | The same |

A component SHOULD keep its key when it only forgets its pairings. A factory reset SHOULD make a new key, because the device may get a new owner.

## What VAP cannot protect against

- **A handler that hides a sensitive action.** The handler does the action, so it can simply not ask. The user can set stricter rules for a handler, and SHOULD give each handler only the access that it needs.
- **A copied voice.** A guess at who is speaking is not proof.
- **A dishonest component with permission.** For example, a recognizer hears everything that it is sent.

## Appendix: exact values

These belong to the rules. Two implementations work together only if they use the same values.

### Values for pairing

| Part | Value |
|---|---|
| SPAKE2+ | P256-SHA256-HKDF-SHA256-HMAC-SHA256 |
| Context | The text `vap.connect.v1alpha1 pairing`. Both SPAKE2+ identities are empty, because they would be readable |
| `w0s` and `w1s` | 40 bytes each, from PBKDF2-HMAC-SHA256 of the code, with `salt` and `iterations` |
| Record keys | HKDF-SHA256 of `K_shared`, 16 bytes, with the info text `coordinator record` or `component record` |
| Record encryption | AES-128-CCM with a 16-byte tag. The nonce is 13 zero bytes, because each key is used once |

- **P26.** The coordinator MUST refuse more than 1,000,000 `iterations` before it calculates, because anyone can send this number and keep it busy.

### Values for EDHOC

| Part | Value |
|---|---|
| Credential (CRED_I, CRED_R) | A CWT Claims Set with a COSE key, in exactly these bytes: `a1 08 a1 01 a4 01 02 02 48`, the 8 bytes of the `kid`, `20 01 21 58 20`, and the 32 bytes of x: the public key without its first byte. In CBOR's notation: `{8: {1: {1: 2, 2: kid, -1: 1, -2: x}}}` |
| How a side names its credential (ID_CRED_I, ID_CRED_R) | Only by the `kid`. The receiver takes the full public key from the pairing |
| Connection identifiers | The component's has 1 byte, and the coordinator's has 2 to 7, so they always differ |
| Message 4 | Not used. The first message with OSCORE shows the component that both sides have the same keys |
| Combined request of [RFC 9668][edhoc-oscore] | Not used |
| External authorization data | None is sent |

- **P27.** Each side MUST choose a connection identifier that none of its other connections uses.

The bytes of the credential are for P-256. Another kind of key needs its own.

### Test vector

This is for P-256. Use it to check an implementation. The private key is the number 1, so never use it for anything else.

| Part | Bytes |
|---|---|
| `PublicKey.key` | `036b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296` |
| `kid` | `5baff89de7de5c1d` |
| Credential, 54 bytes | `a108a101a4010202485baff89de7de5c1d20012158206b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296` |

[edhoc]: https://www.rfc-editor.org/rfc/rfc9528
[tls]: https://www.rfc-editor.org/rfc/rfc8446
[spake]: https://www.rfc-editor.org/rfc/rfc9383
[edhoc-oscore]: https://www.rfc-editor.org/rfc/rfc9668
[oscore]: https://www.rfc-editor.org/rfc/rfc8613
[rpk]: https://www.rfc-editor.org/rfc/rfc7250
