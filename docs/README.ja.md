# roundtrip

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · **日本語** · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![crates.io downloads](https://img.shields.io/crates/d/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![docs.rs](https://img.shields.io/docsrs/roundtrip?style=social&logo=docsdotrs)](https://docs.rs/roundtrip)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/roundtrip/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/roundtrip/actions/workflows/ci.yml)

serde の型が JSON、CBOR、MessagePack、bincode、postcard を往復しても保たれるかをテストし、保たれないフィールドを示します。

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

ある型が JSON で何年も問題なく動いていても、その後、誰かが bincode で保存したり、MessagePack で送ったりすることがあります。`skip_serializing_if`、`flatten`、`untagged`、`tag` のような、JSON では受け付けられる属性が、そこでは失敗の原因になります。エラーすら出ず、データが誤って読み込まれることもあります。

このクレートには、どのフォーマットのクレートも必要ありません。依存するのは serde だけです。

## 使い方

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

- `report.assert()` はいずれかのフォーマット系統に問題があれば失敗し、`report.assert_in(&[Family::Text, Family::Named])` は使う系統だけを調べます。
- `report.problem(family)` は、`events[3].note` のようなパスと、その理由を返します。
- `check_by` は、`PartialEq` のない型や、別の方法で比較する必要がある型のためのものです。

| 系統 | フォーマット | 特徴 |
|---|---|---|
| `Text` | JSON | キーは文字列です。`None`、`()`、`Some(None)`、`NaN` は同じになります |
| `Named` | CBOR、名前付きの MessagePack | `None`、`()`、`Some(None)` は同じになります |
| `Compact` | MessagePack | フィールドに名前がないため、どれも欠けることができません |
| `Positional` | bincode、postcard | 名前も型もないため、書き込んだとおりに読み込む必要があります |

## 使う前に

- **テストするのは値で、型ではありません。** `skip_serializing_if` を持つフィールドは、省略されたときにだけ失敗します。すべてが入った値と、何も入っていない値の両方をテストしてください。
- 型が合格するのは、系統内のすべてのフォーマットで通る場合だけです。`u8` として書き込んで `u32` として読み込むものは、postcard では動いても、bincode では動かないことがあります。
- **JSON は `f64` の最後の桁を変えることがありますが、このクレートはそれを指摘しません。** `serde_json` は小数を、厳密ではない高速な方法で読み込みます。0 から 1 までの 200,000 個の無作為な数のうち、10 % は違う値になって戻りました。`float_roundtrip` 機能を有効にすると、すべて同じになります。
- 入れ子にできる階層数のような、各フォーマットの制限は把握していません。TOML、YAML、CSV にはさらに多くの規則があり、対象外です。
- 型の新しい版が、古い版の書き込んだデータを読めるかどうかは示しません。
- 手書きの `Serialize` が何を書き込むかを正確に確かめるには、[`serde_test`](https://crates.io/crates/serde_test) や [`serde_assert`](https://crates.io/crates/serde_assert) を使ってください。

## テスト方法

実際のフォーマット、つまり `serde_json`、`ciborium`、二つのモードの `rmp-serde`、`postcard`、`bincode` 1 と照合しています。各系統の判定は、次のものについて、それらの結果と一致しなければなりません。

- 書き込まれる内容を変える serde の属性を持つ型。
- ほぼあらゆるものを含む型の、3,000 個の無作為な値。
- 27 個の型を、それぞれ自身の型として書き込み、ほかの各型として読み込んだ場合。この 2,916 件の判定のうち 4 件は異なります。系統内の二つのフォーマットの書き込み内容が同じではないためです。

一致が必要なのは、値が保たれるかどうかだけです。理由については、別のテストがあります。

## サポートする最小の Rust バージョン

Rust 1.88 です。依存クレートは `serde` だけです。

## コントリビューション

バグ報告、アイデア、プルリクエストを歓迎します。まず [CONTRIBUTING.md](../CONTRIBUTING.md) をお読みください。質問には [Discussions](https://github.com/fernandodilland/roundtrip/discussions) をご利用ください。

## ライセンス

[roundtrip](https://github.com/fernandodilland/roundtrip) は [MIT ライセンス](../LICENSE)の下で公開されています。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
