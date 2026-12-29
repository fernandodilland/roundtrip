//! Gives a recorded value back, as a format of each family would.

use crate::Family;
use crate::failure::{Failure, Reason, Step};
use crate::node::{Field, Node};
use serde::de::value::{SeqDeserializer, StringDeserializer, U32Deserializer};
use serde::de::{self, Deserialize, DeserializeSeed, Error as _, IntoDeserializer, Visitor};
use serde::forward_to_deserialize_any;

#[derive(Clone, Copy)]
pub(crate) struct Reader<'a> {
    pub(crate) node: &'a Node,
    pub(crate) family: Family,
}

impl<'a> Reader<'a> {
    /// The same reader, for a value inside this one.
    fn at(self, node: &'a Node) -> Self {
        Self { node, ..self }
    }

    /// Without what the family does not write.
    fn inner(self) -> Self {
        match self.node {
            Node::Newtype(node) => self.at(node).inner(),
            Node::Some(node) if !self.by_position() => self.at(node).inner(),
            _ => match self.only() {
                Some(node) if self.by_position() => self.at(node).inner(),
                _ => self,
            },
        }
    }

    fn by_position(self) -> bool {
        self.family == Family::Positional
    }

    /// If a format with types would write it in the same way as nothing.
    fn is_null(self) -> bool {
        match self.node {
            Node::None | Node::Unit => true,
            // It is an empty list there.
            Node::UnitStruct => self.family != Family::Compact,
            Node::Some(node) | Node::Newtype(node) => self.at(node).is_null(),
            Node::F32(number) => self.family == Family::Text && !number.is_finite(),
            Node::F64(number) => self.family == Family::Text && !number.is_finite(),
            _ => false,
        }
    }

    /// Without types, it would read some other thing.
    fn mismatch<T>(self, expected: &str) -> Result<T, Failure> {
        let message = format!("it expects {expected}, but {} was written", self.node);
        Err(Reason::Read(message).into())
    }

    /// What is inside of a tuple or a structure of one, which without types is the same.
    fn only(self) -> Option<&'a Node> {
        match self.node {
            Node::Tuple(nodes) if nodes.len() == 1 => nodes.first(),
            Node::Struct(fields) if fields.len() == 1 => fields[0].1.as_ref(),
            _ => None,
        }
    }

    /// What it is in CBOR, that only reads what the type asks for.
    fn kind(self) -> &'static str {
        match self.inner().node {
            _ if self.is_null() => "nothing",
            Node::Bool(_) => "a bool",
            // MessagePack writes them as bytes.
            Node::Signed(128, _) | Node::Unsigned(128, _) => "an integer of 128 bits",
            Node::Signed(..) | Node::Unsigned(..) => "an integer",
            Node::F32(_) | Node::F64(_) => "a float",
            Node::Char(_) | Node::Str(_) => "a text",
            Node::Variant(_, _, content) if **content == Node::Unit => "a text",
            Node::Bytes(_) => "bytes",
            Node::List(_) | Node::Tuple(_) => "a list",
            _ => "a map",
        }
    }

    /// The type asked for one of these kinds, in a family that says what comes next.
    fn one_of<V: Visitor<'a>>(self, kinds: &[&str], visitor: V) -> Result<V::Value, Failure> {
        if self.family == Family::Named && !kinds.contains(&self.kind()) {
            return self.mismatch(kinds[0]);
        }
        self.any(visitor)
    }

    /// The index, the name and the content, also of what is written in the same way.
    fn variant(self) -> Option<(u32, String, &'a Node)> {
        let entry = |(key, content): (String, &'a Node)| (0, key, content);
        match self.node {
            Node::Variant(index, name, content) => Some((*index, name.to_string(), content)),
            _ if self.by_position() => None,
            Node::Str(_) | Node::Char(_) => Some((0, self.node.as_key()?, &Node::Unit)),
            Node::Map(entries) => match entries.as_slice() {
                [(key @ (Node::Str(_) | Node::Char(_)), content)] => {
                    Some(entry((key.as_key()?, content)))
                }
                _ => None,
            },
            Node::Struct(fields) if self.family != Family::Compact => {
                let mut written = fields
                    .iter()
                    .filter_map(|(name, node)| Some((name.to_string(), node.as_ref()?)));
                written
                    .next()
                    .filter(|_| written.next().is_none())
                    .map(entry)
            }
            _ => None,
        }
    }

    /// The type asked what comes next.
    fn any<V: Visitor<'a>>(self, visitor: V) -> Result<V::Value, Failure> {
        let (text, compact) = (self.family == Family::Text, self.family == Family::Compact);
        match self.node {
            // CBOR does this, and MessagePack with names does the other.
            _ if self.is_null() && self.family == Family::Named => visitor.visit_none(),
            _ if self.is_null() => visitor.visit_unit().map_err(|_: Failure| {
                Failure::custom(format_args!("{} is written as nothing", self.node))
            }),
            Node::UnitStruct => self.list(&[], visitor),
            Node::Some(node) | Node::Newtype(node) => self.at(node).any(visitor),
            Node::Bool(value) => visitor.visit_bool(*value),
            // It has no numbers so long, so they are written as bytes.
            Node::Signed(128, number) if compact => visitor.visit_bytes(&number.to_be_bytes()),
            Node::Unsigned(128, number) if compact => visitor.visit_bytes(&number.to_be_bytes()),
            Node::Signed(_, number) => match (u64::try_from(*number), i64::try_from(*number)) {
                (Ok(number), _) => visitor.visit_u64(number),
                (_, Ok(number)) => visitor.visit_i64(number),
                _ if text => visitor.visit_f64(as_text(number)),
                _ => visitor.visit_i128(*number),
            },
            Node::Unsigned(_, number) => match u64::try_from(*number) {
                Ok(number) => visitor.visit_u64(number),
                _ if text => visitor.visit_f64(as_text(number)),
                _ => visitor.visit_u128(*number),
            },
            Node::F32(number) if text => visitor.visit_f64(as_text(number)),
            Node::F32(number) => visitor.visit_f32(*number),
            Node::F64(number) => visitor.visit_f64(*number),
            Node::Char(value) => visitor.visit_str(value.encode_utf8(&mut [0; 4])),
            Node::Str(value) => visitor.visit_str(value),
            Node::Bytes(bytes) if text => Self::bytes(bytes, visitor),
            Node::Bytes(bytes) => visitor.visit_bytes(bytes),
            Node::List(nodes) => self.list(nodes, visitor),
            Node::Tuple(_) => self.product(usize::MAX, visitor),
            Node::Struct(_) if compact => self.product(usize::MAX, visitor),
            Node::Struct(fields) => self.map(Entries::Fields(fields), visitor),
            Node::Map(entries) => self.map(Entries::Map(entries), visitor),
            Node::Variant(_, name, content) if **content == Node::Unit => visitor.visit_str(name),
            Node::Variant(_, name, content) => self.map(Entries::Variant(name, content), visitor),
            Node::None | Node::Unit => visitor.visit_unit(),
        }
    }

    fn bytes<V: Visitor<'a>>(bytes: &[u8], visitor: V) -> Result<V::Value, Failure> {
        let mut rest: SeqDeserializer<_, Failure> = SeqDeserializer::new(bytes.iter().copied());
        let value = visitor.visit_seq(&mut rest)?;
        rest.end()?;
        Ok(value)
    }

    /// The bytes of what is written in the same way as them when there are no types.
    fn as_bytes(self) -> Option<Vec<u8>> {
        match self.inner().node {
            Node::Bytes(bytes) => Some(bytes.clone()),
            Node::Str(value) => Some(value.as_bytes().into()),
            Node::List(nodes) => nodes
                .iter()
                .map(|node| match node {
                    Node::Unsigned(8, number) => u8::try_from(*number).ok(),
                    _ => None,
                })
                .collect(),
            _ => None,
        }
    }

    fn list<V: Visitor<'a>>(self, nodes: &'a [Node], visitor: V) -> Result<V::Value, Failure> {
        let items = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (Step::Index(index), node))
            .collect();
        self.sequence(items, usize::MAX, false, visitor)
    }

    /// The values of a tuple or of a structure, one after another. The type wants this many.
    fn product<V: Visitor<'a>>(self, wanted: usize, visitor: V) -> Result<V::Value, Failure> {
        let fields = match self.node {
            Node::Newtype(node) => return self.at(node).product(wanted, visitor),
            Node::Tuple(nodes) => {
                let items = nodes
                    .iter()
                    .enumerate()
                    .map(|(index, node)| (Step::Index(index), node));
                return self.sequence(items.collect(), wanted, self.by_position(), visitor);
            }
            Node::Struct(fields) => fields,
            // One value alone is written as a tuple of one.
            node if wanted == 1 => {
                return self.sequence(vec![(Step::Index(0), node)], 1, true, visitor);
            }
            _ => return self.mismatch("several values"),
        };
        let step = |name: &str| Step::Field(name.into());
        let written = fields
            .iter()
            .filter_map(|(name, node)| Some((step(name), node.as_ref()?)));
        let mut items = Values {
            reader: self,
            items: written.collect(),
            next: 0,
            wanted,
            strict: self.by_position(),
        };
        let result = visitor
            .visit_seq(&mut items)
            .and_then(|value| items.end(value));
        match (result, fields.iter().position(|(_, node)| node.is_none())) {
            // Everything from there on was read in the place of another.
            (Err(_), Some(skipped)) if items.next >= skipped => {
                Err(Failure::from(Reason::Skipped).inside(step(fields[skipped].0)))
            }
            (result, _) => result,
        }
    }

    fn sequence<V: Visitor<'a>>(
        self,
        items: Vec<(Step, &'a Node)>,
        wanted: usize,
        strict: bool,
        visitor: V,
    ) -> Result<V::Value, Failure> {
        let mut items = Values {
            reader: self,
            items,
            next: 0,
            wanted,
            strict,
        };
        let value = visitor.visit_seq(&mut items)?;
        items.end(value)
    }

    fn map<V: Visitor<'a>>(self, entries: Entries<'a>, visitor: V) -> Result<V::Value, Failure> {
        let mut map = Map {
            reader: self,
            entries,
            next: 0,
        };
        let value = visitor.visit_map(&mut map)?;
        match map.entry() {
            None => Ok(value),
            Some(_) => Err(Failure::custom("it leaves some entries without reading")),
        }
    }
}

/// What a text format would read from what it writes.
fn as_text(number: &impl ToString) -> f64 {
    number.to_string().parse().unwrap_or(f64::NAN)
}

/// In the families that say what comes next, nearly all the methods are the same. In the one
/// that does not, the type has to ask for exactly what it wrote.
macro_rules! exactly {
    ($($method:ident $expected:literal $kind:literal $visit:ident: $pattern:pat => $value:expr;)*) => {$(
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
            if !self.by_position() {
                return self.one_of(&[$kind], visitor);
            }
            match self.inner().node {
                $pattern => visitor.$visit($value),
                _ => self.mismatch($expected),
            }
        }
    )*};
}

macro_rules! numbers {
    ($($method:ident $number:ty: $node:ident $bits:literal $visit:ident;)*) => {$(
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
            if !self.by_position() && $bits < 128 {
                return self.one_of(&["an integer"], visitor);
            }
            match self.inner().node {
                Node::$node($bits, number) => match <$number>::try_from(*number) {
                    Ok(number) => visitor.$visit(number),
                    Err(_) => self.mismatch(stringify!($number)),
                },
                _ if !self.by_position() => self.one_of(&["an integer"], visitor),
                _ => self.mismatch(stringify!($number)),
            }
        }
    )*};
}

impl<'de> de::Deserializer<'de> for Reader<'de> {
    type Error = Failure;

    numbers! {
        deserialize_i8 i8: Signed 8 visit_i8;
        deserialize_i16 i16: Signed 16 visit_i16;
        deserialize_i32 i32: Signed 32 visit_i32;
        deserialize_i64 i64: Signed 64 visit_i64;
        deserialize_i128 i128: Signed 128 visit_i128;
        deserialize_u8 u8: Unsigned 8 visit_u8;
        deserialize_u16 u16: Unsigned 16 visit_u16;
        deserialize_u32 u32: Unsigned 32 visit_u32;
        deserialize_u64 u64: Unsigned 64 visit_u64;
        deserialize_u128 u128: Unsigned 128 visit_u128;
    }

    exactly! {
        deserialize_bool "a bool" "a bool" visit_bool: Node::Bool(value) => *value;
        deserialize_f32 "f32" "a float" visit_f32: Node::F32(value) => *value;
        deserialize_f64 "f64" "a float" visit_f64: Node::F64(value) => *value;
        deserialize_char "a char" "a text" visit_char: Node::Char(value) => *value;
    }

    fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
        if !self.by_position() {
            return self.one_of(&["a text"], visitor);
        }
        match self
            .as_bytes()
            .and_then(|bytes| String::from_utf8(bytes).ok())
        {
            Some(value) => visitor.visit_string(value),
            None => self.mismatch("a text"),
        }
    }

    fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
        self.deserialize_str(visitor)
    }

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
        if self.by_position() {
            Err(Reason::NeedsTypes.into())
        } else {
            self.any(visitor)
        }
    }

    fn deserialize_identifier<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
        if self.by_position() {
            return self.deserialize_any(visitor);
        }
        // With `flatten`, the keys of a map are asked for as if they were names of fields, and
        // CBOR does not take a number for one.
        self.one_of(&["a text", "bytes"], visitor)
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
        if self.by_position() {
            Err(Reason::NeedsTypes.into())
        } else {
            visitor.visit_unit()
        }
    }

    fn deserialize_bytes<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
        if !self.by_position() {
            return self.one_of(&["bytes", "a list"], visitor);
        }
        match self.as_bytes() {
            Some(bytes) => visitor.visit_byte_buf(bytes),
            None => self.mismatch("bytes"),
        }
    }

    fn deserialize_byte_buf<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
        self.deserialize_bytes(visitor)
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
        match self.inner().node {
            _ if !self.by_position() && self.is_null() => visitor.visit_none(),
            _ if !self.by_position() => visitor.visit_some(self),
            Node::None => visitor.visit_none(),
            Node::Some(node) => visitor.visit_some(self.at(node)),
            _ => self.mismatch("an option"),
        }
    }

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
        match self.inner().node {
            Node::Unit | Node::UnitStruct if self.by_position() => visitor.visit_unit(),
            _ if self.by_position() => self.mismatch("nothing"),
            _ if self.is_null() => visitor.visit_unit(),
            _ => self.one_of(&["nothing"], visitor),
        }
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Failure> {
        match self.inner().node {
            Node::UnitStruct => visitor.visit_unit(),
            _ => self.deserialize_unit(visitor),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Failure> {
        match self.node {
            Node::Newtype(node) => visitor.visit_newtype_struct(self.at(node)),
            _ => visitor.visit_newtype_struct(self),
        }
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
        match (self.inner().node, self.as_bytes()) {
            (Node::Bytes(bytes), _) => Self::bytes(bytes, visitor),
            _ if !self.by_position() => self.one_of(&["a list"], visitor),
            (Node::List(nodes), _) => self.list(nodes, visitor),
            (_, Some(bytes)) => Self::bytes(&bytes, visitor),
            _ => self.mismatch("a list"),
        }
    }

    fn deserialize_tuple<V: Visitor<'de>>(
        self,
        length: usize,
        visitor: V,
    ) -> Result<V::Value, Failure> {
        if self.by_position() {
            self.product(length, visitor)
        } else {
            self.deserialize_seq(visitor)
        }
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        length: usize,
        visitor: V,
    ) -> Result<V::Value, Failure> {
        self.deserialize_tuple(length, visitor)
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Failure> {
        if self.by_position() {
            self.deserialize_tuple(fields.len(), visitor)
        } else {
            self.one_of(&["a map"], visitor)
        }
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
        match self.inner().node {
            _ if !self.by_position() => self.one_of(&["a map"], visitor),
            Node::Map(entries) => self.map(Entries::Map(entries), visitor),
            _ => self.mismatch("a map"),
        }
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Failure> {
        let Some((index, name, content)) = self.inner().variant() else {
            return self.mismatch("one of several variants");
        };
        let variant = Variant {
            reader: self.at(content),
            index,
            name: name.clone(),
        };
        visitor
            .visit_enum(variant)
            .map_err(|failure| failure.inside(Step::Variant(name)))
    }

    fn is_human_readable(&self) -> bool {
        self.family == Family::Text
    }
}

struct Values<'a> {
    reader: Reader<'a>,
    items: Vec<(Step, &'a Node)>,
    next: usize,
    /// How many the type said that it wants.
    wanted: usize,
    /// If nothing says where the last one is, so the type would read what follows.
    strict: bool,
}

impl Values<'_> {
    fn end<T>(&self, value: T) -> Result<T, Failure> {
        if self.next == self.items.len() {
            return Ok(value);
        }
        let (read, written) = (self.next, self.items.len());
        Err(Failure::custom(format_args!(
            "it reads {read} values of the {written} that were written"
        )))
    }
}

impl<'de> de::SeqAccess<'de> for &mut Values<'de> {
    type Error = Failure;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Failure> {
        let Some((step, node)) = self.items.get(self.next) else {
            if self.strict && self.next < self.wanted {
                let (wanted, written) = (self.wanted, self.items.len());
                let message = format!("it reads {wanted} values, but only {written} were written");
                return Err(Failure::custom(message));
            }
            return Ok(None);
        };
        let value = seed
            .deserialize(self.reader.at(node))
            .map_err(|failure| failure.inside(step.clone()))?;
        self.next += 1;
        Ok(Some(value))
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.items.len() - self.next)
    }
}

#[derive(Clone, Copy)]
enum Entries<'a> {
    Map(&'a [(Node, Node)]),
    Fields(&'a [Field]),
    /// The name of a variant and its content.
    Variant(&'static str, &'a Node),
}

enum Name<'a> {
    Node(&'a Node),
    Text(&'static str),
}

struct Map<'a> {
    reader: Reader<'a>,
    entries: Entries<'a>,
    next: usize,
}

impl<'a> Map<'a> {
    /// The next entry, without the fields that were not written.
    fn entry(&mut self) -> Option<(Name<'a>, &'a Node)> {
        match self.entries {
            Entries::Map(entries) => entries
                .get(self.next)
                .map(|(key, value)| (Name::Node(key), value)),
            Entries::Fields(fields) => loop {
                match fields.get(self.next)? {
                    (name, Some(value)) => return Some((Name::Text(name), value)),
                    _ => self.next += 1,
                }
            },
            Entries::Variant(name, content) => {
                (self.next == 0).then_some((Name::Text(name), content))
            }
        }
    }
}

impl<'de> de::MapAccess<'de> for &mut Map<'de> {
    type Error = Failure;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Failure> {
        let Some((name, _)) = self.entry() else {
            return Ok(None);
        };
        match name {
            Name::Text(name) => {
                seed.deserialize(IntoDeserializer::<Failure>::into_deserializer(name))
            }
            Name::Node(key) if self.reader.family == Family::Text => {
                seed.deserialize(TextKey(key.as_key().ok_or(Reason::Key)?))
            }
            Name::Node(key) => seed.deserialize(self.reader.at(key)),
        }
        .map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Failure> {
        let Some((name, value)) = self.entry() else {
            return Err(Failure::custom("it reads a value without its key"));
        };
        self.next += 1;
        seed.deserialize(self.reader.at(value)).map_err(|failure| {
            failure.inside(match name {
                Name::Text(name) => match self.entries {
                    Entries::Variant(..) => Step::Variant(name.into()),
                    _ => Step::Field(name.into()),
                },
                Name::Node(key) => Step::key(key),
            })
        })
    }

    fn size_hint(&self) -> Option<usize> {
        match self.entries {
            Entries::Map(entries) => Some(entries.len() - self.next),
            _ => None,
        }
    }
}

struct Variant<'a> {
    /// That of the content.
    reader: Reader<'a>,
    index: u32,
    name: String,
}

impl<'de> de::EnumAccess<'de> for Variant<'de> {
    type Error = Failure;
    type Variant = Reader<'de>;

    fn variant_seed<V: DeserializeSeed<'de>>(
        self,
        seed: V,
    ) -> Result<(V::Value, Reader<'de>), Failure> {
        let value = if self.reader.by_position() {
            let index: U32Deserializer<Failure> = self.index.into_deserializer();
            seed.deserialize(index)?
        } else {
            let name: StringDeserializer<Failure> = self.name.into_deserializer();
            seed.deserialize(name)?
        };
        Ok((value, self.reader))
    }
}

impl<'de> de::VariantAccess<'de> for Reader<'de> {
    type Error = Failure;

    fn unit_variant(self) -> Result<(), Failure> {
        <()>::deserialize(self)
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, Failure> {
        match self.node {
            Node::Newtype(node) => seed.deserialize(self.at(node)),
            Node::Unit => self.mismatch("a variant with a value"),
            _ if self.by_position() => self.mismatch("a variant with one value"),
            _ => seed.deserialize(self),
        }
    }

    fn tuple_variant<V: Visitor<'de>>(
        self,
        length: usize,
        visitor: V,
    ) -> Result<V::Value, Failure> {
        match self.node {
            Node::Newtype(_) if self.by_position() => {
                self.mismatch("a variant with several values")
            }
            _ => de::Deserializer::deserialize_tuple(self, length, visitor),
        }
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Failure> {
        match self.node {
            Node::Newtype(_) if self.by_position() => {
                self.mismatch("a variant with several values")
            }
            _ => de::Deserializer::deserialize_struct(self, "", fields, visitor),
        }
    }
}

/// The key of a map in a text format, where they all are texts.
struct TextKey(String);

macro_rules! parsed {
    ($($method:ident $number:ty: $visit:ident;)*) => {$(
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
            match self.0.parse::<$number>() {
                Ok(number) => visitor.$visit(number),
                Err(_) => visitor.visit_string(self.0),
            }
        }
    )*};
}

impl<'de> de::Deserializer<'de> for TextKey {
    type Error = Failure;

    parsed! {
        deserialize_bool bool: visit_bool;
        deserialize_i8 i8: visit_i8;
        deserialize_i16 i16: visit_i16;
        deserialize_i32 i32: visit_i32;
        deserialize_i64 i64: visit_i64;
        deserialize_i128 i128: visit_i128;
        deserialize_u8 u8: visit_u8;
        deserialize_u16 u16: visit_u16;
        deserialize_u32 u32: visit_u32;
        deserialize_u64 u64: visit_u64;
        deserialize_u128 u128: visit_u128;
        deserialize_f32 f32: visit_f32;
        deserialize_f64 f64: visit_f64;
    }

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
        visitor.visit_string(self.0)
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Failure> {
        visitor.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Failure> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Failure> {
        visitor.visit_enum(self.0.into_deserializer())
    }

    forward_to_deserialize_any! {
        char str string bytes byte_buf unit unit_struct seq tuple tuple_struct map struct
        identifier ignored_any
    }
}
