# VAP contract

The protobuf files of VAP, the Voice Assistant Protocol. **Version 1 is a draft, and can still change in ways that are not compatible.**

**Do not change the files in this repository.** They come from [`protocol/proto`](https://github.com/skewballfox/voice-assistant-protocol/tree/v1-draft-spec/protocol/proto) in the specification, so that the documents and the contract always match. Changes are made there, and pushed here.

| Package | What it has |
|---|---|
| `vap.connect.v1alpha1` | Pairing, and agreeing on versions and extensions |
| `vap.v1alpha1` | Satellites, speech services and handlers |
| `vap.approval`, `vap.handoff`, `vap.live` | Optional extensions |
| `calls.v1alpha1` | How a streaming call delivers its messages. It has nothing to do with voice |

The [specification](https://github.com/skewballfox/voice-assistant-protocol/tree/v1-draft-spec/protocol) says what the messages mean, and when to send them.

## Use it in another repository

As a subtree. The files become part of your repository, so a normal clone has them:

```sh
git subtree add --prefix=proto https://github.com/skewballfox/vap-proto main --squash
git subtree pull --prefix=proto https://github.com/skewballfox/vap-proto main --squash  # later, to update
```

As a submodule. Your repository only points to a commit here:

```sh
git submodule add https://github.com/skewballfox/vap-proto proto
```

The limits use [Protovalidate](https://github.com/bufbuild/protovalidate). `buf` downloads its file by itself. For other compilers, `buf export . -o include` writes everything into one directory.
