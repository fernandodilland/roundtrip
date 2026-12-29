//! What a type writes, with its exact types.

use crate::Family;
use crate::failure::{Failure, Reason, Step};
use serde::ser::{self, Serialize};

/// One value of the data model of serde: <https://serde.rs/data-model.html>.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    Bool(bool),
    /// With its number of bits.
    Signed(u8, i128),
    /// With its number of bits.
    Unsigned(u8, u128),
    F32(f32),
    F64(f64),
    Char(char),
    Str(String),
    Bytes(Vec<u8>),
    Unit,
    UnitStruct,
    None,
    Some(Box<Node>),
    /// A structure with one value without a name.
    Newtype(Box<Node>),
    List(Vec<Node>),
    /// A list whose length is part of the type.
    Tuple(Vec<Node>),
    Map(Vec<(Node, Node)>),
    Struct(Vec<Field>),
    /// The content is `Unit`, `Newtype`, `Tuple` or `Struct`.
    Variant(u32, &'static str, Box<Node>),
}

/// A field of a structure: its name, and `None` if it chose not to write it.
pub(crate) type Field = (&'static str, Option<Node>);

impl Node {
    /// What a value writes in a format of this family, or why it cannot be written.
    pub(crate) fn write<T: Serialize + ?Sized>(value: &T, family: Family) -> Result<Self, Failure> {
        value.serialize(Writer { family })
    }

    /// If it has a number that is not equal to itself.
    pub(crate) fn has_nan(&self) -> bool {
        match self {
            Self::F32(number) => number.is_nan(),
            Self::F64(number) => number.is_nan(),
            Self::Some(node) | Self::Newtype(node) | Self::Variant(_, _, node) => node.has_nan(),
            Self::List(nodes) | Self::Tuple(nodes) => nodes.iter().any(Self::has_nan),
            Self::Map(entries) => entries
                .iter()
                .any(|(key, value)| key.has_nan() || value.has_nan()),
            Self::Struct(fields) => fields
                .iter()
                .any(|(_, value)| value.as_ref().is_some_and(Self::has_nan)),
            _ => false,
        }
    }
}

#[derive(Clone, Copy)]
struct Writer {
    family: Family,
}

impl Writer {
    /// Nearly all the formats write first how many elements there are.
    fn check_length(self, kind: &Kind, written: usize) -> Result<(), Failure> {
        let said = match (self.family, kind) {
            (Family::Positional, Kind::List(None)) => return Err(Reason::UnknownLength.into()),
            // Without types, that of a tuple is not written, because the type says it.
            (Family::Text, _)
            | (Family::Positional, Kind::Tuple(_) | Kind::Variant(..))
            | (_, Kind::List(None)) => return Ok(()),
            (_, Kind::List(Some(said)) | Kind::Tuple(said) | Kind::Variant(said, ..)) => *said,
        };
        if said == written {
            return Ok(());
        }
        let message = format!("it says that it has {said} elements, but it writes {written}");
        Err(Reason::Write(message).into())
    }
}

macro_rules! numbers {
    ($($method:ident $number:ty: $node:ident $bits:literal;)*) => {$(
        fn $method(self, number: $number) -> Result<Node, Failure> {
            Ok(Node::$node($bits, number.into()))
        }
    )*};
}

impl ser::Serializer for Writer {
    type Ok = Node;
    type Error = Failure;
    type SerializeSeq = Items;
    type SerializeTuple = Items;
    type SerializeTupleStruct = Items;
    type SerializeTupleVariant = Items;
    type SerializeMap = Pairs;
    type SerializeStruct = Members;
    type SerializeStructVariant = Members;

    numbers! {
        serialize_i8 i8: Signed 8;
        serialize_i16 i16: Signed 16;
        serialize_i32 i32: Signed 32;
        serialize_i64 i64: Signed 64;
        serialize_i128 i128: Signed 128;
        serialize_u8 u8: Unsigned 8;
        serialize_u16 u16: Unsigned 16;
        serialize_u32 u32: Unsigned 32;
        serialize_u64 u64: Unsigned 64;
        serialize_u128 u128: Unsigned 128;
    }

    fn serialize_bool(self, value: bool) -> Result<Node, Failure> {
        Ok(Node::Bool(value))
    }

    fn serialize_f32(self, value: f32) -> Result<Node, Failure> {
        Ok(Node::F32(value))
    }

    fn serialize_f64(self, value: f64) -> Result<Node, Failure> {
        Ok(Node::F64(value))
    }

    fn serialize_char(self, value: char) -> Result<Node, Failure> {
        Ok(Node::Char(value))
    }

    fn serialize_str(self, value: &str) -> Result<Node, Failure> {
        Ok(Node::Str(value.into()))
    }

    fn serialize_bytes(self, value: &[u8]) -> Result<Node, Failure> {
        Ok(Node::Bytes(value.into()))
    }

    fn serialize_none(self) -> Result<Node, Failure> {
        Ok(Node::None)
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<Node, Failure> {
        Ok(Node::Some(Box::new(value.serialize(self)?)))
    }

    fn serialize_unit(self) -> Result<Node, Failure> {
        Ok(Node::Unit)
    }

    fn serialize_unit_struct(self, _: &'static str) -> Result<Node, Failure> {
        Ok(Node::UnitStruct)
    }

    fn serialize_unit_variant(
        self,
        _: &'static str,
        index: u32,
        name: &'static str,
    ) -> Result<Node, Failure> {
        Ok(Node::Variant(index, name, Box::new(Node::Unit)))
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<Node, Failure> {
        Ok(Node::Newtype(Box::new(value.serialize(self)?)))
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        index: u32,
        name: &'static str,
        value: &T,
    ) -> Result<Node, Failure> {
        let value = value
            .serialize(self)
            .map_err(|failure| failure.inside(Step::Variant(name.into())))?;
        Ok(Node::Variant(
            index,
            name,
            Box::new(Node::Newtype(Box::new(value))),
        ))
    }

    fn serialize_seq(self, length: Option<usize>) -> Result<Items, Failure> {
        Ok(Items {
            writer: self,
            kind: Kind::List(length),
            nodes: Vec::new(),
        })
    }

    fn serialize_tuple(self, length: usize) -> Result<Items, Failure> {
        Ok(Items {
            writer: self,
            kind: Kind::Tuple(length),
            nodes: Vec::new(),
        })
    }

    fn serialize_tuple_struct(self, _: &'static str, length: usize) -> Result<Items, Failure> {
        self.serialize_tuple(length)
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        index: u32,
        name: &'static str,
        length: usize,
    ) -> Result<Items, Failure> {
        Ok(Items {
            writer: self,
            kind: Kind::Variant(length, index, name),
            nodes: Vec::new(),
        })
    }

    fn serialize_map(self, length: Option<usize>) -> Result<Pairs, Failure> {
        Ok(Pairs {
            writer: self,
            kind: Kind::List(length),
            key: None,
            entries: Vec::new(),
        })
    }

    fn serialize_struct(self, _: &'static str, length: usize) -> Result<Members, Failure> {
        Ok(Members {
            writer: self,
            kind: Kind::Tuple(length),
            fields: Vec::new(),
        })
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        index: u32,
        name: &'static str,
        length: usize,
    ) -> Result<Members, Failure> {
        Ok(Members {
            writer: self,
            kind: Kind::Variant(length, index, name),
            fields: Vec::new(),
        })
    }

    fn is_human_readable(&self) -> bool {
        self.family == Family::Text
    }
}

struct Items {
    writer: Writer,
    kind: Kind,
    nodes: Vec<Node>,
}

/// With the length that it says to have before writing it.
enum Kind {
    /// It may not know it.
    List(Option<usize>),
    Tuple(usize),
    /// With its index and its name.
    Variant(usize, u32, &'static str),
}

impl Kind {
    /// The whole node, if this is the content.
    fn wrap(self, node: Node) -> Node {
        match self {
            Self::Variant(_, index, name) => Node::Variant(index, name, Box::new(node)),
            _ => node,
        }
    }
}

impl Items {
    fn add<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Failure> {
        let step = Step::Index(self.nodes.len());
        self.nodes.push(
            value
                .serialize(self.writer)
                .map_err(|failure| failure.inside(step))?,
        );
        Ok(())
    }

    fn node(self) -> Result<Node, Failure> {
        self.writer.check_length(&self.kind, self.nodes.len())?;
        Ok(match self.kind {
            Kind::List(_) => Node::List(self.nodes),
            kind => kind.wrap(Node::Tuple(self.nodes)),
        })
    }
}

macro_rules! items {
    ($($name:ident $method:ident;)*) => {$(
        impl ser::$name for Items {
            type Ok = Node;
            type Error = Failure;

            fn $method<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Failure> {
                self.add(value)
            }

            fn end(self) -> Result<Node, Failure> {
                self.node()
            }
        }
    )*};
}

items! {
    SerializeSeq serialize_element;
    SerializeTuple serialize_element;
    SerializeTupleStruct serialize_field;
    SerializeTupleVariant serialize_field;
}

struct Pairs {
    writer: Writer,
    kind: Kind,
    key: Option<Node>,
    entries: Vec<(Node, Node)>,
}

impl ser::SerializeMap for Pairs {
    type Ok = Node;
    type Error = Failure;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Failure> {
        let key = key.serialize(self.writer)?;
        if self.writer.family == Family::Text && key.as_key().is_none() {
            return Err(Failure::from(Reason::Key).inside(Step::key(&key)));
        }
        self.key = Some(key);
        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Failure> {
        let missing = || Failure::from(Reason::Write("it writes a value without its key".into()));
        let key = self.key.take().ok_or_else(missing)?;
        match value.serialize(self.writer) {
            Ok(value) => self.entries.push((key, value)),
            Err(failure) => return Err(failure.inside(Step::key(&key))),
        }
        Ok(())
    }

    fn end(self) -> Result<Node, Failure> {
        self.writer.check_length(&self.kind, self.entries.len())?;
        Ok(Node::Map(self.entries))
    }
}

struct Members {
    writer: Writer,
    kind: Kind,
    fields: Vec<Field>,
}

impl Members {
    fn add<T: Serialize + ?Sized>(&mut self, name: &'static str, value: &T) -> Result<(), Failure> {
        let value = value
            .serialize(self.writer)
            .map_err(|failure| failure.inside(Step::Field(name.into())))?;
        self.fields.push((name, Some(value)));
        Ok(())
    }

    fn node(self) -> Result<Node, Failure> {
        let written = self
            .fields
            .iter()
            .filter(|(_, value)| value.is_some())
            .count();
        self.writer.check_length(&self.kind, written)?;
        Ok(self.kind.wrap(Node::Struct(self.fields)))
    }
}

macro_rules! members {
    ($($name:ident)*) => {$(
        impl ser::$name for Members {
            type Ok = Node;
            type Error = Failure;

            fn serialize_field<T: Serialize + ?Sized>(&mut self, name: &'static str, value: &T) -> Result<(), Failure> {
                self.add(name, value)
            }

            fn skip_field(&mut self, name: &'static str) -> Result<(), Failure> {
                self.fields.push((name, None));
                Ok(())
            }

            fn end(self) -> Result<Node, Failure> {
                self.node()
            }
        }
    )*};
}

members! { SerializeStruct SerializeStructVariant }
