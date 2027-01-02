# Choosing the encryption for version 1

**Status: open decision, 2027-01-01.** This note is for people who design or review VAP's security. It changes no rule.

## Summary

- **Version 1 should not be final while P-256 is its only kind of key.** NIST deprecated P-256 on 2026-12-30, and disallows it for new keys and signatures after 2027-12-31 ([1], [2]).
- **The preferred replacement is EDHOC with ML-KEM keys (option C).** On paper, it is the only option that keeps every rule in [SECURITY.md](../protocol/SECURITY.md), avoids large signatures and contains no P-256. But it is an early draft, and we found no library for it.
- **The fallback is DTLS 1.3 (option E).** Its library is further along, but it still signs with P-256 or P-384.
- **Until then, we keep building with OSCORE and the present P-256 method.** OSCORE itself is not affected.

No security expert has reviewed this note.

## Terms

| Term | Meaning |
|---|---|
| **P-256, P-384** | Elliptic curves. Keys and signatures can be made with them |
| **Key exchange** | How two sides agree on a secret key over an open network |
| **Signature** | Here, how a side proves that it has its private key |
| **ML-KEM** | A newer method for key exchange, made to resist quantum computers |
| **ML-DSA** | A newer method for signatures, with the same aim |
| **Hybrid** | An old and a new method together. It is safe while either one is |
| **OSCORE** | Encryption for CoAP messages |
| **EDHOC** | The small key exchange that sets up OSCORE. Newer drafts call it LAKE |
| **DTLS** | TLS for UDP. It has its own key exchange and encryption |
| **Shared key** | One secret that both sides store. Also called a PSK |

## What changed

| From | P-256 and Ed25519 | P-384 and RSA |
|---|---|---|
| 2026-12-30 | Deprecated | Acceptable |
| 2028 | Disallowed, except for old signatures and old data | Acceptable |
| 2029 | | Deprecated |
| 2033 | | Planned to be disallowed |

Source: [1]. Five US agencies also name P-256 and Ed25519 among the algorithms to replace first ([3]).

- **Reason.** NIST names progress towards quantum computers, and recent findings by US AI labs ([1]). The findings are not public ([4]). We found no claim that P-256 has been broken in practice.
- **Who must follow.** The dates are for US federal systems ([4]). They do not bind VAP. But products that use VAP may have to meet them, and a new protocol should not start with a deprecated method.
- **Hybrids stay allowed.** P-256 may still be used together with ML-KEM after 2027 ([2]).

## What this means for VAP

| Part | Uses P-256? |
|---|---|
| Pairing: SPAKE2+ | Yes |
| Each connection: EDHOC key exchange and signatures (P11) | Yes |
| TLS keys for QUIC (P14) | Yes |
| Identity (P12, P20) | Made from the P-256 key |
| The contract | Only in its two kinds of key so far. [Other kinds have room](#what-is-ready-in-the-contract) |
| The pairing calls | Yes. The sizes in `StartPairing` are those of P-256 |
| OSCORE: AES-CCM and SHA-256 | No. Both stay acceptable ([4]) |

**Recorded traffic matters most.** Someone could record encrypted audio now, and decrypt it later if the key exchange is broken. A signature that is broken later does not reveal old recordings. So the key exchange is more urgent than the signatures. This is our reasoning.

## Options for each connection

Option A is the present method. Sizes marked * are our calculations, from the sizes in [5], [6] and [7]. They leave out CoAP, UDP and IP headers.

| | A. Present | B. ML-DSA signatures | C. ML-KEM keys | D. Shared key | E. DTLS 1.3 |
|---|---|---|---|---|---|
| Free of P-256 | No | Yes | Yes | Yes, with ML-KEM | Only the key exchange |
| Hides the device from a false coordinator (P5) | Yes | Yes | Yes | **No** | Yes |
| Handshake data | 216 bytes ([7]) | About 6,400 bytes* | About 3,200 bytes* | About 1,600 bytes* | At least 2,300 bytes* |
| Standard | Finished | Draft | Early draft | Nearly finished, but its ML-KEM part is a draft | Finished |
| Library in Rust | `lakers`, not released yet | None found | None found | `lakers`, without ML-KEM | `dimpl`, needs the standard library |

None of them has been measured on an ESP32-C3 with VAP.

### A. Keep P-256, or move to P-384

EDHOC method 0, as P11 says now.

**For**
- It works in our SDK today. `lakers` added method 0 on 2026-12-10 ([8]).
- It has the smallest messages ([7]).
- EDHOC already has a cipher suite with P-384, number 24 ([7]).

**Against**
- P-256 is deprecated now, and disallowed after 2027 ([1]).
- P-384 only gains time. It is deprecated after 2028 ([1]).
- Neither protects recorded traffic against a future quantum computer.

### B. EDHOC with ML-KEM and ML-DSA

Method 0 stays. ML-KEM replaces the key exchange, and ML-DSA the signatures ([9]).

**For**
- It changes VAP's design least. The draft calls ML-DSA a "drop-in replacement" for the old signatures ([9]).
- It keeps the identity protection of method 0 ([9]).
- NIST accepts both methods, with no end date ([4]).

**Against**
- Each signature has 2,420 bytes, and each public key 1,312 ([6]). Two of the three messages no longer fit in one packet.
- The draft warns that some small devices may not manage it ([9]).
- The draft is not finished, and its cipher suites have no numbers yet ([9]).
- The draft has no hybrid yet, but says that one could be added later ([9]). Until then, nothing else protects the connection if ML-KEM fails.

### C. EDHOC with ML-KEM keys

Each side has an ML-KEM key instead of a signature key. It proves who it is by decrypting something that only it can decrypt ([10]).

**For**
- It has no signatures, so it needs about half as much data as option B*.
- Each message should fit in one packet*. The largest parts are 800 and 768 bytes ([5]), and CoAP suggests at most 1,024 bytes of content ([11]).
- The component stays hidden from a false coordinator, as P5 requires ([10]).
- Each side keeps its own private key, so P2 and P3 stay as they are.
- It aims to limit a theft: one side's stolen key alone should not let the thief pretend to be others to that side ([10]).

**Against**
- It is an early draft, version 01 ([10]). It can still change a lot.
- We found no library for it. `lakers` has no ML-KEM code ([8]).
- It needs five messages instead of three ([10]).
- It has no hybrid yet, as in option B.

### D. EDHOC with a shared key

Pairing gives both sides one secret. Each connection uses it together with a new key exchange ([12]).

**For**
- It has the smallest messages of the options with ML-KEM*.
- The draft is nearly finished: the working group has asked for publication ([12]).
- `lakers` already has the method, but without ML-KEM ([8]).
- The shared key protects traffic against quantum computers, even with an old key exchange, as long as nobody gets the key ([12]).

**Against**
- **It breaks P5.** A false coordinator can learn the component's identifier ([12]). Someone could then track a phone.
- A stolen key lets the thief pretend to be either side ([12]). If a coordinator's storage is stolen, that covers all its components.
- Identity is no longer a public key. P2, P12 and P20 to P24 would have to change.
- The secret must be as strong as 128 random bits ([12]). A short pairing code is not enough by itself.
- If pairing still uses P-256, someone who breaks it could get the shared key.

### E. DTLS 1.3 instead of OSCORE and EDHOC

**For**
- The hybrid key exchange X25519MLKEM768 is a finished standard ([13]), and `dimpl` 0.10.0 supports it ([14]). So recorded traffic can be protected first.
- It protects every CoAP message. [OSCORE does not](#oscore-or-dtls).
- Someone has run a changed `dimpl` on an ESP32-C3 with CoAP for 70 minutes, without errors ([15]).
- ML-DSA signatures for TLS 1.3 are approved, and wait for publication ([16]).

**Against**
- `dimpl` signs only with P-256 or P-384 ([14]). Until that changes, the problem is only half solved.
- `dimpl` still needs the standard library. Support for small devices is a proposal, and not merged ([15]).
- The test on the ESP32-C3 took about 38 KiB of stack and about 25 KiB of heap ([15]). It used P-256, so ML-KEM will differ.
- We found no support for raw public keys in `dimpl`. Each side would wrap its key in a certificate, and compare that with the pairing.
- With ML-DSA, the two signatures and two public keys add about 7,500 bytes*.

The C library wolfSSL has ML-KEM and ML-DSA, and supports ML-KEM in DTLS 1.3 ([17]). Its free licence is GPLv3 ([18]), which many products cannot use.

## OSCORE or DTLS

This choice is older than the news about P-256. We decided on 2026-12-28 to build with OSCORE, and to allow a change to DTLS before version 1 is final.

**For OSCORE**
- It is small. Our test code adds about 18 KB of flash, and needs 752 bytes of RAM for each connection. It was built for the ESP32-C3's processor type, but not run there. See [small devices](#what-is-known-about-small-devices).
- It can protect a message through a CoAP proxy, from end to end ([19]).
- It works with any key exchange, so the method can change without changing OSCORE.
- It already works in our SDK.

**Against OSCORE**
- It does not protect CoAP's message types and numbers. An attacker on the path can forge confirmations and resets ([19]). So a plain CoAP ping proves nothing.
- A CoAP message that is sent again keeps its OSCORE counter. Next to live audio, a small replay window then refuses it. With DTLS, each copy gets a new number ([11]).
- EDHOC and OSCORE leave details to us, such as the exact bytes of a credential. Each one is a chance for two programs not to work together.
- No expert has reviewed the OSCORE code in our SDK.

**For and against DTLS:** see option E.

### What is known about small devices

| Part | Evidence |
|---|---|
| OSCORE | The test code in `research/bench/core` adds about 18 KB of flash for the ESP32-C3's processor type, and needs 752 bytes of RAM for each connection. It was built, but not run on the chip |
| EDHOC and SPAKE2+ | Not measured |
| Speed while streaming audio, and memory left beside Wi-Fi and keyword detection | Not measured |

## Options for pairing

Pairing must also change. These options work with any of the options above, except where noted.

| Option | For | Against |
|---|---|---|
| **1. Keep SPAKE2+ with P-256** | Finished standard ([20]). Works today. A short code is enough | Deprecated. It is safe only while nobody can solve P-256's underlying problem ([20]) |
| **2. A newer method for short codes**, such as CPaceOQUAKE+ | A short code is enough. Made to resist quantum computers, and a hybrid ([21]) | The draft is one group's proposal, and no working group has adopted it ([21]). Larger messages |
| **3. A long secret in a QR code**, used once with option D | No special pairing method. The short code's weakness is gone | Typing it needs about 26 letters and digits*. One side needs a camera. Needs ML-KEM in EDHOC |

**We prefer option 3**, with typing as the slow alternative. The component reveals an identifier, as in option D, but only once. It can be a random one that is used only for this pairing. This use is our idea, so it needs a review.

## Recommendation

1. **Keep OSCORE, and keep P-256 for development only.**
2. **Keep the contract ready for other keys.** [The first step is done](#what-is-ready-in-the-contract).
3. **Aim for option C**, with pairing option 3.
4. **Change to option E** if `dimpl` supports small devices and ML-DSA before option C has a stable draft and a library.
5. **Get a security review** before version 1 is final.

Before we decide, we need:
- the time, memory and flash of ML-KEM and ML-DSA on an ESP32-C3
- a stable draft of option C, and the plans of `lakers` for ML-KEM
- the plans of `dimpl` for ML-DSA and small devices

## What is ready in the contract

- `KeyKind` names the use and the type of each key. A new type needs only a new value.
- `PublicKey.key` can have up to 1,312 bytes. That is enough for ML-KEM-512, ML-KEM-768 and ML-DSA-44 ([5], [6]), but not for the larger types.
- This room had to be made now, because core messages may not grow within a version (G32). The largest pairing message went from 549 to 2,789 bytes. A device that supports only P-256 does not need to reserve more (P9).
- Both sides agree on the kinds when they pair (P9), and the identity can come from any kind (P12, P20).

Before a second type is added, three things need attention:

- **Protection of the choice.** `GetPairingResponse` is not encrypted. An attacker could remove the better kinds from the list. The component must repeat its list in its encrypted record, and the coordinator must compare the two.
- **More code on the smallest satellites.** A record with such a key may not fit in one packet. They then need [block-wise transfer](../protocol/TRANSPORT.md#messages-longer-than-one-packet), which they can leave out now (X42).
- **A way to change the kind of a paired component.** Now a new key needs a new pairing (P24).

## How the facts were checked

We checked each claim against the relevant parts of its source on 2027-01-01, except where the list below says otherwise. Three limits:

- **The NIST documents behind the dates were not out yet** on 2026-12-31 ([4]). The dates come from NIST's news page and data file.
- **"We found no library"** means that we searched the code and issues of `lakers` and `dimpl`. We did not search every library.
- **The results in [15]** are from one person's report. We did not repeat them.

How the sizes marked * were calculated:

| Size | Calculation, in bytes |
|---|---|
| Option B | 216, without two old keys (32 each) and two old signatures (64 each), plus 800 + 768 + 2 × 2,420 |
| Option C | 800 + 3 × 768, plus about 100 for the rest |
| Option D | 800 + 768, plus small parts |
| Option E | 1,216 + 1,120 for the key exchange ([13]). Certificates and signatures come on top |
| ML-DSA in option E | 2 × 2,420 + 2 × 1,312 |
| Typed secret | 128 bits, at 5 bits for each character |

## Sources

1. [NIST: Cryptographic Algorithm Transition Timelines][1], 2026-12-30
2. [NIST: status data for each algorithm][2], the records for ECDH and ECDSA
3. [NIST: joint statement of five US agencies][3], December 2026
4. [PostQuantum.com: NIST's transition timeline][4], updated 2026-12-31. Not an official source
5. [FIPS 203: ML-KEM][5]. Sizes checked through a search of NIST's site, and the ciphertext size also in [9]
6. [FIPS 204: ML-DSA][6]. Sizes checked through a search of NIST's site
7. [RFC 9528: EDHOC][7], table 1 for sizes, and section 10.2 for cipher suites
8. [`lakers`: method 0][8], and the code at commit `86c5075`
9. [LAKE with post-quantum cipher suites, draft 02][9], sections 2, 4 and 6
10. [LAKE with KEM keys, draft 01][10], sections 3 and 6
11. [RFC 7252: CoAP][11], section 4.6 for sizes, and section 9.1 for DTLS
12. [LAKE with a shared key, draft 11][12], section 9. [Its status](https://datatracker.ietf.org/doc/draft-ietf-lake-edhoc-psk/)
13. [RFC 10024: hybrid key exchange for TLS 1.3][13]
14. [`dimpl` 0.10.0: README][14]
15. [`dimpl` issue 216: support without the standard library][15]
16. [ML-DSA for TLS 1.3: status][16]
17. [wolfSSL: list of changes][17]
18. [wolfSSL: licence][18]
19. [RFC 8613: OSCORE][19], the abstract, and appendix D
20. [RFC 9383: SPAKE2+][20], section 3.2 and appendix B
21. [Hybrid post-quantum password authenticated key exchange, draft 05][21]

[1]: https://csrc.nist.gov/News/2026/accelerating-cryptographic-algorithm-transition
[2]: https://csrc.nist.gov/csrc/media/Projects/crypto-transitions/data/crypto-status.json
[3]: https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography
[4]: https://postquantum.com/pqc-migration-timelines/nist-cryptographic-transition-timeline/
[5]: https://nvlpubs.nist.gov/nistpubs/fips/nist.fips.203.pdf
[6]: https://nvlpubs.nist.gov/nistpubs/fips/nist.fips.204.pdf
[7]: https://www.rfc-editor.org/rfc/rfc9528
[8]: https://github.com/lake-rs/lakers/pull/487
[9]: https://www.ietf.org/archive/id/draft-ietf-lake-pqsuites-02.txt
[10]: https://www.ietf.org/archive/id/draft-ietf-lake-authkem-edhoc-01.txt
[11]: https://www.rfc-editor.org/rfc/rfc7252
[12]: https://www.ietf.org/archive/id/draft-ietf-lake-edhoc-psk-11.txt
[13]: https://www.rfc-editor.org/rfc/rfc10024
[14]: https://github.com/algesten/dimpl/blob/0.10.0/README.md
[15]: https://github.com/algesten/dimpl/issues/216
[16]: https://datatracker.ietf.org/doc/draft-ietf-tls-mldsa/
[17]: https://github.com/wolfSSL/wolfssl/blob/master/ChangeLog.md
[18]: https://github.com/wolfSSL/wolfssl/blob/master/LICENSING
[19]: https://www.rfc-editor.org/rfc/rfc8613
[20]: https://www.rfc-editor.org/rfc/rfc9383
[21]: https://www.ietf.org/archive/id/draft-vos-cfrg-pqpake-05.txt
