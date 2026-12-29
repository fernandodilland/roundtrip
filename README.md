# roundtrip

**English** · [Español](docs/README.es.md) · [Português](docs/README.pt-BR.md) · [Français](docs/README.fr.md) · [Deutsch](docs/README.de.md) · [日本語](docs/README.ja.md) · [简体中文](docs/README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](LICENSE)
[![crates.io version](https://img.shields.io/crates/v/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![crates.io downloads](https://img.shields.io/crates/d/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![docs.rs](https://img.shields.io/docsrs/roundtrip?style=social&logo=docsdotrs)](https://docs.rs/roundtrip)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/roundtrip/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/roundtrip/actions/workflows/ci.yml)

Tests that a serde type survives JSON, CBOR, MessagePack, bincode and postcard, and says which
field does not.

```rust
use roundtrip::check;
use serde::{Deserialize, Serialize};

#[derive(PartialEq, Serialize, Deserialize)]
struct Event {
    id: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    size: u64,
}

println!("{}", check(&Event { id: 7, note: None, size: 120 }));
```

```text
JSON: ok
CBOR, MessagePack with names: ok
MessagePack: note was not written, so what comes next is read in its place (because of `skip_serializing_if`)
bincode, postcard: note was not written, so what comes next is read in its place (because of `skip_serializing_if`)
```

A type can work for years in JSON, and then someone stores it with bincode or sends it with
MessagePack. Attributes that JSON accepts, such as `skip_serializing_if`, `flatten`, `untagged`
or `tag`, make it fail there. Sometimes there is not even an error, and the data is read wrong.

This does not need any of the formats: it only depends on serde.

## Usage

```sh
cargo add --dev roundtrip
```

```rust
#[test]
fn event_can_be_stored() {
    for note in [None, Some("hello".into())] {
        roundtrip::check(&Event { id: 7, note, size: 120 }).assert();
    }
}
```

- `report.assert()` fails if there is a problem in any family of formats, and
  `report.assert_in(&[Family::Text, Family::Named])` only looks at the ones that you use.
- `report.problem(family)` gives the path, such as `events[3].note`, and the reason.
- `check_by` is for types without `PartialEq`, or that have to be compared in another way.

| Family | Formats | What is special |
|---|---|---|
| `Text` | JSON | The keys are texts. `None`, `()`, `Some(None)` and `NaN` are the same |
| `Named` | CBOR, MessagePack with names | `None`, `()` and `Some(None)` are the same |
| `Compact` | MessagePack | The fields have no names, so none can be missing |
| `Positional` | bincode, postcard | There are no names or types: it has to read exactly what was written |

## Before you use it

- **It tests a value, not a type.** A field with `skip_serializing_if` only fails when it is
  skipped. Test one value with everything, and another one with nothing.
- A type passes only if it does in all the formats of the family. Something written as `u8` and
  read as `u32` can work in postcard, but not in bincode.
- **JSON can change the last digit of an `f64`, and this does not say so.** `serde_json` reads
  decimals in a fast way that is not exact: of 200,000 random numbers from 0 to 1, 10 % came back
  different. With its feature `float_roundtrip`, they are all the same.
- It does not know the limits of each format, such as how many levels can be inside others. TOML,
  YAML and CSV have more rules, and are not here.
- It does not say if a new version of a type can read what the old one wrote.
- To check exactly what a `Serialize` written by hand writes, use
  [`serde_test`](https://crates.io/crates/serde_test) or
  [`serde_assert`](https://crates.io/crates/serde_assert).

## How it is tested

Against the real formats: `serde_json`, `ciborium`, `rmp-serde` in its two modes, `postcard` and
`bincode` 1. The verdict of each family has to be the same as theirs with:

- types with the attributes of serde that change what is written;
- 3,000 random values of a type that has nearly everything inside;
- 27 types, each one written as itself and read as each of the others. Of these 2,916 verdicts, 4
  are different, because the two formats of the family do not write the same.

They only have to agree on whether the value survives. The reasons have their own tests.

## Minimum supported Rust version

Rust 1.88. The crate only depends on `serde`.

## Contributing

Bug reports, ideas and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first, and use
[Discussions](https://github.com/fernandodilland/roundtrip/discussions) for questions.

## License

[roundtrip](https://github.com/fernandodilland/roundtrip) is released under the [MIT license](LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
