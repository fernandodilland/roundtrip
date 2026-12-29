//! Finds the first difference between what was written and what was read.

use crate::failure::{Failure, Reason, Step};
use crate::node::{Field, Node};
use std::collections::HashMap;
use std::fmt;

impl Node {
    /// The text of a key, if it can be one.
    pub(crate) fn as_key(&self) -> Option<String> {
        match self {
            Self::Bool(value) => Some(value.to_string()),
            Self::Signed(_, number) => Some(number.to_string()),
            Self::Unsigned(_, number) => Some(number.to_string()),
            Self::F32(number) => number.is_finite().then(|| number.to_string()),
            Self::F64(number) => number.is_finite().then(|| number.to_string()),
            Self::Char(value) => Some(value.to_string()),
            Self::Str(value) => Some(value.clone()),
            Self::Some(node) | Self::Newtype(node) => node.as_key(),
            Self::Variant(_, name, content) if **content == Self::Unit => Some((*name).into()),
            _ => None,
        }
    }

    /// The first difference. `by_position` is for the families that do not write the names of
    /// the fields.
    #[allow(clippy::float_cmp)] // A number has to come back exactly the same.
    pub(crate) fn difference(&self, read: &Self, by_position: bool) -> Option<Failure> {
        let changed =
            |written: String, read: String| Some(Reason::Changed { written, read }.into());
        match (self, read) {
            (Self::F32(a), Self::F32(b)) if a == b || a.is_nan() && b.is_nan() => None,
            (Self::F64(a), Self::F64(b)) if a == b || a.is_nan() && b.is_nan() => None,
            (Self::Some(a), Self::Some(b)) | (Self::Newtype(a), Self::Newtype(b)) => {
                a.difference(b, by_position)
            }
            (Self::List(a), Self::List(b)) if a.len() == b.len() && sorted(a) == sorted(b) => None,
            (Self::List(a), Self::List(b)) | (Self::Tuple(a), Self::Tuple(b)) => {
                let inside = |(index, (a, b)): (usize, (&Self, &Self))| {
                    Some(a.difference(b, by_position)?.inside(Step::Index(index)))
                };
                let lengths = || {
                    let length = |nodes: &[Self]| format!("a list of {}", nodes.len());
                    if a.len() == b.len() {
                        None
                    } else {
                        changed(length(a), length(b))
                    }
                };
                a.iter()
                    .zip(b)
                    .enumerate()
                    .find_map(inside)
                    .or_else(lengths)
            }
            (Self::Map(a), Self::Map(b)) => {
                // The order of a map can change.
                let read: HashMap<_, _> = b
                    .iter()
                    .map(|(key, value)| (format!("{key:?}"), value))
                    .collect();
                a.iter()
                    .find_map(|(key, value)| {
                        let failure = match read.get(&format!("{key:?}")) {
                            Some(read) => value.difference(read, by_position),
                            None => changed(value.to_string(), "nothing".into()),
                        };
                        Some(failure?.inside(Step::key(key)))
                    })
                    .or_else(|| {
                        if a.len() == b.len() {
                            None
                        } else {
                            changed(self.to_string(), format!("a map of {}", b.len()))
                        }
                    })
            }
            (Self::Struct(a), Self::Struct(b)) => fields_difference(a, b, by_position),
            (Self::Variant(a, name, one), Self::Variant(b, _, other)) if a == b => Some(
                one.difference(other, by_position)?
                    .inside(Step::Variant(name.to_string())),
            ),
            _ if self == read => None,
            _ => changed(self.to_string(), read.to_string()),
        }
    }
}

/// To compare a set, whose order can change.
fn sorted(nodes: &[Node]) -> Vec<String> {
    let mut texts: Vec<_> = nodes.iter().map(|node| format!("{node:?}")).collect();
    texts.sort_unstable();
    texts
}

fn fields_difference(a: &[Field], b: &[Field], by_position: bool) -> Option<Failure> {
    let names = |fields: &[Field]| {
        let names: Vec<_> = fields.iter().map(|(name, _)| *name).collect();
        format!("a structure with {}", names.join(", "))
    };
    if names(a) != names(b) {
        return Some(
            Reason::Changed {
                written: names(a),
                read: names(b),
            }
            .into(),
        );
    }
    let show = |node: &Option<Node>| node.as_ref().map_or("nothing".into(), Node::to_string);
    let differs = |(place, (a, b)): (usize, (&Field, &Field))| {
        let failure = match (&a.1, &b.1) {
            (Some(a), Some(b)) => a.difference(b, by_position)?,
            (None, None) => return None,
            (a, b) => Reason::Changed {
                written: show(a),
                read: show(b),
            }
            .into(),
        };
        Some((place, failure.inside(Step::Field(a.0.into()))))
    };
    let (place, failure) = a.iter().zip(b).enumerate().find_map(differs)?;
    match a.iter().position(|(_, node)| node.is_none()) {
        Some(skipped) if by_position && skipped <= place => {
            Some(Failure::from(Reason::Skipped).inside(Step::Field(a[skipped].0.into())))
        }
        _ => Some(failure),
    }
}

/// A short description, for the messages.
impl fmt::Display for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool(value) => write!(f, "{value}"),
            Self::Signed(_, number) => write!(f, "{number}"),
            Self::Unsigned(_, number) => write!(f, "{number}"),
            Self::F32(number) => write!(f, "{number:?}"),
            Self::F64(number) => write!(f, "{number:?}"),
            Self::Char(value) => write!(f, "{value:?}"),
            Self::Str(value) if value.chars().count() > 30 => {
                write!(f, "{:?}…", value.chars().take(30).collect::<String>())
            }
            Self::Str(value) => write!(f, "{value:?}"),
            Self::Bytes(bytes) => write!(f, "{} bytes", bytes.len()),
            Self::Unit | Self::UnitStruct => f.write_str("()"),
            Self::None => f.write_str("None"),
            Self::Some(node) => write!(f, "Some({node})"),
            Self::Newtype(node) => node.fmt(f),
            Self::List(nodes) => write!(f, "a list of {}", nodes.len()),
            Self::Tuple(nodes) => write!(f, "a tuple of {}", nodes.len()),
            Self::Map(entries) => write!(f, "a map of {}", entries.len()),
            Self::Struct(_) => f.write_str("a structure"),
            Self::Variant(_, name, _) => f.write_str(name),
        }
    }
}
