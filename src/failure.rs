//! What goes wrong, and where.

use crate::node::Node;
use std::fmt;

/// Why a value does not survive.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reason {
    /// The type refused to be written, with this message.
    Write(String),
    /// It is the key of a map, but it is not a text or a number.
    Key,
    /// It does not say how many elements it has before it writes them. `flatten` does this.
    UnknownLength,
    /// It asked the format what comes next, and this family does not know. It is what
    /// `flatten`, `untagged` and `tag` do, and types that can hold anything.
    NeedsTypes,
    /// It was not written, so what comes next is read in its place. It is what
    /// `skip_serializing_if` does.
    Skipped,
    /// The type could not be read, with this message.
    Read(String),
    /// It was read, but it is not the same.
    Changed {
        /// What was written.
        written: String,
        /// What would be written after reading it.
        read: String,
    },
    /// It was read, and it would be written the same, but it is not equal. It can be a field
    /// with `skip`.
    Hidden,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Write(message) => write!(f, "cannot be written: {message}"),
            Self::Key => f.write_str("a key has to be a text or a number"),
            Self::UnknownLength => {
                f.write_str("does not say its length before it is written (`flatten` does this)")
            }
            Self::NeedsTypes => f.write_str(
                "needs a format that says what comes next (because of `flatten`, `untagged`, \
                 `tag` or a type that can hold anything)",
            ),
            Self::Skipped => f.write_str(
                "was not written, so what comes next is read in its place (because of \
                 `skip_serializing_if`)",
            ),
            Self::Read(message) => write!(f, "cannot be read: {message}"),
            Self::Changed { written, read } => write!(f, "was {written}, and is read as {read}"),
            Self::Hidden => f.write_str(
                "is not equal after reading it, although it would be written the same (is there \
                 a field with `skip`?)",
            ),
        }
    }
}

/// A step from a value to one of those inside.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Step {
    Field(String),
    Index(usize),
    Key(String),
    Variant(String),
}

impl Step {
    pub(crate) fn key(key: &Node) -> Self {
        Self::Key(key.to_string())
    }
}

/// The error of the serializer and the deserializers.
#[derive(Debug, Clone)]
pub(crate) struct Failure {
    pub(crate) reason: Reason,
    /// From the inside to the outside.
    steps: Vec<Step>,
}

impl Failure {
    pub(crate) fn inside(mut self, step: Step) -> Self {
        self.steps.push(step);
        self
    }

    pub(crate) fn path(&self) -> String {
        let mut path = String::new();
        for step in self.steps.iter().rev() {
            match step {
                Step::Field(name) if path.is_empty() => path.push_str(name),
                Step::Field(name) => path.extend([".", name]),
                Step::Index(index) => path.extend(["[", &index.to_string(), "]"]),
                Step::Key(key) => path.extend(["[", key, "]"]),
                Step::Variant(name) => path.extend(["::", name]),
            }
        }
        path
    }
}

impl From<Reason> for Failure {
    fn from(reason: Reason) -> Self {
        Self {
            reason,
            steps: Vec::new(),
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.path(), self.reason)
    }
}

impl std::error::Error for Failure {}

impl serde::ser::Error for Failure {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Reason::Write(message.to_string()).into()
    }
}

impl serde::de::Error for Failure {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Reason::Read(message.to_string()).into()
    }
}
