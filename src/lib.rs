//! Tests that a serde type survives being written and read, in formats that are very different.
//!
//! A type can work for years in JSON, and then someone stores it with bincode, postcard or
//! `MessagePack`. Attributes that JSON accepts, such as `skip_serializing_if`, `flatten`,
//! `untagged` or `tag`, make it fail there, or be read wrong without any error. This says in
//! which formats it happens, in which field and why, without having to install any of them.
//!
//! ```
//! use roundtrip::{Family, check};
//! use serde::{Deserialize, Serialize};
//!
//! #[derive(PartialEq, Serialize, Deserialize)]
//! struct Event {
//!     id: u32,
//!     #[serde(default, skip_serializing_if = "Option::is_none")]
//!     note: Option<String>,
//!     size: u64,
//! }
//!
//! let report = check(&Event { id: 7, note: None, size: 120 });
//!
//! assert!(report.problem(Family::Text).is_none());
//! assert_eq!(report.problem(Family::Positional).unwrap().path, "note");
//! ```
//!
//! In a test, [`Report::assert`] fails if there is a problem in any family, and
//! [`Report::assert_in`] only looks at the ones that you use.
//!
//! # What it can and cannot see
//!
//! - It tests a value, not a type. A field with `skip_serializing_if` only fails if the value
//!   makes it be skipped, so test one value with everything and another one with nothing.
//! - It knows how the formats of a [`Family`] are, not the limits of each one, such as how many
//!   levels can be inside others. TOML, YAML and CSV have more rules, and are not here.
//! - `serde_json` can change the last digit of an `f64`, unless its feature `float_roundtrip` is
//!   on. This does not say so.
//! - A type that is written as one type and read as another is only fine if it is in all the
//!   formats of the family. An `u8` that is read as `u32` can work in postcard, but not in
//!   bincode.
//! - It does not say if a new version of a type can read what the old one wrote.
//!
//! It uses the [data model of serde](https://serde.rs/data-model.html).

mod compare;
mod failure;
mod node;
mod reader;

use failure::Failure;
pub use failure::Reason;
use node::Node;
use reader::Reader;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt;

/// The formats that behave in the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Family {
    /// JSON. The fields have names, all the keys are texts, and nothing, `None` and `NaN` are
    /// the same.
    Text,
    /// CBOR, and `MessagePack` with names. As before, but in binary: any key is possible, and
    /// bytes and `NaN` too.
    Named,
    /// `MessagePack` as `rmp-serde` writes it by default. The fields have no names, but each
    /// value says its type.
    Compact,
    /// Bincode and postcard. There are neither names nor types: the bytes only make sense if
    /// what is read is exactly what was written.
    Positional,
}

impl Family {
    /// All the families.
    pub const ALL: [Self; 4] = [Self::Text, Self::Named, Self::Compact, Self::Positional];
}

/// Writes a value and reads it as each family of formats would.
///
/// `NaN` is not equal to itself, so a value that has it is compared by what it writes.
///
/// ```
/// let report = roundtrip::check(&Some(None::<u8>));
///
/// // JSON has only one way to write nothing.
/// assert_eq!(report.to_string().lines().next().unwrap(), "JSON: the value was Some(None), and is read as None");
/// ```
pub fn check<T: Serialize + DeserializeOwned + PartialEq>(value: &T) -> Report {
    check_by(value, T::eq)
}

/// The same as [`check`], with another way to know if two values are the same.
pub fn check_by<T: Serialize + DeserializeOwned>(
    value: &T,
    same: impl Fn(&T, &T) -> bool,
) -> Report {
    let result = |family| {
        survives(value, &same, family).map_err(|failure| Problem {
            path: failure.path(),
            reason: failure.reason,
        })
    };
    Report {
        results: Family::ALL.map(|family| (family, result(family))),
    }
}

fn survives<T: Serialize + DeserializeOwned>(
    value: &T,
    same: impl Fn(&T, &T) -> bool,
    family: Family,
) -> Result<(), Failure> {
    let written = Node::write(value, family)?;
    let read = T::deserialize(Reader {
        node: &written,
        family,
    })?;
    if same(value, &read) {
        return Ok(());
    }
    let by_position = matches!(family, Family::Compact | Family::Positional);
    match written.difference(&Node::write(&read, family)?, by_position) {
        Some(failure) => Err(failure),
        // Then it is what makes them different.
        None if written.has_nan() => Ok(()),
        None => Err(Reason::Hidden.into()),
    }
}

/// What does not survive, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Problem {
    /// Where it is, such as `items[3].note`. It is empty for the value itself.
    pub path: String,
    /// Why.
    pub reason: Reason,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = if self.path.is_empty() {
            "the value"
        } else {
            &self.path
        };
        write!(f, "{path} {}", self.reason)
    }
}

/// What happens with a value in each family of formats.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct Report {
    results: [(Family, Result<(), Problem>); 4],
}

impl Report {
    /// The problem in a family, if there is one.
    #[must_use]
    pub fn problem(&self, family: Family) -> Option<&Problem> {
        let result = self.results.iter().find(|(other, _)| *other == family)?;
        result.1.as_ref().err()
    }

    /// Fails a test if there is a problem in any family.
    ///
    /// # Panics
    ///
    /// If there is, with the whole report.
    #[track_caller]
    pub fn assert(&self) {
        self.assert_in(&Family::ALL);
    }

    /// Fails a test if there is a problem in any of these families.
    ///
    /// # Panics
    ///
    /// If there is, with the whole report.
    #[track_caller]
    pub fn assert_in(&self, families: &[Family]) {
        assert!(
            families
                .iter()
                .all(|family| self.problem(*family).is_none()),
            "\n{self}"
        );
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (family, result) in &self.results {
            let formats = match family {
                Family::Text => "JSON",
                Family::Named => "CBOR, MessagePack with names",
                Family::Compact => "MessagePack",
                Family::Positional => "bincode, postcard",
            };
            match result {
                Ok(()) => writeln!(f, "{formats}: ok")?,
                Err(problem) => writeln!(f, "{formats}: {problem}")?,
            }
        }
        Ok(())
    }
}
