# VAP: Voice Assistant Protocol

A protocol that connects the parts of a voice assistant: devices that listen and speak, speech services, and programs that answer.

**Version 1 is a draft.** Start with [`protocol/README.MD`](protocol/README.MD).

| Directory | What it has |
|---|---|
| [`protocol`](protocol/README.MD) | The draft specification, its protobuf contract, and example conversations |
| [`research`](research/README.md) | Why the design looks like this: benchmarks, existing smart home systems, current research, and the open choice of encryption |

The Rust SDK, in [`vap-sdks`](https://github.com/skewballfox/vap-sdks), is being built against the draft. You do not need it to use VAP.

## Where it comes from

This is a fork of the original [Voice Assistant Protocol](https://github.com/secretsauceai/voice-assistant-protocol) by Secret Sauce AI. Version 1 is a new design, and is not compatible with it. For the original specification and its programs, see that repository.

## License

[BSD 3-Clause](LICENSE)
