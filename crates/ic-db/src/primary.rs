//! Small typed identity boundary over shared commit/traversal execution.
//! Primary and secondary keys share their ordered component encoding.

use crate::{Account, Error, FieldType, IndexValue, Principal, Subaccount, U256, Ulid};

/// An application key branded with the entity that owns it. Constructing one
/// does not read storage or prove that the row exists.
/// An ID for one entity cannot address another entity with the same raw key.
/// ```compile_fail
/// use ic_db::{Database, Entity, Id};
/// fn wrong<A: Entity, B: Entity<Key = A::Key>>(db: &Database, id: Id<A>) {
///     let _ = db.get::<B>(id);
/// }
/// ```
#[repr(transparent)]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(
    transparent,
    bound(
        serialize = "E::Key: serde::Serialize",
        deserialize = "E::Key: serde::Deserialize<'de>"
    )
)]
pub struct Id<E: crate::Entity>(E::Key);

impl<E: crate::Entity> Id<E> {
    /// Associate a raw key with its entity at an application boundary.
    pub const fn from_key(key: E::Key) -> Self {
        Self(key)
    }

    /// Return the stored primary key.
    pub const fn key(self) -> E::Key {
        self.0
    }
}
// Fluent predicates admit scalar operands against the selected field's type.
impl<'a, E: crate::Entity> From<Id<E>> for IndexValue<'a>
where
    E::Key: Into<IndexValue<'a>>,
{
    fn from(id: Id<E>) -> Self {
        id.key().into()
    }
}

impl<'a, E: crate::Entity> From<&Id<E>> for IndexValue<'a>
where
    E::Key: Into<IndexValue<'a>>,
{
    fn from(id: &Id<E>) -> Self {
        (*id).into()
    }
}

impl<E: crate::Entity> Copy for Id<E> {}
impl<E: crate::Entity> Clone for Id<E> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<E: crate::Entity> PartialEq for Id<E> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
impl<E: crate::Entity> Eq for Id<E> {}
impl<E: crate::Entity> std::hash::Hash for Id<E>
where
    E::Key: std::hash::Hash,
{
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}
impl<E: crate::Entity> PartialOrd for Id<E>
where
    E::Key: PartialOrd,
{
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.0.partial_cmp(&other.0)
    }
}
impl<E: crate::Entity> Ord for Id<E>
where
    E::Key: Ord,
{
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}
impl<E: crate::Entity> std::fmt::Debug for Id<E>
where
    E::Key: std::fmt::Debug,
{
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

#[doc(hidden)]
pub mod sealed {
    pub trait Sealed {}
}
/// A supported scalar primary key or a schema-generated key over two to four required scalar fields.
/// This sealed boundary keeps lookup/delete/page arguments typed to their entity.
pub trait PrimaryKey: sealed::Sealed + Copy + Eq {
    /// Convert at the generated entity boundary.
    #[doc(hidden)]
    fn into_row_key(self) -> RowKey;

    /// Restore the exact key type after shared storage validation.
    #[doc(hidden)]
    fn from_row_key(key: RowKey) -> Result<Self, Error>;
}
/// Schema admission binds each enum name to one definition within a store.
#[doc(hidden)]
#[derive(Debug, Copy, Clone)]
pub struct EnumComponent {
    definition: &'static crate::TypeSchema,
    ordinal: u8,
}
impl PartialEq for EnumComponent {
    fn eq(&self, other: &Self) -> bool {
        self.ordinal == other.ordinal && self.definition.name == other.definition.name
    }
}
impl Eq for EnumComponent {}
impl Ord for EnumComponent {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.definition.name, self.ordinal).cmp(&(other.definition.name, other.ordinal))
    }
}
impl PartialOrd for EnumComponent {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
macro_rules! primary_keys {
    ($( $variant:ident($ty:ty) ),* $(,)?) => {
        /// Internal identity used by shared mutation and reference preparation.
        #[doc(hidden)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum KeyComponent {
            $( $variant($ty), )*
            Timestamp(crate::Timestamp),
            UnitEnum(EnumComponent),
        }
        $(
            impl<E: crate::Entity<Key = $ty>> From<$ty> for Id<E> {
                fn from(key: $ty) -> Self { Self::from_key(key) }
            }
            impl From<$ty> for KeyComponent {
                fn from(value: $ty) -> Self { Self::$variant(value) }
            }
            impl TryFrom<KeyComponent> for $ty {
                type Error = Error;
                fn try_from(value: KeyComponent) -> Result<Self, Error> {
                    match value { KeyComponent::$variant(v) => Ok(v), _ => Err(Error::Corrupt) }
                }
            }
            impl sealed::Sealed for $ty {}
            impl PrimaryKey for $ty {
                fn into_row_key(self) -> RowKey { RowKey::Single(KeyComponent::$variant(self)) }

                fn from_row_key(key: RowKey) -> Result<Self, Error> {
                    match key { RowKey::Single(KeyComponent::$variant(value)) => Ok(value), _ => Err(Error::Corrupt) }
                }
            }
        )*
        impl KeyComponent {
            pub(crate) fn supports(field: FieldType) -> bool {
                matches!(field, $( FieldType::$variant )|*)
            }

            pub(crate) fn from_index(value: IndexValue<'_>) -> Result<Self, Error> {
                match value {
                    $( IndexValue::$variant(value) => Ok(Self::$variant(value)), )*
                    IndexValue::Timestamp(value) => Ok(Self::Timestamp(value)),
                    IndexValue::UnitEnum { definition, ordinal } => Ok(Self::unit_enum(definition, ordinal)),
                    _ => Err(Error::Corrupt),
                }
            }

            pub(crate) fn index_value(self) -> IndexValue<'static> {
                match self {
                    $( Self::$variant(value) => value.into(), )*
                    Self::Timestamp(value) => value.into(),
                    Self::UnitEnum(EnumComponent { definition, ordinal }) => IndexValue::UnitEnum { definition, ordinal },
                }
            }
        }
    };
}
primary_keys!(
    Nat8(u8),
    Nat16(u16),
    Nat32(u32),
    Nat64(u64),
    Nat128(u128),
    Int8(i8),
    Int16(i16),
    Int32(i32),
    Int64(i64),
    Int128(i128),
    U256(U256),
    Ulid(Ulid),
    Principal(Principal),
    Subaccount(Subaccount),
    Account(Account)
);
impl From<crate::Timestamp> for KeyComponent {
    fn from(value: crate::Timestamp) -> Self {
        Self::Timestamp(value)
    }
}
impl TryFrom<KeyComponent> for crate::Timestamp {
    type Error = Error;
    fn try_from(value: KeyComponent) -> Result<Self, Error> {
        match value {
            KeyComponent::Timestamp(t) => Ok(t),
            _ => Err(Error::Corrupt),
        }
    }
}
impl KeyComponent {
    /// Construct a component from a generated unit enum's canonical discriminant.
    #[must_use]
    pub fn unit_enum(definition: &'static crate::TypeSchema, ordinal: u8) -> Self {
        Self::UnitEnum(EnumComponent {
            definition,
            ordinal,
        })
    }

    /// Extract the ordinal for the generated target enum.
    pub fn enum_ordinal(self, expected: &crate::TypeSchema) -> Result<u8, Error> {
        match self {
            Self::UnitEnum(v) if v.definition == expected => Ok(v.ordinal),
            _ => Err(Error::Corrupt),
        }
    }

    pub(crate) fn supports_composite(field: FieldType) -> bool {
        Self::supports(field)
            || field == FieldType::Timestamp
            || matches!(field, FieldType::Named(link) if crate::named_schema::unit_enum_len((link.definition)()).is_some())
    }

    pub(crate) fn read(bytes: &mut &[u8], field: FieldType) -> Result<Self, Error> {
        fn integer<const N: usize>(bytes: &mut &[u8], sign_mask: u8) -> Result<[u8; N], Error> {
            let (value, rest) = bytes.split_first_chunk::<N>().ok_or(Error::Corrupt)?;
            *bytes = rest;
            let mut value = *value;
            value[0] ^= sign_mask;
            Ok(value)
        }
        match field {
            FieldType::Named(link) => {
                let definition = (link.definition)();
                let ordinal = integer::<1>(bytes, 0)?[0];
                if !crate::named_schema::unit_enum_len(definition)
                    .is_some_and(|len| usize::from(ordinal) < len)
                {
                    return Err(Error::Corrupt);
                }
                Ok(Self::unit_enum(definition, ordinal))
            }
            FieldType::Timestamp => Ok(Self::Timestamp(crate::Timestamp::from_millis(
                i64::from_be_bytes(integer(bytes, 0x80)?),
            ))),
            FieldType::Nat8 => Ok(Self::Nat8(u8::from_be_bytes(integer(bytes, 0)?))),
            FieldType::Nat16 => Ok(Self::Nat16(u16::from_be_bytes(integer(bytes, 0)?))),
            FieldType::Nat32 => Ok(Self::Nat32(u32::from_be_bytes(integer(bytes, 0)?))),
            FieldType::Nat64 => Ok(Self::Nat64(u64::from_be_bytes(integer(bytes, 0)?))),
            FieldType::Nat128 => Ok(Self::Nat128(u128::from_be_bytes(integer(bytes, 0)?))),
            FieldType::Int8 => Ok(Self::Int8(i8::from_be_bytes(integer(bytes, 0x80)?))),
            FieldType::Int16 => Ok(Self::Int16(i16::from_be_bytes(integer(bytes, 0x80)?))),
            FieldType::Int32 => Ok(Self::Int32(i32::from_be_bytes(integer(bytes, 0x80)?))),
            FieldType::Int64 => Ok(Self::Int64(i64::from_be_bytes(integer(bytes, 0x80)?))),
            FieldType::Int128 => Ok(Self::Int128(i128::from_be_bytes(integer(bytes, 0x80)?))),
            FieldType::U256 => Ok(Self::U256(U256::from_be_bytes(integer(bytes, 0)?))),
            FieldType::Ulid => Ok(Self::Ulid(Ulid::from_bytes(integer(bytes, 0)?))),
            FieldType::Subaccount => Ok(Self::Subaccount(
                read_subaccount(bytes)?.unwrap_or_default(),
            )),
            FieldType::Principal | FieldType::Account => {
                let (owner, suffix) = crate::key::split_owner(bytes)?;
                let owner = Principal::try_from_slice(owner).map_err(|_| Error::Corrupt)?;
                *bytes = suffix;
                if field == FieldType::Account {
                    Ok(Self::Account(Account {
                        owner,
                        subaccount: read_subaccount(bytes)?,
                    }))
                } else {
                    Ok(Self::Principal(owner))
                }
            }
            _ => Err(Error::Corrupt),
        }
    }
}

fn read_subaccount(bytes: &mut &[u8]) -> Result<Option<Subaccount>, Error> {
    let (sub, rest) = crate::codec::split_subaccount(bytes)?;
    *bytes = rest;
    Ok(sub.copied())
}

// Keep scalar query operands independent of complete row identities.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RowKey {
    Single(KeyComponent),
    Pair([KeyComponent; 2]),
    Triple([KeyComponent; 3]),
    Quad([KeyComponent; 4]),
}

macro_rules! compound_keys {
    ($( $variant:ident($arity:literal) ),+) => { $(
        impl From<[KeyComponent; $arity]> for RowKey {
            fn from(parts: [KeyComponent; $arity]) -> Self { Self::$variant(parts) }
        }
    )+ };
}
compound_keys!(Pair(2), Triple(3), Quad(4));

impl RowKey {
    pub(crate) fn from_index(value: IndexValue<'_>) -> Result<Self, Error> {
        KeyComponent::from_index(value).map(Self::Single)
    }

    pub(crate) fn decode(mut bytes: &[u8], field: FieldType) -> Result<Self, Error> {
        let value = KeyComponent::read(&mut bytes, field)?;
        if !bytes.is_empty() {
            return Err(Error::Corrupt);
        }
        Ok(Self::Single(value))
    }

    pub(crate) fn from_fields(
        fields: &[&str],
        mut component: impl FnMut(&str) -> Result<KeyComponent, Error>,
    ) -> Result<Self, Error> {
        Ok(match fields {
            [a] => Self::Single(component(a)?),
            [a, b] => Self::Pair([component(a)?, component(b)?]),
            [a, b, c] => Self::Triple([component(a)?, component(b)?, component(c)?]),
            [a, b, c, d] => {
                Self::Quad([component(a)?, component(b)?, component(c)?, component(d)?])
            }
            _ => return Err(Error::Corrupt),
        })
    }

    /// Ordered components consumed by schema-generated key conversions.
    #[must_use]
    pub fn components(&self) -> &[KeyComponent] {
        match self {
            Self::Single(value) => std::slice::from_ref(value),
            Self::Pair(parts) => parts,
            Self::Triple(parts) => parts,
            Self::Quad(parts) => parts,
        }
    }

    pub(crate) fn append_to(&self, bytes: &mut Vec<u8>) {
        for part in self.components() {
            part.index_value().append_component(false, bytes);
        }
    }

    pub(crate) fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.append_to(&mut bytes);

        bytes
    }
}
