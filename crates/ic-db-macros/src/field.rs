//! Parse and project stored field types at the macro boundary.

use super::{literal, meta_items, once, text};
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Lit, Meta};

pub(super) struct Integer {
    schema: &'static str,
    rust: &'static str,
    codec: &'static str,
    pub(super) signed: bool,
    pub(super) bits: u32,
}

macro_rules! integer {
    ($schema:ident, $rust:ty, $codec:ident) => {
        Integer {
            schema: stringify!($schema),
            rust: stringify!($rust),
            codec: stringify!($codec),
            signed: <$rust>::MIN != 0,
            bits: <$rust>::BITS,
        }
    };
}

const INTEGERS: &[Integer] = &[
    integer!(Nat8, u8, nat8),
    integer!(Nat16, u16, nat16),
    integer!(Nat32, u32, nat32),
    integer!(Nat64, u64, nat64),
    integer!(Nat128, u128, nat128),
    integer!(Int8, i8, int8),
    integer!(Int16, i16, int16),
    integer!(Int32, i32, int32),
    integer!(Int64, i64, int64),
    integer!(Int128, i128, int128),
];

// These primitives share their schema and Rust type name and use a by-value codec.
macro_rules! simple_scalars {
    ($($name:ident => $codec:ident),+ $(,)?) => {
        #[derive(Clone, Copy)]
        pub(super) enum Scalar { $($name),+ }
        impl Scalar {
            fn parse(name: &str) -> Option<Self> {
                match name { $(stringify!($name) => Some(Self::$name),)+ _ => None }
            }
            fn ident(self) -> syn::Ident {
                match self { $(Self::$name => quote::format_ident!("{}", stringify!($name)),)+ }
            }
            fn codec(self) -> &'static str {
                match self { $(Self::$name => stringify!($codec),)+ }
            }
        }
    };
}
simple_scalars! {
    Float32 => float32, Float64 => float64, Subaccount => subaccount, Account => account,
    U256 => u256, Ulid => ulid, Date => date, Duration => duration, Timestamp => timestamp,
}

pub(super) enum Kind {
    Scalar(Scalar),
    Integer(&'static Integer),
    Named(syn::Path, bool),
    Decimal(u32),
    Bool,
    Principal,
    Text(u32),
    Blob(u32),
}
pub(super) struct Field {
    pub managed: Option<Management>,
    pub default: Option<super::insert::Literal>,
    pub name: String,
    pub kind: Kind,
    pub optional: bool,
    pub many: Option<u32>,
    pub reference: Option<Reference>,
}
pub(super) struct Reference {
    pub kind: ReferenceKind,
    pub member: Option<String>,
    pub target: syn::Path,
}
pub(super) enum ReferenceKind {
    Strong { index: Option<String> },
    Weak,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Management {
    CreatedAt,
    UpdatedAt,
}
impl Management {
    pub fn description(self) -> TokenStream {
        match self {
            Self::CreatedAt => quote!(::ic_db::ManagedTimestamp::CreatedAt),
            Self::UpdatedAt => quote!(::ic_db::ManagedTimestamp::UpdatedAt),
        }
    }
}
impl Field {
    pub(super) fn nested(name: &str, kind: Kind, optional: bool, many: Option<u32>) -> Self {
        Self {
            name: name.into(),
            kind,
            optional,
            many,
            reference: None,
            default: None,
            managed: None,
        }
    }

    pub(super) fn resolve_self(&mut self, ident: &syn::Ident) {
        if let Kind::Named(path, _) = &mut self.kind
            && path.is_ident("Self")
        {
            *path = syn::parse_quote!(#ident);
        }
    }

    pub fn parse_all(meta: &Meta) -> syn::Result<Vec<Self>> {
        meta_items(meta)?.iter().map(Self::parse).collect()
    }

    fn parse(meta: &Meta) -> syn::Result<Self> {
        if !meta.path().is_ident("field") {
            return Err(syn::Error::new_spanned(meta, "expected field(...)"));
        }
        let mut name = None;
        let mut value = None;
        let mut reference = None;
        let mut default = None;
        let mut managed = None;
        for part in meta_items(meta)? {
            if part.path().is_ident("name") {
                once(&mut name, text(&part)?, &part)?;
            } else if part.path().is_ident("value") {
                once(&mut value, parse_value(&part)?, &part)?;
            } else if part.path().is_ident("default") {
                once(&mut default, part.clone(), &part)?;
            } else if part.path().is_ident("managed") {
                let policy = match text(&part)?.as_str() {
                    "created_at" => Management::CreatedAt,
                    "updated_at" => Management::UpdatedAt,
                    _ => {
                        return Err(syn::Error::new_spanned(
                            &part,
                            "managed requires created_at or updated_at",
                        ));
                    }
                };
                once(&mut managed, policy, &part)?;
            } else if part.path().is_ident("references") {
                once(&mut reference, parse_reference(&part)?, &part)?;
            } else {
                return Err(syn::Error::new_spanned(
                    part,
                    "unsupported field option; fields use names, not numeric IDs",
                ));
            }
        }
        let name = name.ok_or_else(|| syn::Error::new_spanned(meta, "field requires name"))?;
        let ParsedValue {
            kind,
            optional,
            max_items: many,
        } = value.ok_or_else(|| syn::Error::new_spanned(meta, "field requires value"))?;
        if managed.is_some()
            && (!matches!(kind, Kind::Scalar(Scalar::Timestamp) | Kind::Named(..))
                || optional
                || many.is_some()
                || default.is_some()
                || reference.is_some())
        {
            return Err(syn::Error::new_spanned(
                meta,
                "managed fields require a nonoptional scalar Timestamp without a default or reference",
            ));
        }
        if let Some(member_ref) = reference.as_ref().filter(|r| r.member.is_some()) {
            if (many.is_some() && matches!(member_ref.kind, ReferenceKind::Strong { .. }))
                || !matches!(kind, Kind::Named(_, false))
            {
                return Err(syn::Error::new_spanned(
                    meta,
                    "member reference requires one directly embedded named record",
                ));
            }
        } else if reference.is_some() && !kind.primary_key() {
            return Err(syn::Error::new_spanned(
                meta,
                "references currently require an integer, U256, Ulid, Principal, Account or Subaccount",
            ));
        }

        Ok(Self {
            managed,
            default: default
                .as_ref()
                .map(|meta| super::insert::Literal::parse(meta, &kind, many))
                .transpose()?,
            name,
            kind,
            optional,
            many,
            reference,
        })
    }

    pub fn required_key(&self, composite: bool) -> bool {
        (self.kind.primary_key()
            || (composite
                && matches!(
                    self.kind,
                    Kind::Named(_, false) | Kind::Scalar(Scalar::Timestamp)
                )))
            && !self.optional
            && self.many.is_none()
    }

    pub fn index_value(&self, ident: &syn::Ident) -> TokenStream {
        self.index_operand(ident, self.optional)
    }

    pub fn index_operand(&self, ident: &syn::Ident, optional: bool) -> TokenStream {
        if optional {
            let value = match self.kind {
                Kind::Named(_, true) | Kind::Text(_) | Kind::Blob(_) => {
                    quote!(row.#ident.as_deref())
                }
                Kind::Named(_, false) => quote!(row.#ident.as_ref()),
                _ => quote!(row.#ident),
            };
            return quote!(#value.map(::ic_db::IndexValue::from).unwrap_or(::ic_db::IndexValue::Absent));
        }
        let value = match self.kind {
            Kind::Named(_, true) => quote!(row.#ident.as_ref()),
            Kind::Named(_, false) => quote!(&row.#ident),
            Kind::Text(_) => quote!(row.#ident.as_str()),
            Kind::Blob(_) => quote!(row.#ident.as_slice()),
            _ => quote!(row.#ident),
        };
        quote!(::ic_db::IndexValue::from(#value))
    }

    pub fn rust_type(&self) -> TokenStream {
        let base = self.item_type();
        let base = if self.many.is_some() {
            quote!(::std::vec::Vec<#base>)
        } else {
            base
        };

        if self.optional {
            quote!(::std::option::Option<#base>)
        } else {
            base
        }
    }

    pub fn item_type(&self) -> TokenStream {
        match &self.kind {
            Kind::Named(path, indirect) => {
                if *indirect {
                    quote!(::std::boxed::Box<#path>)
                } else {
                    quote!(#path)
                }
            }
            Kind::Scalar(scalar) => {
                let name = scalar.ident();
                quote!(::ic_db::#name)
            }
            Kind::Integer(integer) => {
                let name = quote::format_ident!("{}", integer.rust);
                quote!(#name)
            }
            Kind::Decimal(_) => quote!(::ic_db::Decimal),
            Kind::Bool => quote!(bool),
            Kind::Principal => quote!(::ic_db::Principal),
            Kind::Text(_) => quote!(::std::string::String),
            Kind::Blob(_) => quote!(::ic_db::Blob),
        }
    }

    pub fn description(&self) -> TokenStream {
        let managed = self.managed.map_or_else(
            || quote!(None),
            |value| {
                let value = value.description();

                quote!(Some(#value))
            },
        );
        let name = &self.name;
        let optional = self.optional;
        let value = self.type_description();
        let default = self.default.as_ref().map_or_else(
            || quote!(None),
            |value| {
                let value = value.description();

                quote!(Some(&#value))
            },
        );
        let (reference, weak) = match &self.reference {
            None => (quote!(None), quote!(None)),
            Some(Reference {
                kind: ReferenceKind::Weak,
                target,
                member,
            }) => {
                let member = member
                    .as_ref()
                    .map_or_else(|| quote!(None), |m| quote!(Some(#m)));
                (
                    quote!(None),
                    quote!(Some(&::ic_db::WeakReferenceSchema {
                        store: <<#target as ::ic_db::Entity>::Store as ::ic_db::Store>::KEY,
                        entity: <#target as ::ic_db::__private::ReferenceTarget>::NAME,
                        key: match <#target as ::ic_db::__private::ReferenceTarget>::SCALAR_KEY {
                            Some(key) => key, None => panic!("weak field reference requires a scalar target primary key"),
                        },
                        member: #member,
                    })),
                )
            }
            Some(Reference {
                target: entity,
                kind: ReferenceKind::Strong { index },
                ..
            }) => {
                let index = index.as_ref().map_or_else(
                    || quote!(None),
                    |name| quote!(Some(::ic_db::__private::handle(#name))),
                );

                (
                    quote!(Some(::ic_db::ReferenceSchema {
                        entity: ::ic_db::__private::handle(<#entity as ::ic_db::__private::ReferenceTarget>::NAME),
                        entity_name: <#entity as ::ic_db::__private::ReferenceTarget>::NAME,
                        index: #index
                    })),
                    quote!(None),
                )
            }
        };

        quote!(::ic_db::FieldSchema { name:#name, value:#value, optional:#optional, reference:#reference, weak_reference:#weak, default:#default, managed:#managed })
    }

    pub fn type_description(&self) -> TokenStream {
        let item = match &self.kind {
            Kind::Named(path, _) => {
                quote!(::ic_db::FieldType::Named(::ic_db::TypeLink { name: <#path as ::ic_db::Value>::NAME, definition: <#path as ::ic_db::Value>::definition }))
            }
            Kind::Scalar(scalar) => {
                let name = scalar.ident();
                quote!(::ic_db::FieldType::#name)
            }
            Kind::Integer(integer) => {
                let name = quote::format_ident!("{}", integer.schema);
                quote!(::ic_db::FieldType::#name)
            }
            Kind::Decimal(scale) => quote!(::ic_db::FieldType::Decimal { scale: #scale }),
            Kind::Bool => quote!(::ic_db::FieldType::Bool),
            Kind::Principal => quote!(::ic_db::FieldType::Principal),
            Kind::Text(max_bytes) => quote!(::ic_db::FieldType::Text {max_bytes:#max_bytes}),
            Kind::Blob(max_bytes) => quote!(::ic_db::FieldType::Blob {max_bytes:#max_bytes}),
        };

        if let Some(max) = self.many {
            quote!(::ic_db::FieldType::List { item: &#item, max_items: #max })
        } else {
            item
        }
    }

    pub fn validation(&self, ident: &syn::Ident) -> TokenStream {
        if self.many.is_some() {
            return quote!();
        }
        if let Kind::Decimal(scale) = self.kind {
            let invalid = if self.optional {
                quote!(self.#ident.is_some_and(|v| v.coefficient_at_scale(#scale).is_none()))
            } else {
                quote!(self.#ident.coefficient_at_scale(#scale).is_none())
            };

            return quote!(if #invalid { return Err(::ic_db::Error::InvalidOperand); });
        }
        let (Kind::Text(max) | Kind::Blob(max)) = self.kind else {
            return quote!();
        };
        let invalid = if self.optional {
            quote!(self.#ident.as_ref().is_some_and(|value| value.len() > #max as usize))
        } else {
            quote!(self.#ident.len() > #max as usize)
        };

        quote!(if #invalid { return Err(::ic_db::Error::Limit); })
    }

    pub fn codec(&self, value: &TokenStream) -> (TokenStream, TokenStream) {
        let (write, read) = self.item_codec();
        let (write, read) = if let Some(max) = self.many {
            (
                quote!(writer.list(value, #max, |writer, value| { #write; Ok(()) })?),
                quote!(reader.list(#max, |reader| #read)),
            )
        } else {
            (write, read)
        };
        if self.optional {
            (
                quote!(match #value {
                    Some(value) => { writer.boolean(true)?; #write; }
                    None => writer.boolean(false)?,
                }),
                quote!(if reader.boolean()? { (#read).map(Some) } else { Ok(None) }),
            )
        } else {
            (quote!({ let value = #value; #write; }), read)
        }
    }

    fn item_codec(&self) -> (TokenStream, TokenStream) {
        let method = match &self.kind {
            Kind::Named(path, false) => {
                return (
                    quote!(writer.named::<#path>(value)?),
                    quote!(reader.named::<#path>()),
                );
            }
            Kind::Named(path, true) => {
                return (
                    quote!(writer.named::<#path>(value.as_ref())?),
                    quote!(reader.named::<#path>().map(::std::boxed::Box::new)),
                );
            }
            Kind::Decimal(scale) => {
                return (
                    quote!(writer.decimal(*value, #scale)?),
                    quote!(reader.decimal(#scale)),
                );
            }
            Kind::Principal => {
                return (quote!(writer.principal(value)?), quote!(reader.principal()));
            }
            Kind::Text(max) => {
                return (
                    quote!(writer.bounded_bytes(value.as_bytes(), #max)?),
                    quote!(reader.text(#max as usize)),
                );
            }
            Kind::Blob(max) => {
                return (
                    quote!(writer.bounded_bytes(value, #max)?),
                    quote!(reader.blob(#max as usize)),
                );
            }
            Kind::Scalar(scalar) => scalar.codec(),
            Kind::Integer(integer) => integer.codec,
            Kind::Bool => "boolean",
        };
        let method = quote::format_ident!("{method}");
        (quote!(writer.#method(*value)?), quote!(reader.#method()))
    }
}
pub(super) fn parse_reference(part: &Meta) -> syn::Result<Reference> {
    let mut entity = None;
    let mut member = None;
    let mut index = None;
    let mut weak = None;
    for option in meta_items(part)? {
        if matches!(&option, Meta::Path(p) if p.is_ident("weak")) {
            once(&mut weak, (), &option)?;
        } else if option.path().is_ident("entity") {
            let target = syn::parse_str(&text(&option)?)?;
            once(&mut entity, target, &option)?;
        } else if option.path().is_ident("member") {
            let name = text(&option)?;
            syn::parse_str::<syn::Ident>(&name)?;
            once(&mut member, name, &option)?;
        } else if option.path().is_ident("index") {
            once(&mut index, text(&option)?, &option)?;
        } else {
            return Err(syn::Error::new_spanned(
                option,
                "references accepts entity, member, index or weak",
            ));
        }
    }
    if weak.is_some() && index.is_some() {
        return Err(syn::Error::new_spanned(
            part,
            "weak references do not use a reverse index",
        ));
    }
    Ok(Reference {
        kind: if weak.is_some() {
            ReferenceKind::Weak
        } else {
            ReferenceKind::Strong { index }
        },
        member,
        target: entity.ok_or_else(|| {
            syn::Error::new_spanned(part, "references requires an entity type path")
        })?,
    })
}

///
/// ParsedValue
/// Type, optionality and collection bound from one value declaration.
///
pub(super) struct ParsedValue {
    kind: Kind,
    optional: bool,
    max_items: Option<u32>,
}

impl ParsedValue {
    pub(super) fn nested(self, name: &str, owner: &syn::Ident) -> Field {
        let mut field = Field::nested(name, self.kind, self.optional, self.max_items);
        field.resolve_self(owner);

        field
    }
}

pub(super) fn parse_value(meta: &Meta) -> syn::Result<ParsedValue> {
    let mut item = None;
    let mut optional = false;
    let mut many = false;
    let mut max_items = None;
    for part in meta_items(meta)? {
        if matches!(&part, Meta::Path(path) if path.is_ident("opt")) && !optional {
            optional = true;
        } else if matches!(&part, Meta::Path(path) if path.is_ident("many")) && !many {
            many = true;
        } else if part.path().is_ident("max_items") {
            once(&mut max_items, parse_max_items(&part)?, &part)?;
        } else if part.path().is_ident("item") {
            once(&mut item, parse_item(&part)?, &part)?;
        } else {
            return Err(syn::Error::new_spanned(
                part,
                "expected item(...), optional opt, or many with max_items",
            ));
        }
    }
    if many != max_items.is_some() {
        return Err(syn::Error::new_spanned(
            meta,
            "many requires max_items; max_items requires many",
        ));
    }

    Ok(ParsedValue {
        kind: item.ok_or_else(|| syn::Error::new_spanned(meta, "value requires item(...)"))?,
        optional,
        max_items,
    })
}

pub(super) fn parse_max_items(part: &Meta) -> syn::Result<u32> {
    let Lit::Int(value) = literal(part)? else {
        return Err(syn::Error::new_spanned(part, "expected item count"));
    };
    let max: u32 = value.base10_parse()?;
    if max > 256 {
        return Err(syn::Error::new_spanned(
            part,
            "max_items must not exceed 256",
        ));
    }

    Ok(max)
}

pub(super) fn parse_item(meta: &Meta) -> syn::Result<Kind> {
    let mut prim = None;
    let mut named = None;
    let mut indirect = false;
    let mut max = None;
    let mut scale = None;
    for part in meta_items(meta)? {
        if matches!(&part, Meta::Path(path) if path.is_ident("indirect")) && !indirect {
            indirect = true;
        } else if part.path().is_ident("is") {
            once(
                &mut named,
                syn::parse_str::<syn::Path>(&text(&part)?)?,
                &part,
            )?;
        } else if part.path().is_ident("prim") {
            once(&mut prim, text(&part)?, &part)?;
        } else if part.path().is_ident("scale") {
            let Lit::Int(value) = literal(&part)? else {
                return Err(syn::Error::new_spanned(part, "expected decimal scale"));
            };
            let value: u32 = value.base10_parse()?;
            if value > 28 {
                return Err(syn::Error::new_spanned(part, "scale must be 0 through 28"));
            }
            once(&mut scale, value, &part)?;
        } else if part.path().is_ident("max_bytes") {
            let Lit::Int(value) = literal(&part)? else {
                return Err(syn::Error::new_spanned(part, "expected byte limit"));
            };
            let value: u32 = value.base10_parse()?;
            if value > 131072 {
                return Err(syn::Error::new_spanned(
                    part,
                    "max_bytes must not exceed 131072",
                ));
            }
            once(&mut max, value, &part)?;
        } else {
            return Err(syn::Error::new_spanned(
                part,
                "unsupported primitive option",
            ));
        }
    }
    if let Some(path) = named {
        if prim.is_some() || max.is_some() || scale.is_some() {
            return Err(syn::Error::new_spanned(
                meta,
                "named types cannot also declare prim, max_bytes or scale",
            ));
        }

        return Ok(Kind::Named(path, indirect));
    }
    if indirect {
        return Err(syn::Error::new_spanned(
            meta,
            "indirect currently requires a named type",
        ));
    }
    if prim.as_deref() == Some("Decimal") && max.is_none() {
        return scale
            .map(Kind::Decimal)
            .ok_or_else(|| syn::Error::new_spanned(meta, "Decimal requires scale"));
    }
    if scale.is_some() {
        return Err(syn::Error::new_spanned(
            meta,
            "scale is only supported for Decimal without max_bytes",
        ));
    }

    if max.is_none()
        && let Some(integer) = INTEGERS
            .iter()
            .find(|kind| Some(kind.schema) == prim.as_deref())
    {
        return Ok(Kind::Integer(integer));
    }
    if max.is_none()
        && let Some(scalar) = prim.as_deref().and_then(Scalar::parse)
    {
        return Ok(Kind::Scalar(scalar));
    }
    match (prim.as_deref(), max) {
        (Some("Bool"), None) => Ok(Kind::Bool),
        (Some("Principal"), None) => Ok(Kind::Principal),
        (Some("Text"), Some(max)) => Ok(Kind::Text(max)),
        (Some("Text"), None) => Err(syn::Error::new_spanned(meta, "Text requires max_bytes")),
        (Some("Blob"), Some(max)) => Ok(Kind::Blob(max)),
        (Some("Blob"), None) => Err(syn::Error::new_spanned(meta, "Blob requires max_bytes")),
        _ => Err(syn::Error::new_spanned(
            meta,
            "supported here: Nat/Int8/16/32/64/128, U256, Ulid, Date, Timestamp, Duration, Decimal(scale), Float32/Float64, Bool, Principal, Subaccount, Account, Text(max_bytes), Blob(max_bytes); other types remain unimplemented",
        )),
    }
}

impl Kind {
    fn primary_key(&self) -> bool {
        matches!(
            self,
            Self::Integer(_)
                | Self::Scalar(Scalar::U256)
                | Self::Scalar(Scalar::Ulid)
                | Self::Principal
                | Self::Scalar(Scalar::Account)
                | Self::Scalar(Scalar::Subaccount)
        )
    }
}

pub(super) fn codecs<'a>(
    fields: impl Iterator<Item = (&'a Field, &'a syn::Ident)>,
) -> (Vec<TokenStream>, Vec<TokenStream>) {
    fields
        .map(|(field, id)| field.codec(&quote!(&self.#id)))
        .unzip()
}
