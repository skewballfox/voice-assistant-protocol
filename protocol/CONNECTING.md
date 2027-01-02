# Connecting

This document says how components find a coordinator, agree a version, and say what they can do. [SECURITY.md](SECURITY.md) covers pairing, which happens once before all of this.

The messages are in [`connect.proto`](proto/vap/connect/v1alpha1/connect.proto) and [`registry.proto`](proto/vap/v1alpha1/registry.proto).

## Overview

| Step | What happens |
|---|---|
| 1. Find | The component finds a coordinator on the network, or has its address |
| 2. Prove | Both sides prove who they are, and set up encryption |
| 3. `Connect` | They agree a version, and how long a silent component still counts as connected. The coordinator says which identity it uses for the component (P21) |
| 4. `Describe` | The component says what it is, and then what it can do in each role. The coordinator says what it is allowed to do |

## Finding a coordinator

- **C1.** A coordinator SHOULD announce itself with DNS-SD, as the service `_vap._udp`. The announcement gives the port for CoAP over UDP.
- **C2.** If a person can give a component settings, for example in an app, on a web page or in a file, it MUST also accept the address of a coordinator there. DNS-SD does not work from outside the home, and not between some networks. A device with only a button does not need this.
- **C3.** Only coordinators announce themselves. A component MUST NOT announce itself, and MUST NOT put its identity in any unencrypted message.
- **C4.** An address or a network name proves nothing. A component knows that it has found its coordinator only when that coordinator proves its key. Both sides MUST accept that addresses change.

## Connect

- **C5.** The component starts the connection, and makes `Connect` the first call. This is also how a phone or a handler joins: once connected, the coordinator can call it.
- **C6.** `ConnectRequest.versions` lists the versions of the `vap` package that the component supports, newest first. The coordinator MUST choose the first one that it also supports. If there is none, it MUST answer `CONNECT_RESULT_NO_COMMON_VERSION` with its own versions.
- **C7.** The `vap.connect` package MUST stay compatible in every later version of VAP, because versions are agreed there.
- **C8.** A component with extensions calls `AgreeExtensions` right after `Connect`. An extension MUST be used only if it is in the answer. Without this call, no extension is used.
- **C9.** After a new `Connect`, all calls from an earlier connection of the same component end.

- **C10.** Not used any more. It was for CoAP over QUIC, which is [not part of version 1](EXTENSIONS.md#the-list).

### Silence

- **C11.** `ConnectRequest.max_silence_s` is the longest time that the component may be silent. The coordinator answers with `ConnectResponse.silence_s`, which MUST NOT be longer. Both are at least 20 seconds, so that a lost message can be sent again in time.
- **C12.** If a side has sent nothing for half of that time, it MUST send something. A side with nothing else to send uses a confirmable `POST` without a path and without a payload, protected with OSCORE. Any protected answer to it is enough, also an error. An empty CoAP message is not enough, because OSCORE cannot protect it and anyone could send it.
- **C13.** Only messages that pass the check of OSCORE count as arrived. If nothing arrives for the full time, the other side counts as gone. All its calls end. On a Unix socket, this happens at once when the socket closes (X44).

Suggested values are 60 seconds for a device with mains power, and up to an hour for a sleeping battery device.

## Describe

- **C14.** `Describe` MUST be the first call after `Connect`, or after `AgreeExtensions` if there is one. It lists the component's roles. One call for each role follows, such as `DescribeSatellite`, and `DescribeExtension` for an extension that needs it. A satellite then describes its layers, with `DescribeKeywords` and `DescribeText`. The coordinator MUST NOT send work for a role or a layer before it is described.
- **C15.** When something changes, a component MUST send the call that it belongs to again. It replaces only what that call said before. For example, a phone with a low battery sends `Describe` without the handler role, and stays a satellite. A new role needs `Describe`, and then its own call.
- **C16.** The coordinator MAY ask for the description at any time, with `RequestDescription`. The component then sends all the calls again, `Describe` first.
- **C17.** A component has the roles in `DescribeRequest.roles`, and no others. A receiver ignores roles that it does not know.
- **C18.** `DescribeResponse.allowed` lists what the user allows. Everything else is off. The coordinator MUST enforce this, and not trust the component to do so. If the user changes a permission, the coordinator SHOULD ask for the description again, and the component then sends `Describe`.

A description says what a component **can** do, such as languages, audio formats, voices and keywords. The data itself goes in the exchanges in the other documents.

### Intents

A handler can take plain text. If it prefers a structured meaning, it can register example sentences:

- **C19.** `SetIntents` is optional for both sides. It replaces the handler's whole set, and can be sent again at any time, for example when names of songs change. Several messages with the same name and language continue the same intent, so a slot can have thousands of examples.
- **C20.** A coordinator that does not support intents MUST answer the call with the status `UNIMPLEMENTED`. The handler MUST still work, with text.

## Leaving

- **C21.** A component that stops SHOULD send `Leave`. The coordinator MUST then send it no new work.
- **C22.** Paired and connected are different. If a paired component is needed but not connected, the coordinator SHOULD say so, and name it, for example "your phone is not here" or "I cannot reach the calendar". If it cannot speak, for example because the synthesizer is missing, it MUST show `STATE_FAILED`. A satellite that cannot reach the coordinator has a different sign (S41).

## Names

- **C23.** The coordinator keeps the name that people see for each component, and the user can change it. `PairingRecord.name` is only a suggestion when pairing.
- **C24.** A component MUST NOT be able to change that name after pairing. Otherwise a handler could pretend to be another one when the person is asked to approve something.

A device does not know what people call it. Two coordinators can have different names for it.

## Many at once

- **C25.** After a component starts, or when it loses its connection, it SHOULD wait a random time of up to 2 seconds before it connects. Otherwise, all of them reach the coordinator together after a power cut. A component that a person is waiting for SHOULD NOT wait.
- **C26.** A coordinator that restarted has lost the keys of its connections. It SHOULD answer a message that it has no key for with an unprotected 4.01 ([RFC 8613, section 8.2][oscore]). Anyone can forge this, so the component MUST NOT end its connection because of it. Instead, it SHOULD start a new key exchange beside the old connection, at most once every 5 seconds. Only when the new `Connect` is accepted does the old connection end (C9).

## On the same device

- **C27.** A coordinator MAY offer a Unix socket (X43). It SHOULD be at `/run/vap/coordinator.sock`, unless the user chose another place, so that handlers of different authors find it. A component MAY try it first. It MUST go on over UDP if the socket is not there or does not work, unless the user gave it only a socket.
- **C28.** A component uses the socket or UDP, and not both at once (C9). It is paired once, and the pairing counts for both.

The user does not have to type a code for each local handler. The program that installs a handler can give the coordinator its pairing code.

[oscore]: https://www.rfc-editor.org/rfc/rfc8613#section-8.2
