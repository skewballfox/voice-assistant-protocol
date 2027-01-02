# Contributing

VAP is a draft, so questions and problems are as useful as changes. If something is unclear, or you have to guess to build it, that is an error in the specification. Please [open an issue](https://github.com/skewballfox/voice-assistant-protocol/issues).

[The roadmap](protocol/ROADMAP.md) lists what is still open.

## Check your change

You need [`just`](https://just.systems), [`uv`](https://docs.astral.sh/uv/) and Node. From `protocol/`:

```sh
just check
```

This installs the other tools inside `protocol/tools`, and checks the contract, the examples and the documents against each other. [CONFORMANCE.md](protocol/CONFORMANCE.md#checks) says what it looks for. Every pull request runs it too.

## Change a rule

- **Keep the numbers.** Programs and tests refer to rules such as G15. Add a new rule after the last one of its letter, and do not renumber others.
- **Say what the other side can observe.** How a program works inside is its own choice.
- **Change everything that belongs to the rule:** the document, the contract in `protocol/proto`, and the example conversations. `protocol/examples/make.py` writes the examples, so change that file and not the `.jsonl` files.
- **Add a check if an example can show the rule.** `protocol/tools/check.py` has the checks, and wrong versions of the examples that must be refused.
- **Keep the core small.** Core messages of a satellite may not grow within a version (G32).
- **Do not assume a product.** Rules must not depend on one smart home system, language model or SDK.

Say why in the pull request. If the reason is a measurement or a comparison, put it in [`research/`](research/README.md), so that others can repeat it.

## Propose an extension

Anyone can make an extension, and nobody has to approve it. Use a name that starts with a domain that you control, such as `example.com/lip-sync`. [EXTENSIONS.md](protocol/EXTENSIONS.md) has the rules. An extension can become an official part of the specification after two independent implementations (E6).

## Tools

VAP has no code generator of its own. If a tool is missing, it is better to add it to an existing project, or to make something that others can use too.

## License

Contributions are under the [BSD 3-Clause license](LICENSE), like the rest.
