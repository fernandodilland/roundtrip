# roundtrip

[English](../README.md) · **Español** · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![crates.io downloads](https://img.shields.io/crates/d/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![docs.rs](https://img.shields.io/docsrs/roundtrip?style=social&logo=docsdotrs)](https://docs.rs/roundtrip)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/roundtrip/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/roundtrip/actions/workflows/ci.yml)

Prueba que un tipo de serde sobreviva a JSON, CBOR, MessagePack, bincode y postcard, y dice qué
campo no lo hace.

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

Un tipo puede funcionar por años en JSON, y un día alguien lo guarda con bincode o lo manda con
MessagePack. Atributos que JSON acepta, como `skip_serializing_if`, `flatten`, `untagged` o
`tag`, lo hacen fallar ahí. A veces ni siquiera hay un error, y los datos se leen mal.

No necesita ninguno de los formatos: solo depende de serde.

## Uso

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

- `report.assert()` falla si hay un problema en cualquier familia de formatos, y
  `report.assert_in(&[Family::Text, Family::Named])` solo mira las que usas.
- `report.problem(familia)` da la ruta, como `events[3].note`, y la razón.
- `check_by` es para tipos sin `PartialEq`, o que se comparan de otra forma.

| Familia | Formatos | Qué tiene de especial |
|---|---|---|
| `Text` | JSON | Las claves son textos. `None`, `()`, `Some(None)` y `NaN` son lo mismo |
| `Named` | CBOR, MessagePack con nombres | `None`, `()` y `Some(None)` son lo mismo |
| `Compact` | MessagePack | Los campos no tienen nombre, así que no puede faltar ninguno |
| `Positional` | bincode, postcard | No hay nombres ni tipos: hay que leer exactamente lo que se escribió |

## Antes de usarla

- **Prueba un valor, no un tipo.** Un campo con `skip_serializing_if` solo falla cuando se salta.
  Prueba un valor con cada campo lleno y otro con lo opcional vacío.
- Un tipo solo pasa si lo hace en cada formato de la familia. Algo que se escribe como `u8` y se
  lee como `u32` puede funcionar en postcard, pero no en bincode.
- **JSON puede cambiar el último dígito de un `f64`, y esto no lo avisa.** `serde_json` lee los
  decimales de una forma rápida que no es exacta: de 200,000 números al azar entre 0 y 1, 10 %
  volvió distinto. Con su opción `float_roundtrip` vuelven todos iguales.
- No conoce los límites de cada formato, como cuántos niveles puede haber uno dentro de otro.
  TOML, YAML y CSV tienen más reglas, y no están.
- No dice si una versión nueva de un tipo puede leer lo que escribió la anterior.
- Para revisar exactamente qué escribe un `Serialize` hecho a mano, usa
  [`serde_test`](https://crates.io/crates/serde_test) o
  [`serde_assert`](https://crates.io/crates/serde_assert).

## Cómo se prueba

Contra los formatos reales: `serde_json`, `ciborium`, `rmp-serde` en sus dos modos, `postcard` y
`bincode` 1. El veredicto de cada familia tiene que ser igual al de ellos con:

- tipos con los atributos de serde que cambian lo que se escribe;
- 3,000 valores al azar de un tipo que tiene casi de cada cosa;
- 27 tipos, cada uno escrito como él mismo y leído como cada uno de los demás. De estos 2,916
  veredictos, 4 son distintos, porque los dos formatos de la familia no escriben lo mismo.

Solo tienen que coincidir en si el valor sobrevive. Las razones tienen sus propias pruebas.

## Versión mínima de Rust

Rust 1.88. Solo depende de `serde`.

## Cómo contribuir

Los reportes de errores, las ideas y los pull requests son bienvenidos. Primero lee
[CONTRIBUTING.md](../CONTRIBUTING.md), y usa
[Discussions](https://github.com/fernandodilland/roundtrip/discussions) para las preguntas.

## Licencia

[roundtrip](https://github.com/fernandodilland/roundtrip) se publica bajo la [licencia MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
