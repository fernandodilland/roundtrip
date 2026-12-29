//! The verdicts have to be the same as those of the real formats.

#![allow(missing_docs)]
#![allow(clippy::option_option)] // They are one of the things that some formats lose.

use bincode::Options;
use proptest::num;
use proptest::prelude::*;
use roundtrip::{Family, check};
use serde::de::DeserializeOwned;
use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Debug;
use std::marker::PhantomData;

/// If a value comes back the same, from all the formats of each family.
fn real<T: Serialize + DeserializeOwned + PartialEq>(value: &T) -> [(Family, bool, String); 4] {
    let same = |read: Option<T>| read.is_some_and(|read| read == *value);
    let json = || serde_json::from_str(&serde_json::to_string(value).ok()?).ok();
    let cbor = || {
        let mut bytes = Vec::new();
        ciborium::into_writer(value, &mut bytes).ok()?;
        let mut rest = &bytes[..];
        ciborium::from_reader(&mut rest)
            .ok()
            .filter(|_| rest.is_empty())
    };
    let named = || rmp_serde::from_slice(&rmp_serde::to_vec_named(value).ok()?).ok();
    let compact = || rmp_serde::from_slice(&rmp_serde::to_vec(value).ok()?).ok();
    let postcard = || {
        let bytes = postcard::to_stdvec(value).ok()?;
        let (value, rest) = postcard::take_from_bytes(&bytes).ok()?;
        rest.is_empty().then_some(value)
    };
    let bincode = || {
        let options = bincode::DefaultOptions::new().with_fixint_encoding();
        options.deserialize(&options.serialize(value).ok()?).ok()
    };
    let all = |family, results: &[(&str, bool)]| {
        (
            family,
            results.iter().all(|(_, survives)| *survives),
            format!("{results:?}"),
        )
    };
    [
        all(Family::Text, &[("serde_json", same(json()))]),
        all(
            Family::Named,
            &[
                ("ciborium", same(cbor())),
                ("rmp-serde with names", same(named())),
            ],
        ),
        all(Family::Compact, &[("rmp-serde", same(compact()))]),
        all(
            Family::Positional,
            &[("postcard", same(postcard())), ("bincode", same(bincode()))],
        ),
    ]
}

/// Checks that the verdicts are the same.
#[track_caller]
fn agree<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T) {
    let report = check(value);
    for (family, survives, formats) in real(value) {
        assert_eq!(
            report.problem(family).is_none(),
            survives,
            "{formats} for {value:?}\n{report}"
        );
    }
}

macro_rules! types {
    ($($(#[$attribute:meta])* $kind:ident $name:ident $body:tt)*) => {$(
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        $(#[$attribute])*
        $kind $name $body
    )*};
}

types! {
    struct Plain { a: u8, b: String, c: Option<i64>, d: Vec<u16>, e: (bool, char), f: f64 }
    struct Skips { a: u8, #[serde(default, skip_serializing_if = "Option::is_none")] note: Option<String>, b: u32 }
    struct SkipsLast { a: u8, #[serde(default, skip_serializing_if = "Option::is_none")] note: Option<String> }
    struct Inner { x: u8, y: String }
    struct Flat { a: u8, #[serde(flatten)] inner: Inner }
    struct FlatMap { a: u8, #[serde(flatten)] rest: BTreeMap<String, u8> }
    struct FlatNumbers { a: u8, #[serde(flatten)] rest: BTreeMap<u32, u8> }
    enum Plainly { Unit, One(u8), Two(u8, String), Named { x: u8, y: Option<u8> } }
    #[serde(untagged)] enum Untagged { Number(u32), Text(String), Named { x: u8 } }
    #[serde(tag = "kind")] enum Tagged { Unit, Named { x: u8, y: String }, One(Inner) }
    #[serde(tag = "kind", content = "data")] enum Adjacent { Unit, One(u8), Named { x: u8 } }
    #[serde(rename_all = "kebab-case")] enum Renamed { FirstOne, SecondOne(u8) }
    struct Defaulted { a: u8, #[serde(default)] b: u8 }
    struct Hidden { a: u8, #[serde(skip)] b: u8 }
    struct Alias { #[serde(rename = "other", alias = "old")] a: u8 }
    #[serde(transparent)] struct Transparent { a: u32 }
    #[serde(deny_unknown_fields)] struct Strict { a: u8, b: u8 }
    struct Raw { #[serde(with = "serde_bytes")] bytes: Vec<u8> }
    struct Deep { items: Vec<Skips>, by_name: BTreeMap<String, Skips> }
    enum Mixed { Skips { #[serde(default, skip_serializing_if = "Option::is_none")] a: Option<u8>, b: u8 } }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Unit;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Newtype(u32);
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Pair(u8, String);
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Key {
    First,
    Second,
}

#[test]
fn plain_types() {
    let plain = |c, f| Plain {
        a: 1,
        b: "é\"\n".into(),
        c,
        d: vec![1, 60000],
        e: (true, 'ñ'),
        f,
    };
    agree(&plain(None, 0.1));
    agree(&plain(Some(-5), 1e300));
    agree(&plain(Some(i64::MIN), 3.0));
    agree(&());
    agree(&Unit);
    agree(&Newtype(7));
    agree(&Pair(7, String::new()));
    agree(&[1_u8, 2, 3]);
    agree(&(1_u8, -2_i16, u64::MAX, f32::MIN_POSITIVE, 0.1_f32));
    agree(&Vec::<Plain>::new());
    agree(&String::new());
    agree(&Some(Newtype(1)));
    agree(&Transparent { a: 3 });
    agree(&Alias { a: 3 });
    agree(&Strict { a: 3, b: 4 });
    agree(&Defaulted { a: 3, b: 4 });
    agree(&BTreeSet::from([3, 1, 2]));
    agree(&Raw {
        bytes: vec![0, 255, 128],
    });
    agree(&Raw { bytes: vec![] });
    agree(&Ok::<u8, String>(3));
    agree(&std::time::Duration::new(3, 4));
    agree(&(1..5));
    agree(&std::net::IpAddr::from([127, 0, 0, 1]));
}

#[test]
fn enums() {
    for value in [
        Plainly::Unit,
        Plainly::One(3),
        Plainly::Two(3, "a".into()),
        Plainly::Named { x: 1, y: None },
        Plainly::Named { x: 1, y: Some(2) },
    ] {
        agree(&value);
        agree(&Some(value.clone()));
        agree(&vec![value.clone(), value]);
    }
    for value in [
        Untagged::Number(3),
        Untagged::Text("a".into()),
        Untagged::Named { x: 3 },
    ] {
        agree(&value);
    }
    for value in [
        Tagged::Unit,
        Tagged::Named {
            x: 3,
            y: "a".into(),
        },
        Tagged::One(Inner {
            x: 3,
            y: "a".into(),
        }),
    ] {
        agree(&value);
    }
    for value in [Adjacent::Unit, Adjacent::One(3), Adjacent::Named { x: 3 }] {
        agree(&value);
    }
    agree(&Renamed::FirstOne);
    agree(&Renamed::SecondOne(3));
}

#[test]
fn attributes() {
    for note in [None, Some("a".to_owned())] {
        let skips = Skips {
            a: 1,
            note: note.clone(),
            b: 2,
        };
        agree(&skips);
        agree(&SkipsLast { a: 1, note });
        agree(&Deep {
            items: vec![skips.clone()],
            by_name: BTreeMap::new(),
        });
        agree(&Deep {
            items: vec![],
            by_name: BTreeMap::from([("a".into(), skips)]),
        });
    }
    agree(&Mixed::Skips { a: None, b: 1 });
    agree(&Mixed::Skips { a: Some(1), b: 1 });
    agree(&Flat {
        a: 1,
        inner: Inner {
            x: 2,
            y: "a".into(),
        },
    });
    agree(&FlatMap {
        a: 1,
        rest: BTreeMap::from([("b".into(), 2)]),
    });
    agree(&FlatMap {
        a: 1,
        rest: BTreeMap::new(),
    });
    agree(&FlatNumbers {
        a: 1,
        rest: BTreeMap::from([(7, 2)]),
    });
    agree(&Hidden { a: 1, b: 0 });
    agree(&Hidden { a: 1, b: 1 });
}

#[test]
fn values() {
    agree(&None::<Option<u8>>);
    agree(&Some(None::<u8>));
    agree(&Some(Some(3_u8)));
    agree(&Some(()));
    agree(&vec![Some(()), None]);
    agree(&f64::INFINITY);
    agree(&f64::NEG_INFINITY);
    agree(&Some(f64::INFINITY));
    agree(&-0.0_f64);
    agree(&u128::MAX);
    agree(&i128::MIN);
    agree(&5_u128);
    agree(&serde_json::json!({ "a": [1, null, "b", 1.5, { "c": -1 }] }));
    agree(&serde_json::json!(null));
}

#[test]
fn keys() {
    agree(&BTreeMap::from([(1_u8, 2)]));
    agree(&BTreeMap::from([(-1_i64, 2)]));
    agree(&BTreeMap::from([(true, 2)]));
    agree(&BTreeMap::from([('a', 2)]));
    agree(&BTreeMap::from([("a".to_owned(), 2)]));
    agree(&BTreeMap::from([(Key::First, 2), (Key::Second, 3)]));
    agree(&BTreeMap::from([((1_u8, 2_u8), 2)]));
    agree(&BTreeMap::from([(vec![1_u8], 2)]));
    agree(&BTreeMap::from([(Some(1_u8), 2)]));
    agree(&BTreeMap::from([(None::<u8>, 2)]));
    agree(&BTreeMap::from([((), 2)]));
    agree(&HashMap::from([
        (1_u32, "a".to_owned()),
        (2, "b".into()),
        (3, "c".into()),
    ]));
}

types! {
    #[serde(untagged)] enum Wide { Small(u8), Big(u128), Negative(i128) }
    #[serde(untagged)] enum Same { A { x: u8 }, B { y: u8 } }
    #[serde(untagged)] enum Loose { Float(f32), Letter(char), Pair(u8, u8), Nothing }
    #[allow(dead_code)] enum SkippedVariant { #[serde(skip)] A, B, C }
    #[serde(tag = "kind")] enum TaggedKeys { A { by_id: BTreeMap<u32, u8> }, B { bytes: Vec<u8>, note: Option<u8> } }
    struct FlatEnum { a: u8, #[serde(flatten)] kind: Tagged }
    struct Twins { #[serde(default, skip_serializing_if = "Option::is_none")] first: Option<u8>, #[serde(default)] second: Option<u8> }
    #[serde(untagged)] enum Wrapped { One(Alone), Other(Defaulted), Last(Inner) }
    struct Optionals { a: Option<Unit>, b: Option<Option<u8>>, c: Option<Plainly> }
}

#[test]
fn unusual_types() {
    for value in [
        Wide::Small(3),
        Wide::Big(u128::MAX),
        Wide::Big(300),
        Wide::Negative(-3),
        Wide::Negative(i128::MIN),
    ] {
        agree(&value);
    }
    for value in [Same::A { x: 3 }, Same::B { y: 3 }] {
        agree(&value);
    }
    for value in [
        Loose::Float(0.1),
        Loose::Letter('ñ'),
        Loose::Pair(1, 2),
        Loose::Nothing,
    ] {
        agree(&value);
    }
    agree(&Twins {
        first: None,
        second: Some(3),
    });
    agree(&Wrapped::One(Alone { a: 1 }));
    agree(&Wrapped::Other(Defaulted { a: 1, b: 2 }));
    agree(&Wrapped::Last(Inner {
        x: 1,
        y: "a".into(),
    }));
    agree(&SkippedVariant::B);
    agree(&SkippedVariant::C);
    agree(&TaggedKeys::A {
        by_id: BTreeMap::from([(3, 4)]),
    });
    agree(&TaggedKeys::B {
        bytes: vec![1, 2],
        note: None,
    });
    agree(&FlatEnum {
        a: 1,
        kind: Tagged::Unit,
    });
    agree(&FlatEnum {
        a: 1,
        kind: Tagged::Named {
            x: 1,
            y: "b".into(),
        },
    });
    agree(&Some(Unit));
    agree(&Optionals {
        a: Some(Unit),
        b: None,
        c: None,
    });
    agree(&Optionals {
        a: None,
        b: Some(Some(1)),
        c: Some(Plainly::Unit),
    });
    agree(&Optionals {
        a: None,
        b: Some(None),
        c: Some(Plainly::One(1)),
    });
}

/// Says that it has one field less than it writes.
#[derive(Debug, PartialEq, Deserialize)]
struct WrongLength {
    a: u8,
    b: u8,
}

impl Serialize for WrongLength {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut fields = serializer.serialize_struct("WrongLength", 1)?;
        fields.serialize_field("a", &self.a)?;
        fields.serialize_field("b", &self.b)?;
        fields.end()
    }
}

/// A value that is written as `W` and read as `R`.
#[derive(Debug, PartialEq)]
struct Cast<W, R>(PhantomData<(W, R)>);

/// The number 3, in many types.
trait Three: Sized {
    fn three() -> Self;
}

impl<W: Three + Serialize, R> Serialize for Cast<W, R> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        W::three().serialize(serializer)
    }
}

impl<'de, W, R: Three + Deserialize<'de> + PartialEq> Deserialize<'de> for Cast<W, R> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let same = R::deserialize(deserializer)? == R::three();
        same.then_some(Self(PhantomData))
            .ok_or_else(|| serde::de::Error::custom("another value"))
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Couple {
    a: u8,
    b: u8,
}
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Single(u8);
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Alone {
    a: u8,
}
#[derive(Debug, PartialEq, Serialize, Deserialize)]
enum Choice {
    A,
    B(u8),
    #[serde(rename = "3")]
    C,
}
#[derive(Debug, PartialEq, Serialize, Deserialize)]
enum Content {
    A,
    #[serde(rename = "a")]
    B(u8),
    C,
}

macro_rules! three {
    ($($kind:ty: $value:expr;)*) => {
        $(impl Three for $kind {
            fn three() -> Self {
                $value
            }
        })*

        /// Those that are not the same.
        fn differences() -> Vec<String> {
            let mut found = Vec::new();
            $(differences_of::<$kind>(stringify!($kind), &mut found);)*
            found
        }

        fn differences_of<W: Three + Serialize + PartialEq>(
            written: &'static str,
            found: &mut Vec<String>,
        ) {
            $({
                let value = Cast::<W, $kind>(PhantomData);
                let report = check(&value);
                for (family, survives, formats) in real(&value) {
                    if report.problem(family).is_none() != survives {
                        found.push(format!("{written} as {}: {formats}", stringify!($kind)));
                    }
                }
            })*
        }
    };
}

three! {
    bool: true;
    u8: 3;
    i16: 3;
    u32: 3;
    i64: 3;
    u128: 3;
    f32: 3.0;
    f64: 3.0;
    char: '3';
    String: "3".into();
    ByteBuf: ByteBuf::from(*b"3");
    Vec<u8>: b"3".to_vec();
    (u8, u8): (3, 3);
    (u8,): (3,);
    Vec<String>: vec!["3".into()];
    (): ();
    Unit: Unit;
    Option<u8>: Some(3);
    Option<()>: None;
    Single: Single(3);
    Alone: Alone { a: 3 };
    Couple: Couple { a: 3, b: 3 };
    BTreeMap<String, u8>: BTreeMap::from([("a".into(), 3), ("b".into(), 3)]);
    BTreeMap<char, u8>: BTreeMap::from([('a', 3)]);
    Choice: Choice::C;
    Content: Content::B(3);
    serde_json::Value: serde_json::json!(3);
}

#[test]
fn written_as_one_type_and_read_as_another() {
    // In these ones, the two formats of the family do not write the same.
    let known = [
        "u128 as serde_json::Value",
        "ByteBuf as Choice",
        "Unit as ()",
        "Unit as Option<()>",
    ];
    let found = differences();
    let names: Vec<_> = found
        .iter()
        .map(|found| found.split(": [").next().unwrap())
        .collect();
    assert_eq!(names, known, "{found:#?}");
}

#[test]
fn wrong_length() {
    agree(&WrongLength { a: 1, b: 2 });
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Rich {
    Unit,
    Number(i64),
    Float(f64),
    Single(f32),
    Letter(char),
    Text(String),
    Maybe(Option<Box<Rich>>),
    Twice(Option<Option<u8>>),
    List(Vec<Rich>),
    Map(BTreeMap<String, Rich>),
    ById(BTreeMap<i16, Rich>),
    Pair(u8, Box<Rich>),
    Named {
        a: Box<Rich>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        b: Option<u8>,
        c: Box<Rich>,
    },
}

fn rich() -> impl Strategy<Value = Rich> {
    let leaf = prop_oneof![
        Just(Rich::Unit),
        any::<i64>().prop_map(Rich::Number),
        (num::f64::NORMAL | num::f64::ZERO | num::f64::INFINITE).prop_map(Rich::Float),
        (num::f32::NORMAL | num::f32::ZERO | num::f32::INFINITE).prop_map(Rich::Single),
        any::<char>().prop_map(Rich::Letter),
        any::<String>().prop_map(Rich::Text),
        any::<Option<Option<u8>>>().prop_map(Rich::Twice),
    ];
    leaf.prop_recursive(4, 24, 4, |inner| {
        let boxed = || inner.clone().prop_map(Box::new);
        prop_oneof![
            proptest::option::of(boxed()).prop_map(Rich::Maybe),
            proptest::collection::vec(inner.clone(), 0..4).prop_map(Rich::List),
            proptest::collection::btree_map(any::<String>(), inner.clone(), 0..4)
                .prop_map(Rich::Map),
            proptest::collection::btree_map(any::<i16>(), inner.clone(), 0..4).prop_map(Rich::ById),
            (any::<u8>(), boxed()).prop_map(|(a, b)| Rich::Pair(a, b)),
            (boxed(), any::<Option<u8>>(), boxed()).prop_map(|(a, b, c)| Rich::Named { a, b, c }),
        ]
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3000))]

    #[test]
    fn random_values(value in rich()) {
        agree(&value);
    }
}
