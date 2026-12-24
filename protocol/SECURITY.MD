# Security

This document covers encryption, identity, pairing, permissions and private data.

**Status:** the requirements are firm. The method for pairing and keys is a **proposal**. No security expert has reviewed it, and it has not been measured on the smallest target, an ESP32-C3.

There are three separate questions:

| Question | When | Can it be turned off? |
|---|---|---|
| Is this component genuine? | When it is paired, and at each connection | No |
| What may it do? | When it is added, and for each message | No, but the user chooses the answer |
| Did a person approve this action? | Only when an action needs it | Yes. See [HANDLERS.MD](HANDLERS.MD#approval) |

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

Both are P-256 keys for ES256 signatures. The EDHOC standard requires its implementations to support cipher suites with this ([RFC 9528, section 8][edhoc]), and TLS 1.3 requires it too ([RFC 8446, section 9.1][tls]).

**The two keys are separate** because neither standard says that sharing one key between them is safe. The second key costs 33 bytes in the pairing, and only for a component that supports QUIC.

### Pairing

The component has a **pairing code**, for example printed on the device or shown by the program. The coordinator gets it from the user.

1. The user tells the coordinator to add a component. The component sends `RequestPairing`.
2. The coordinator calls `GetPairing`, at the address that the request came from.
3. Both run SPAKE2+ ([RFC 9383][spake]) with `StartPairing` and `FinishPairing`. This turns the short code into a strong key, without revealing the code. The coordinator is the prover, and the component is the verifier.
4. In `FinishPairing`, each side sends its `PairingRecord`, encrypted with that key: its identity, its name and its public keys.

Rules:

- **P8.** Pairing runs only over CoAP over UDP. The three pairing calls and `RequestPairing` are the only ones allowed without encryption. A component MUST refuse the pairing calls when it is not waiting to be paired, and a coordinator MUST refuse `RequestPairing` when the user is not adding a component.
- **P9.** The coordinator MUST send only the kinds of key that are in `GetPairingResponse.key_uses`. Each side MUST check the other's SPAKE2+ confirmation before it sends or accepts a record.
- **P10.** The code MUST have at least 8 random digits. It MUST NOT be the same for all devices of a model. After 5 wrong attempts, the component MUST stop waiting to be paired until a person starts it again.
- **P11.** A device with a printed code SHOULD store only the SPAKE2+ verifier values, and not the code.

Details:

| Part | Value |
|---|---|
| SPAKE2+ | P256-SHA256-HKDF-SHA256-HMAC-SHA256 |
| Context | The text `vap.connect.v1alpha1 pairing`. Both SPAKE2+ identities are empty, because they would be readable |
| `w0s` and `w1s` | 40 bytes each, from PBKDF2-HMAC-SHA256 of the code, with `salt` and `iterations` |
| Record keys | HKDF-SHA256 of `K_shared`, 16 bytes, with the info text `coordinator record` or `component record` |
| Record encryption | AES-128-CCM with a 16-byte tag. The nonce is 13 zero bytes, because each key is used once |

### Each connection

**CoAP over UDP:**

- **P12.** The component runs EDHOC as the initiator, over CoAP ([RFC 9668][edhoc-oscore]), with method 0 (signatures on both sides) and cipher suite 2 or 3. The result sets up OSCORE ([RFC 8613][oscore]). Every other CoAP message MUST be protected with OSCORE.
- **P13.** Each side is named only by a key identifier (`kid`): the first 8 bytes of the SHA-256 of its public key.
- **P14.** OSCORE counters MUST NOT be used twice with the same key. A device that has not saved them MUST run EDHOC again after a restart.

**CoAP over QUIC:**

- **P15.** The component is the TLS client. Both sides MUST use raw public keys ([RFC 7250][rpk]) and check them against the pairing. The coordinator MUST require a key from the component. OSCORE is not used.
- **P16.** Neither side may use 0-RTT data, because an attacker can replay it. Unencrypted parts of the TLS handshake MUST NOT contain the component's identity.

**Does this hide the component from unknown networks?** Yes, according to the standards. EDHOC protects the identity of the initiator against active attackers ([RFC 9528, section 9.1][edhoc]), and TLS 1.3 does the same for the client ([RFC 8446, appendix E.1][tls]). Both protect the coordinator only against passive ones. So someone on the home network can learn that a certain coordinator is there.

### What is known about small devices

| Part | Evidence |
|---|---|
| OSCORE | The test code in `bench/core` adds about 18 KB of flash for the ESP32-C3's processor type, and needs 752 bytes of RAM for each connection. It was built, but not run on the chip |
| EDHOC and SPAKE2+ | Not measured |
| Speed while streaming audio, and memory left beside Wi-Fi and keyword detection | Not measured |

## Permissions

- **P17.** The user decides what each component may do. New permissions MUST be off until the user allows them.
- **P18.** The coordinator MUST enforce permissions itself.

| Permission | Allows a component to |
|---|---|
| `PERMISSION_RECEIVE_AUDIO` | Receive audio of people, and not only text |
| `PERMISSION_START_SPEAKING` | Speak without being asked |
| `PERMISSION_RECEIVE_SPEAKER` | Receive a guess at who is speaking |

A role also needs permission: a component can say that it is a recognizer, but the coordinator uses it only if the user allows it. The user can also allow or block each named item that a handler uses.

## Private data

- **P19.** If an answer is private, every component that hears, reads or shows it MUST be told before the person speaks. None of them may keep, log or show it.
- **P20.** Logs SHOULD NOT contain audio or transcripts unless the user turned this on.

## What VAP cannot protect against

- **A handler that hides a sensitive action.** The handler does the action, so it can simply not ask. The user can set stricter rules for a handler, and SHOULD give each handler only the access that it needs.
- **A copied voice.** A guess at who is speaking is not proof.
- **A dishonest component with permission.** For example, a recognizer hears everything that it is sent.

[edhoc]: https://www.rfc-editor.org/rfc/rfc9528
[tls]: https://www.rfc-editor.org/rfc/rfc8446
[spake]: https://www.rfc-editor.org/rfc/rfc9383
[edhoc-oscore]: https://www.rfc-editor.org/rfc/rfc9668
[oscore]: https://www.rfc-editor.org/rfc/rfc8613
[rpk]: https://www.rfc-editor.org/rfc/rfc7250
