# roundtrip

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · **Deutsch** · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![crates.io downloads](https://img.shields.io/crates/d/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![docs.rs](https://img.shields.io/docsrs/roundtrip?style=social&logo=docsdotrs)](https://docs.rs/roundtrip)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/roundtrip/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/roundtrip/actions/workflows/ci.yml)

Testet, ob ein serde-Typ JSON, CBOR, MessagePack, bincode und postcard übersteht, und sagt,
welches Feld es nicht tut.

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

Ein Typ kann jahrelang in JSON funktionieren, und dann speichert ihn jemand mit bincode oder
verschickt ihn mit MessagePack. Attribute, die JSON akzeptiert, etwa `skip_serializing_if`,
`flatten`, `untagged` oder `tag`, lassen ihn dort scheitern. Manchmal gibt es nicht einmal
einen Fehler, und die Daten werden falsch gelesen.

Dafür wird keines der Formate gebraucht: Es hängt nur von serde ab.

## Verwendung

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

- `report.assert()` schlägt fehl, wenn es in irgendeiner Formatfamilie ein Problem gibt, und
  `report.assert_in(&[Family::Text, Family::Named])` betrachtet nur die, die du verwendest.
- `report.problem(family)` liefert den Pfad, etwa `events[3].note`, und den Grund.
- `check_by` ist für Typen ohne `PartialEq` oder für solche, die anders verglichen werden
  müssen.

| Familie | Formate | Was besonders ist |
|---|---|---|
| `Text` | JSON | Die Schlüssel sind Texte. `None`, `()`, `Some(None)` und `NaN` sind dasselbe |
| `Named` | CBOR, MessagePack mit Namen | `None`, `()` und `Some(None)` sind dasselbe |
| `Compact` | MessagePack | Die Felder haben keine Namen, also darf keines fehlen |
| `Positional` | bincode, postcard | Es gibt weder Namen noch Typen: Es muss genau das gelesen werden, was geschrieben wurde |

## Bevor du es verwendest

- **Es testet einen Wert, keinen Typ.** Ein Feld mit `skip_serializing_if` scheitert nur, wenn
  es übersprungen wird. Teste einen Wert, bei dem alles gefüllt ist, und einen weiteren, bei
  dem nichts gefüllt ist.
- Ein Typ besteht nur, wenn er in allen Formaten der Familie besteht. Etwas, das als `u8`
  geschrieben und als `u32` gelesen wird, kann in postcard funktionieren, in bincode aber
  nicht.
- **JSON kann die letzte Ziffer eines `f64` verändern, und das hier meldet es nicht.**
  `serde_json` liest Dezimalzahlen auf eine schnelle Art, die nicht exakt ist: Von 200.000
  Zufallszahlen zwischen 0 und 1 kamen 10 % anders zurück. Mit seinem Feature
  `float_roundtrip` sind alle gleich.
- Es kennt die Grenzen der einzelnen Formate nicht, etwa wie viele Ebenen ineinander liegen
  dürfen. TOML, YAML und CSV haben mehr Regeln und sind nicht dabei.
- Es sagt nicht, ob eine neue Version eines Typs lesen kann, was die alte geschrieben hat.
- Um genau zu prüfen, was ein von Hand geschriebenes `Serialize` schreibt, nimm
  [`serde_test`](https://crates.io/crates/serde_test) oder
  [`serde_assert`](https://crates.io/crates/serde_assert).

## Wie es getestet wird

Gegen die echten Formate: `serde_json`, `ciborium`, `rmp-serde` in seinen zwei Modi,
`postcard` und `bincode` 1. Das Urteil jeder Familie muss dasselbe sein wie deren Urteil bei:

- Typen mit den serde-Attributen, die ändern, was geschrieben wird;
- 3.000 zufälligen Werten eines Typs, in dem fast alles vorkommt;
- 27 Typen, jeder als er selbst geschrieben und als jeder der anderen gelesen. Von diesen
  2.916 Urteilen weichen 4 ab, weil die zwei Formate der Familie nicht dasselbe schreiben.

Sie müssen nur darin übereinstimmen, ob der Wert übersteht. Die Gründe haben eigene Tests.

## Minimal unterstützte Rust-Version

Rust 1.88. Das Crate hängt nur von `serde` ab.

## Mitwirken

Fehlerberichte, Ideen und Pull Requests sind willkommen. Lies zuerst
[CONTRIBUTING.md](../CONTRIBUTING.md) und nutze die
[Discussions](https://github.com/fernandodilland/roundtrip/discussions) für
Fragen.

## Lizenz

[roundtrip](https://github.com/fernandodilland/roundtrip) wird unter der
[MIT-Lizenz](../LICENSE) veröffentlicht.
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
