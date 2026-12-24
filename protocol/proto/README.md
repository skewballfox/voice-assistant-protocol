# vap-proto

Protobuf contract for VAP, the [Voice Assistant Protocol](https://github.com/skewballfox/voice-assistant-protocol/tree/v1-draft-spec/protocol).

**Status:** draft. Expect breaking changes until version 1.

## Usage

Add it to your repository as a subtree:

```sh
git subtree add --prefix=proto https://github.com/skewballfox/vap-proto.git main --squash
```

Or as a submodule:

```sh
git submodule add https://github.com/skewballfox/vap-proto.git proto
```

The files import [Protovalidate](https://github.com/bufbuild/protovalidate). `buf` fetches it for you. For other compilers, run `buf export . -o include`.

## Contributing

This repository is a mirror. Change the files in the [specification](https://github.com/skewballfox/voice-assistant-protocol/tree/v1-draft-spec/protocol/proto) instead.

## License

[BSD 3-Clause](LICENSE)
