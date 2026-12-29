//! What the reports say.

#![allow(missing_docs)]

use roundtrip::{Family, Reason, check, check_by};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Event {
    id: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Log {
    events: Vec<Event>,
    ratio: Option<f64>,
}

fn event(note: Option<&str>) -> Event {
    Event {
        id: 1,
        note: note.map(Into::into),
        size: 2,
    }
}

fn path(report: &roundtrip::Report, family: Family) -> &str {
    report.problem(family).map_or("ok", |problem| &problem.path)
}

#[test]
fn says_which_field_was_skipped() {
    let log = Log {
        events: vec![event(Some("a")), event(None)],
        ratio: None,
    };
    let report = check(&log);
    assert_eq!(path(&report, Family::Text), "ok");
    assert_eq!(path(&report, Family::Named), "ok");
    for family in [Family::Compact, Family::Positional] {
        let problem = report.problem(family).unwrap();
        assert_eq!(
            (problem.path.as_str(), &problem.reason),
            ("events[1].note", &Reason::Skipped)
        );
    }
    report.assert_in(&[Family::Text, Family::Named]);
    assert_eq!(
        report.to_string(),
        "JSON: ok\n\
         CBOR, MessagePack with names: ok\n\
         MessagePack: events[1].note was not written, so what comes next is read in its place \
         (because of `skip_serializing_if`)\n\
         bincode, postcard: events[1].note was not written, so what comes next is read in its \
         place (because of `skip_serializing_if`)\n"
    );
}

#[test]
fn says_which_field_was_skipped_when_the_next_ones_can_be_read() {
    #[derive(PartialEq, Serialize, Deserialize)]
    struct Twins {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        first: Option<u8>,
        #[serde(default)]
        second: Option<u8>,
    }
    let report = check(&Twins {
        first: None,
        second: Some(3),
    });
    for family in [Family::Compact, Family::Positional] {
        assert_eq!(path(&report, family), "first");
        assert_eq!(report.problem(family).unwrap().reason, Reason::Skipped);
    }
}

#[test]
fn says_what_changes() {
    let log = Log {
        events: vec![],
        ratio: Some(f64::NAN),
    };
    let report = check(&log);
    let problem = report.problem(Family::Text).unwrap();
    assert_eq!(
        problem.to_string(),
        "ratio was Some(NaN), and is read as None"
    );
    // It is not equal to itself, but it is what was written.
    report.assert_in(&[Family::Named, Family::Compact, Family::Positional]);
    let report = check(&f64::NAN);
    let problem = report.problem(Family::Text).unwrap();
    assert_eq!(
        problem.to_string(),
        "the value cannot be read: NaN is written as nothing"
    );
}

#[test]
fn says_what_the_format_cannot_do() {
    #[derive(PartialEq, Serialize, Deserialize)]
    struct Flat {
        id: u8,
        #[serde(flatten)]
        rest: BTreeMap<String, u8>,
    }
    #[derive(PartialEq, Serialize, Deserialize)]
    #[serde(untagged)]
    enum Either {
        Number(u8),
    }
    #[derive(PartialEq, Serialize, Deserialize)]
    struct Holder {
        either: Either,
        by_pair: BTreeMap<(u8, u8), u8>,
    }
    let reason =
        |report: &roundtrip::Report, family| report.problem(family).unwrap().reason.clone();
    let report = check(&Flat {
        id: 1,
        rest: BTreeMap::new(),
    });
    assert_eq!(reason(&report, Family::Positional), Reason::UnknownLength);
    let report = check(&Holder {
        either: Either::Number(1),
        by_pair: BTreeMap::from([((1, 2), 3)]),
    });
    assert_eq!(reason(&report, Family::Text), Reason::Key);
    assert_eq!(path(&report, Family::Text), "by_pair[a tuple of 2]");
    assert_eq!(reason(&report, Family::Positional), Reason::NeedsTypes);
    assert_eq!(path(&report, Family::Positional), "either");
}

#[test]
fn says_that_it_is_another_variant() {
    #[derive(PartialEq, Serialize, Deserialize)]
    struct Circle {
        radius: u8,
    }
    #[derive(PartialEq, Serialize, Deserialize)]
    struct Square {
        side: u8,
    }
    #[derive(PartialEq, Serialize, Deserialize)]
    #[serde(untagged)]
    enum Shape {
        Circle(Circle),
        Square(Square),
    }
    let report = check(&Shape::Square(Square { side: 3 }));
    report.assert_in(&[Family::Text, Family::Named]);
    assert_eq!(
        report.problem(Family::Compact).unwrap().to_string(),
        "the value was a structure with side, and is read as a structure with radius"
    );
    check(&Shape::Circle(Circle { radius: 3 })).assert_in(&[Family::Compact]);
}

#[test]
fn finds_what_is_never_written() {
    #[derive(PartialEq, Serialize, Deserialize)]
    struct Cached {
        ids: HashSet<u32>,
        names: HashMap<u32, String>,
        #[serde(skip)]
        total: u8,
    }
    // The sets and maps change their order, but that is not the problem.
    let ids: HashSet<_> = (0..100).collect();
    let names = ids.iter().map(|id| (*id, id.to_string())).collect();
    let report = check(&Cached {
        ids,
        names,
        total: 1,
    });
    for family in Family::ALL {
        assert_eq!(
            report.problem(family).unwrap().reason,
            Reason::Hidden,
            "{report}"
        );
    }
}

#[test]
fn compares_in_another_way() {
    #[derive(Serialize, Deserialize)]
    struct Untouched {
        id: u8,
        #[serde(skip)]
        cache: u8,
    }
    check_by(&Untouched { id: 1, cache: 3 }, |a, b| a.id == b.id).assert();
    let report = check_by(&Untouched { id: 1, cache: 3 }, |a, b| a.cache == b.cache);
    assert_eq!(report.problem(Family::Text).unwrap().reason, Reason::Hidden);
}

#[test]
#[should_panic(expected = "events[0].note was not written")]
fn panics_with_the_report() {
    check(&Log {
        events: vec![event(None)],
        ratio: None,
    })
    .assert();
}
