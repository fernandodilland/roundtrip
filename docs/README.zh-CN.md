# roundtrip

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · **简体中文**

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![crates.io downloads](https://img.shields.io/crates/d/roundtrip?style=social&logo=rust)](https://crates.io/crates/roundtrip)
[![docs.rs](https://img.shields.io/docsrs/roundtrip?style=social&logo=docsdotrs)](https://docs.rs/roundtrip)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/roundtrip/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/roundtrip/actions/workflows/ci.yml)

测试一个 serde 类型能否经由 JSON、CBOR、MessagePack、bincode 和 postcard 完好往返，并指出哪个字段不行。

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

一个类型可能在 JSON 中正常工作多年，后来有人用 bincode 存储它，或用 MessagePack 发送它。JSON 能接受的一些属性，例如 `skip_serializing_if`、`flatten`、`untagged` 或 `tag`，会让它在那里失败。有时甚至不会报错，数据却被读错了。

本库不需要上述任何格式库：它只依赖 serde。

## 用法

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

- 只要任一格式族存在问题，`report.assert()` 就会失败；`report.assert_in(&[Family::Text, Family::Named])` 则只检查你所用的格式族。
- `report.problem(family)` 给出路径（例如 `events[3].note`）和原因。
- `check_by` 用于没有实现 `PartialEq` 或需要以其他方式比较的类型。

| 格式族 | 格式 | 特殊之处 |
|---|---|---|
| `Text` | JSON | 键是文本。`None`、`()`、`Some(None)` 和 `NaN` 没有区别 |
| `Named` | CBOR、带字段名的 MessagePack | `None`、`()` 和 `Some(None)` 没有区别 |
| `Compact` | MessagePack | 字段没有名称，因此任何字段都不能缺失 |
| `Positional` | bincode、postcard | 没有名称和类型信息：读取时必须与写入的内容完全一致 |

## 使用之前

- **它测试的是值，而不是类型。** 带 `skip_serializing_if` 的字段只有在被跳过时才会出问题。请用一个所有内容齐全的值测试一次，再用一个什么都没有的值测试一次。
- 只有在格式族的所有格式中都通过，类型才算通过。以 `u8` 写入、以 `u32` 读取，在 postcard 中可能可行，但在 bincode 中不行。
- **JSON 可能改变 `f64` 的最后一位，而本库不会指出这一点。** `serde_json` 以一种快速但不精确的方式读取小数：在 0 到 1 之间的 200,000 个随机数中，有 10 % 读回后发生了变化。启用它的 `float_roundtrip` 特性后，全部保持一致。
- 它不了解各种格式的限制，例如最多允许嵌套多少层。TOML、YAML 和 CSV 有更多规则，不在支持范围内。
- 它不会说明类型的新版本能否读取旧版本写出的数据。
- 要精确检查手写的 `Serialize` 实现写出了什么，请使用 [`serde_test`](https://crates.io/crates/serde_test) 或 [`serde_assert`](https://crates.io/crates/serde_assert)。

## 它是如何测试的

以真实的格式库为对照：`serde_json`、`ciborium`、两种模式下的 `rmp-serde`、`postcard` 和 `bincode` 1。在以下情况中，每个格式族的判定必须与这些格式库的结果一致：

- 带有会改变写出内容的各种 serde 属性的类型；
- 一个几乎包含所有内容的类型的 3,000 个随机值；
- 27 个类型，每个类型按自身写入，再分别按其他各类型读取。在这 2,916 个判定中，有 4 个不一致，原因是同一格式族的两种格式写出的内容并不相同。

两者只需在值能否完好保留这一点上一致。原因说明另有专门的测试。

## 最低支持的 Rust 版本

Rust 1.88。本 crate 只依赖 `serde`。

## 参与贡献

欢迎提交 bug 报告、想法和 pull request。请先阅读 [CONTRIBUTING.md](../CONTRIBUTING.md)，有问题请到 [Discussions](https://github.com/fernandodilland/roundtrip/discussions) 提问。

## 许可证

[roundtrip](https://github.com/fernandodilland/roundtrip) 基于 [MIT 许可证](../LICENSE)发布。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland)。
