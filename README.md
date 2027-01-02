# VAP: Voice Assistant Protocol

A protocol that connects the parts of a voice assistant: devices that listen and speak, speech services, and programs that answer.

```mermaid
flowchart LR
    S["Satellites<br>listen and speak"] <--> C["Coordinator<br>runs the conversation"]
    C <--> V["Speech services<br>speech to text and back"]
    C <--> H["Handlers<br>answer requests"]
```

For example, someone says "Hey assistant, turn off the lights":

1. A **satellite** hears the keyword, and sends the audio to the **coordinator**.
2. A **speech service** turns the audio into text.
3. A **handler** gets the text, turns off the lights, and answers "The lights are off".
4. A speech service turns the answer into audio, and the satellite plays it.

Each part can come from a different maker. VAP defines what they say to each other, and not what a handler does. [The same example with its messages](protocol/GENERAL.md#one-conversation) is in the specification.

**Version 1 is a draft.** Start with [`protocol/README.md`](protocol/README.md).

| Directory | What it has |
|---|---|
| [`protocol`](protocol/README.md) | The draft specification, its protobuf contract, and example conversations |
| [`research`](research/README.md) | Why the design looks like this: benchmarks, existing smart home systems, current research, and the open choice of encryption |

The Rust SDK, in [`vap-sdks`](https://github.com/skewballfox/vap-sdks), is being built against the draft. You do not need it to use VAP.

## Where it comes from

This is a fork of the original [Voice Assistant Protocol](https://github.com/secretsauceai/voice-assistant-protocol) by Secret Sauce AI. Version 1 is a new design, and is not compatible with it. For the original specification and its programs, see that repository.

## Contributing

Questions, problems and changes are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) says how.

## License

[BSD 3-Clause](LICENSE)
