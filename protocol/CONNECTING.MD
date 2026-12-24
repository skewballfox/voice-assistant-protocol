# Connecting

This document says how components find a coordinator, agree a version, and say what they can do. [SECURITY.MD](SECURITY.MD) covers pairing, which happens once before all of this.

The messages are in [`connect.proto`](proto/vap/connect/v1alpha1/connect.proto) and [`registry.proto`](proto/vap/v1alpha1/registry.proto).

## Overview

| Step | What happens |
|---|---|
| 1. Find | The component finds a coordinator on the network, or has its address |
| 2. Prove | Both sides prove who they are, and set up encryption |
| 3. `Connect` | They agree a version, the extensions, and how long a silent component still counts as connected |
| 4. `Describe` | The component says what it is and what it can do. The coordinator says what it is allowed to do |

## Finding a coordinator

- **C1.** A coordinator SHOULD announce itself with DNS-SD, as the service `_vap._udp`. The announcement gives the port for CoAP over UDP.
- **C2.** A component MUST also accept an address that the user enters.
- **C3.** Only coordinators announce themselves. A component MUST NOT announce itself, and MUST NOT put its identity in any unencrypted message.
- **C4.** An address or a network name proves nothing. A component knows that it has found its coordinator only when that coordinator proves its key. Both sides MUST accept that addresses change.

## Connect

- **C5.** The component starts the connection, and makes `Connect` the first call. This is also how a phone or a handler joins: once connected, the coordinator can call it.
- **C6.** `ConnectRequest.versions` lists the versions of the `vap` package that the component supports, newest first. The coordinator MUST choose the first one that it also supports. If there is none, it MUST answer `CONNECT_RESULT_NO_COMMON_VERSION` with its own versions.
- **C7.** The `vap.connect` package MUST stay compatible in every later version of VAP, because versions are agreed there.
- **C8.** An extension MUST be used only if it is in `ConnectResponse.extensions`.
- **C9.** After a new `Connect`, all calls from an earlier connection of the same component end.

### Changing to QUIC

Every component uses CoAP over UDP to pair and connect. QUIC is optional.

- **C10.** If `ConnectResponse.quic_port` is present, a component that supports QUIC MAY open a QUIC connection to that port and make `Connect` there. It then uses only that connection. If QUIC fails, it MUST be able to go on over UDP.

### Silence

- **C11.** `ConnectRequest.max_silence_s` is the longest time that the component may be silent. The coordinator answers with `ConnectResponse.silence_s`, which MUST NOT be longer.
- **C12.** Each side MUST send something at least once in every period of that length. An empty confirmable CoAP message, or a QUIC PING frame, is enough.
- **C13.** If nothing arrives for that time, the other side counts as gone. All its calls end.

Suggested values are 60 seconds for a device with mains power, and up to an hour for a sleeping battery device.

## Describe

- **C14.** `Describe` MUST be the first call after `Connect`. The coordinator MUST NOT send work before it.
- **C15.** A component MUST send `Describe` again when something changes. For example, a phone with a low battery can stop being a handler, but stay a satellite. The new description replaces the old one.
- **C16.** The coordinator MAY ask for the description at any time, with `GetDescription`.
- **C17.** A component has a role if the field for that role is present in `Description`. A receiver ignores roles that it does not know.
- **C18.** `DescribeResponse.allowed` lists what the user allows. Everything else is off. The coordinator MUST enforce this, and not trust the component to do so. If the user changes a permission, the coordinator SHOULD ask for the description again, and the component then sends `Describe`.

A description says what a component **can** do, such as languages, audio formats, voices and keywords. The data itself goes in the exchanges in the other documents.

### Intents

A handler can take plain text. If it prefers a structured meaning, it can register example sentences:

- **C19.** `SetIntents` is optional for both sides. It replaces the handler's whole set, and can be sent again at any time, for example when names of songs change.
- **C20.** A coordinator that does not support intents MUST answer the call with the status `UNIMPLEMENTED`. The handler MUST still work, with text.

## Leaving

- **C21.** A component that stops SHOULD send `Leave`. The coordinator MUST then send it no new work.
- **C22.** Paired and connected are different. If a paired component is needed but not connected, the coordinator SHOULD say so, for example "your phone is not here".
