# roundtrip

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · **Français** · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![crates.io downloads](https://img.shields.io/crates/d/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![docs.rs](https://img.shields.io/docsrs/roundtrip?style=social&logo=docsdotrs)](https://docs.rs/roundtrip)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/roundtrip/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/roundtrip/actions/workflows/ci.yml)

Teste qu'un type serde survit à JSON, CBOR, MessagePack, bincode et postcard, et dit quel
champ n'y survit pas.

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

Un type peut fonctionner pendant des années en JSON, puis quelqu'un le stocke avec bincode ou
l'envoie avec MessagePack. Des attributs que JSON accepte, comme `skip_serializing_if`,
`flatten`, `untagged` ou `tag`, le font alors échouer. Parfois il n'y a même pas d'erreur, et
les données sont mal lues.

Ce crate n'a besoin d'aucun de ces formats : il ne dépend que de serde.

## Utilisation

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

- `report.assert()` échoue s'il y a un problème dans une famille de formats, quelle qu'elle
  soit, et `report.assert_in(&[Family::Text, Family::Named])` ne regarde que celles que vous
  utilisez.
- `report.problem(family)` donne le chemin, comme `events[3].note`, et la raison.
- `check_by` est destiné aux types sans `PartialEq`, ou qu'il faut comparer d'une autre façon.

| Famille | Formats | Particularité |
|---|---|---|
| `Text` | JSON | Les clés sont des textes. `None`, `()`, `Some(None)` et `NaN` sont identiques |
| `Named` | CBOR, MessagePack avec noms | `None`, `()` et `Some(None)` sont identiques |
| `Compact` | MessagePack | Les champs n'ont pas de nom, aucun ne peut donc manquer |
| `Positional` | bincode, postcard | Il n'y a ni noms ni types : il faut lire exactement ce qui a été écrit |

## Avant de l'utiliser

- **Il teste une valeur, pas un type.** Un champ avec `skip_serializing_if` n'échoue que
  lorsqu'il est omis. Testez une valeur avec tout, et une autre avec rien.
- Un type ne réussit que s'il réussit dans tous les formats de la famille. Ce qui est écrit
  comme `u8` et lu comme `u32` peut fonctionner avec postcard, mais pas avec bincode.
- **JSON peut changer le dernier chiffre d'un `f64`, et ce crate ne le signale pas.**
  `serde_json` lit les décimales d'une façon rapide qui n'est pas exacte : sur 200 000 nombres
  aléatoires de 0 à 1, 10 % sont revenus différents. Avec sa fonctionnalité `float_roundtrip`,
  ils sont tous identiques.
- Il ne connaît pas les limites de chaque format, comme le nombre de niveaux qui peuvent être
  imbriqués. TOML, YAML et CSV ont plus de règles, et ne sont pas là.
- Il ne dit pas si une nouvelle version d'un type peut lire ce que l'ancienne a écrit.
- Pour vérifier exactement ce qu'écrit un `Serialize` écrit à la main, utilisez
  [`serde_test`](https://crates.io/crates/serde_test) ou
  [`serde_assert`](https://crates.io/crates/serde_assert).

## Comment il est testé

Face aux formats réels : `serde_json`, `ciborium`, `rmp-serde` dans ses deux modes, `postcard`
et `bincode` 1. Le verdict de chaque famille doit être le même que le leur avec :

- des types avec les attributs de serde qui changent ce qui est écrit ;
- 3 000 valeurs aléatoires d'un type qui contient presque tout ;
- 27 types, chacun écrit sous sa propre forme et lu comme chacun des autres. Sur ces 2 916
  verdicts, 4 sont différents, parce que les deux formats de la famille n'écrivent pas la même
  chose.

Ils doivent seulement s'accorder sur la survie ou non de la valeur. Les raisons ont leurs
propres tests.

## Version minimale de Rust prise en charge

Rust 1.88. Le crate ne dépend que de `serde`.

## Contribuer

Les signalements de bugs, les idées et les pull requests sont les bienvenus.
Lisez d'abord [CONTRIBUTING.md](../CONTRIBUTING.md), et utilisez les
[Discussions](https://github.com/fernandodilland/roundtrip/discussions) pour
vos questions.

## Licence

[roundtrip](https://github.com/fernandodilland/roundtrip) est distribué
sous la [licence MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
