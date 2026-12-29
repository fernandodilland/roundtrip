# roundtrip

[English](../README.md) · [Español](README.es.md) · **Português** · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![crates.io downloads](https://img.shields.io/crates/d/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![docs.rs](https://img.shields.io/docsrs/roundtrip?style=social&logo=docsdotrs)](https://docs.rs/roundtrip)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/roundtrip/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/roundtrip/actions/workflows/ci.yml)

Testa se um tipo do serde sobrevive a JSON, CBOR, MessagePack, bincode e postcard, e diz qual
campo não sobrevive.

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

Um tipo pode funcionar durante anos em JSON, e então alguém o armazena com bincode ou o envia
com MessagePack. Atributos que o JSON aceita, como `skip_serializing_if`, `flatten`,
`untagged` ou `tag`, fazem com que ele falhe ali. Às vezes nem há um erro, e os dados são
lidos errado.

Isto não precisa de nenhum dos formatos: depende apenas do serde.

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

- `report.assert()` falha se houver um problema em qualquer família de formatos, e
  `report.assert_in(&[Family::Text, Family::Named])` só olha as que você usa.
- `report.problem(family)` dá o caminho, como `events[3].note`, e o motivo.
- `check_by` é para tipos sem `PartialEq`, ou que precisam ser comparados de outra forma.

| Família | Formatos | O que tem de especial |
|---|---|---|
| `Text` | JSON | As chaves são textos. `None`, `()`, `Some(None)` e `NaN` são a mesma coisa |
| `Named` | CBOR, MessagePack com nomes | `None`, `()` e `Some(None)` são a mesma coisa |
| `Compact` | MessagePack | Os campos não têm nomes, então nenhum pode faltar |
| `Positional` | bincode, postcard | Não há nomes nem tipos: é preciso ler exatamente o que foi escrito |

## Antes de usar

- **Ele testa um valor, não um tipo.** Um campo com `skip_serializing_if` só falha quando é
  omitido. Teste um valor com tudo, e outro com nada.
- Um tipo só passa se passar em todos os formatos da família. Algo escrito como `u8` e lido
  como `u32` pode funcionar em postcard, mas não em bincode.
- **O JSON pode mudar o último dígito de um `f64`, e isto não avisa.** O `serde_json` lê
  decimais de uma forma rápida que não é exata: de 200.000 números aleatórios de 0 a 1, 10%
  voltaram diferentes. Com a feature `float_roundtrip` dele, todos voltam iguais.
- Ele não conhece os limites de cada formato, como quantos níveis podem estar uns dentro dos
  outros. TOML, YAML e CSV têm mais regras, e não estão aqui.
- Ele não diz se uma versão nova de um tipo consegue ler o que a antiga escreveu.
- Para verificar exatamente o que um `Serialize` escrito à mão grava, use o
  [`serde_test`](https://crates.io/crates/serde_test) ou o
  [`serde_assert`](https://crates.io/crates/serde_assert).

## Como é testado

Contra os formatos reais: `serde_json`, `ciborium`, `rmp-serde` em seus dois modos, `postcard`
e `bincode` 1. O veredito de cada família tem que ser o mesmo que o deles com:

- tipos com os atributos do serde que mudam o que é escrito;
- 3.000 valores aleatórios de um tipo que tem quase de tudo dentro;
- 27 tipos, cada um escrito como ele mesmo e lido como cada um dos outros. Desses 2.916
  vereditos, 4 são diferentes, porque os dois formatos da família não escrevem a mesma coisa.

Eles só precisam concordar sobre se o valor sobrevive. Os motivos têm seus próprios testes.

## Versão mínima de Rust suportada

Rust 1.88. O crate depende apenas de `serde`.

## Como contribuir

Relatos de bugs, ideias e pull requests são bem-vindos. Leia primeiro o
[CONTRIBUTING.md](../CONTRIBUTING.md) e use as
[Discussions](https://github.com/fernandodilland/roundtrip/discussions) para
perguntas.

## Licença

O [roundtrip](https://github.com/fernandodilland/roundtrip) é distribuído
sob a [licença MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
