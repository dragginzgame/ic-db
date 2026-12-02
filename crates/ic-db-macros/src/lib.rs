#![forbid(unsafe_code)]
//! Attribute macros for IC DB schema declarations.
//! Generates typed records/codecs and metadata, never endpoints or executors.
//! All declarations use empty, nongeneric struct bodies without `where` clauses;
//! unsupported Rust constraints are rejected rather than discarded during expansion.

mod enumeration;
mod field;
mod insert;
mod map;
mod ownership;
mod record;
mod set;
#[cfg(test)]
mod tests;
mod unique;
mod wrapped;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use std::collections::BTreeSet;
use syn::{Expr, ItemStruct, Lit, Meta, Token, parse::Parser, punctuated::Punctuated};

use field::Field;

/// Author a typed record with named fields, a primary key and indexes.
/// Use `pk(fields = ["first", "second"])` to generate an entity-specific key
/// with two to four named fields. A matching composite index can declare `references(entity = "Target")`.
///
/// Each field has an associated name constant, e.g. `User::NAME` for `name`.
/// Field types follow the implemented `ic_db::FieldType` contract, with explicit
/// bounds for variable-size values. Secondary indexes admit supported ordered
/// scalar fields and unit enums, including optional forms. Optional unique indexes require
/// `present_only`, omitting a row when any optional key component is absent. Unsupported shapes
/// refuse explicitly; this is not a retirement of the broader planned type surface.
/// Entity names default to the type name; `name = "StableName"` overrides it.
/// With `namespace = "Generator"`, a `Bookmark` entity is named `Generator.Bookmark`.
/// Omit the namespace for a root entity. Declare each component without dots.
/// A nonunique single-component index can name a required or optional indexable scalar
/// in a required or optional record, e.g. `index(field = "labels.text")`.
/// Index names default to comma-separated ordered fields; `name` overrides them.
/// A unique index on `User(issuer, subject)` generates `UserByIssuerAndSubject`
/// with named fields for `session.get_unique(&key)`. A sparse unique key takes
/// the present component types. Equivalent unique indexes share a key type.
/// Required or optional supported key fields may declare `references(entity = "path::Target")`;
/// A reference on the leading primary-key field uses the primary key for reverse lookups.
/// For example, with `pk(fields = ["parent_id", "child_id"])`, the `parent_id` field
/// can declare `references(entity = "Parent")` without a secondary index. Other scalar
/// references select the sole eligible leading secondary index, or use `index = "name"`.
/// Strong references are store-local. Add `weak` for an inspection-only ID in this store
/// or another store belonging to the same canister. Weak references accept an absent target
/// and require no index. A weak member may also live in each item of a bounded record list.
/// Strong list references maintain their own reverse entries and accept a combined bound of 32 items
/// per entity. Use `max_row_bytes` to set this entity’s encoded row budget (default 16 KiB, maximum 128 KiB).
/// Both `max_row_bytes` and `max_bytes` accept integer bytes or strings such as `"64 KiB"` and `"30 KB"`.
/// `None` has no target; every `Some(id)` requires that target in the final batch state.
/// `entity = "path::Target"` lets Rust resolve an entity type (including imports
/// and `Self`) to its logical identity. Numeric authoring IDs are unsupported.
/// With the host-only `ic-db/build` feature, declarations also register their
/// full Rust paths for second-stage schema assembly.
/// Fields may declare `default = LITERAL` for integers, Bool, bounded Text and Blob.
/// Blob defaults use Rust byte strings, e.g. `default = b"\x00\xff"`, never text/hex coercion.
/// `Entity::insert()` builds typed omission-aware input for `Batch::insert_input`;
/// explicit optional `None` is never replaced by a default. Primary-key and nested
/// record defaults are not implemented. Defaults never run on decode/replacement.
/// Required Timestamp fields and their scalar newtypes may declare `managed = "created_at"` or
/// `managed = "updated_at"`, once per role. These fields have no insert setters;
/// one batch captures one operation time for all managed fields.
#[proc_macro_attribute]
pub fn entity(args: TokenStream, item: TokenStream) -> TokenStream {
    finish(expand(args.into(), item.into()))
}

/// Declare a named enum using an empty struct and `variant(name = "...")` attributes.
/// Supports 1–64 unit or typed payload variants. Canonical name order determines
/// stored ordinals; source declaration order does not. Use item(indirect, is = "Self")
/// for boxed recursion, with a finite base alternative.
/// All-unit enums also convert by reference into `ic_db::IndexValue`, using the
/// same canonical order. Any payload variant excludes the whole enum from indexes.
#[proc_macro_attribute]
pub fn enum_(args: TokenStream, item: TokenStream) -> TokenStream {
    finish(enumeration::expand(args.into(), item.into()))
}

/// Declare a reusable ordered list with an item type and a shared maximum length.
#[proc_macro_attribute]
pub fn list(args: TokenStream, item: TokenStream) -> TokenStream {
    finish(wrapped::list(args.into(), item.into()))
}

/// Declare a distinct Rust and schema type around one primitive, including its bounds.
/// Serde uses the wrapped value directly by default.
/// A Principal newtype can use `validate(non_anonymous)` and be constructed via `TryFrom<Principal>`.
#[proc_macro_attribute]
pub fn newtype(args: TokenStream, item: TokenStream) -> TokenStream {
    finish(wrapped::newtype(args.into(), item.into()))
}

/// Declare a bounded ordered set with `item(...)` and `max_items = N` (0..256).
/// Elements can be primitives, scalar newtypes or unit enums. The generated
/// wrapper contains a `BTreeSet<T>`. Decoding requires strictly increasing keys.
#[proc_macro_attribute]
pub fn set(args: TokenStream, item: TokenStream) -> TokenStream {
    finish(set::expand(args.into(), item.into()))
}

/// Declare a named `BTreeMap` wrapper using `key(...)`, `value(...)` and
/// `max_items = N` (0..256). Keys are primitives, scalar newtypes or unit enums. Values use the
/// ordinary optional/list/named field rules; stored duplicate keys refuse.
#[proc_macro_attribute]
pub fn map(args: TokenStream, item: TokenStream) -> TokenStream {
    finish(map::expand(args.into(), item.into()))
}

/// Declare a named stored record using attribute-owned fields and an empty struct.
#[proc_macro_attribute]
pub fn record(args: TokenStream, item: TokenStream) -> TokenStream {
    finish(record::expand(args.into(), item.into()))
}

/// Declare a logical database canister.
#[proc_macro_attribute]
pub fn canister(args: TokenStream, item: TokenStream) -> TokenStream {
    finish(ownership::expand(args.into(), item.into(), false))
}

/// Declare a store with a typed canister owner and an IC Storage allocation key.
#[proc_macro_attribute]
pub fn store(args: TokenStream, item: TokenStream) -> TokenStream {
    finish(ownership::expand(args.into(), item.into(), true))
}

fn finish(result: syn::Result<Tokens>) -> TokenStream {
    result.unwrap_or_else(syn::Error::into_compile_error).into()
}

fn membership(name: &syn::Ident) -> Tokens {
    quote! {
            const _: () = {
                if let ::std::option::Option::Some(root) = ::std::option_env!("IC_DB_SCHEMA_ROOT") {
                    const PATH: &str = ::std::concat!(::std::module_path!(), "::", ::std::stringify!(#name));
                    ::std::assert!(
                        ::ic_db::__private::check_schema_member(
                            PATH, root,
                            ::std::option_env!(::std::concat!("IC_DB_SCHEMA_MEMBER_", ::std::stringify!(#name))),
                        ),
                        ::std::concat!("declaration missing from host schema: ", ::std::module_path!(), "::", ::std::stringify!(#name)),
                    );
                }
            };
    }
}

fn owner_path(meta: &Meta) -> syn::Result<syn::Path> {
    if let Meta::NameValue(pair) = meta
        && let Expr::Path(path) = &pair.value
    {
        return Ok(path.path.clone());
    }
    Err(syn::Error::new_spanned(meta, "expected a Rust type path"))
}

struct Index {
    reference: Option<syn::Path>,
    name: String,
    fields: Vec<String>,
    unique: bool,
    present_only: bool,
    filter: Option<(String, bool)>,
}

impl Index {
    fn parse(meta: &Meta) -> syn::Result<Self> {
        let mut reference = None;
        let mut index_name = None;
        let mut names = None;
        let mut unique = false;
        let mut present_only = false;
        let mut filter = None;
        for part in meta_items(meta)? {
            if part.path().is_ident("name") {
                once(&mut index_name, text(&part)?, &part)?;
            } else if part.path().is_ident("references") {
                let target = field::parse_reference(&part)?;
                if !matches!(target.kind, field::ReferenceKind::Strong { index: None })
                    || target.member.is_some()
                {
                    return Err(syn::Error::new_spanned(
                        part,
                        "a compound reference names its target entity",
                    ));
                }
                once(&mut reference, target.target, &part)?;
            } else if part.path().is_ident("filter") {
                let Meta::List(list) = &part else {
                    return Err(syn::Error::new_spanned(
                        part,
                        "expected filter(field = true or false)",
                    ));
                };
                let condition: syn::MetaNameValue = list.parse_args()?;
                let name = condition.path.get_ident().ok_or_else(|| {
                    syn::Error::new_spanned(&condition.path, "expected a top-level field")
                })?;
                let Expr::Lit(syn::ExprLit {
                    lit: Lit::Bool(value),
                    ..
                }) = &condition.value
                else {
                    return Err(syn::Error::new_spanned(
                        condition.value,
                        "expected a Boolean literal",
                    ));
                };
                once(&mut filter, (name.to_string(), value.value), &part)?;
            } else if part.path().is_ident("fields") {
                once(&mut names, fields(&part)?, &part)?;
            } else if part.path().is_ident("field") {
                once(&mut names, vec![text(&part)?], &part)?;
            } else if matches!(&part, Meta::Path(path) if path.is_ident("unique")) && !unique {
                unique = true;
            } else if matches!(&part, Meta::Path(path) if path.is_ident("present_only"))
                && !present_only
            {
                present_only = true;
            } else {
                return Err(syn::Error::new_spanned(
                    part,
                    "unsupported or duplicate index option",
                ));
            }
        }
        let fields = names.ok_or_else(|| syn::Error::new_spanned(meta, "index requires fields"))?;
        Ok(Self {
            reference,
            name: index_name.unwrap_or_else(|| fields.join(",")),
            fields,
            unique,
            present_only,
            filter,
        })
    }
}

// Supply Serde through ic-db even in schema crates without a direct serde dependency.
fn schema_attrs(attrs: &[syn::Attribute]) -> syn::Result<Tokens> {
    let mut serialize = true;
    let mut deserialize = true;
    let mut supply_crate = true;
    for attr in attrs {
        if attr.path().is_ident("derive") {
            for path in
                attr.parse_args_with(Punctuated::<syn::Path, Token![,]>::parse_terminated)?
            {
                if let Some(name) = path.segments.last() {
                    serialize &= name.ident != "Serialize";
                    deserialize &= name.ident != "Deserialize";
                }
            }
        } else if attr.path().is_ident("serde") {
            supply_crate &= !meta_items(&attr.meta)?
                .iter()
                .any(|m| m.path().is_ident("crate"));
        }
    }
    let ser = serialize.then(|| quote!(#[derive(::ic_db::__private::serde::Serialize)]));
    let de = deserialize.then(|| quote!(#[derive(::ic_db::__private::serde::Deserialize)]));
    let path = (supply_crate && (serialize || deserialize))
        .then(|| quote!(#[serde(crate = "::ic_db::__private::serde")]));

    Ok(quote!(#ser #de #(#attrs)* #path))
}

fn metas(tokens: Tokens) -> syn::Result<Vec<Meta>> {
    Ok(Punctuated::<Meta, Token![,]>::parse_terminated
        .parse2(tokens)?
        .into_iter()
        .collect())
}

fn timestamp_fields(meta: &Meta) -> syn::Result<&'static [field::Management]> {
    if let Meta::Path(_) = meta {
        return Ok(&field::Management::BOTH);
    }
    if let Meta::List(list) = meta {
        let name = list.parse_args::<syn::Ident>()?;
        if let Some(role) = field::Management::named(&name.to_string()) {
            return Ok(std::slice::from_ref(role));
        }
    }
    Err(syn::Error::new_spanned(
        meta,
        "expected timestamps, timestamps(created_at), or timestamps(updated_at)",
    ))
}

fn meta_items(meta: &Meta) -> syn::Result<Vec<Meta>> {
    match meta {
        Meta::List(value) => metas(value.tokens.clone()),
        _ => Err(syn::Error::new_spanned(meta, "expected attribute list")),
    }
}

fn literal(meta: &Meta) -> syn::Result<&Lit> {
    if let Meta::NameValue(value) = meta
        && let Expr::Lit(value) = &value.value
    {
        return Ok(&value.lit);
    }

    Err(syn::Error::new_spanned(meta, "expected literal value"))
}

fn quoted_byte_count(s: &syn::LitStr) -> Option<u32> {
    let size = s.value();
    let size = size.trim();
    let (amount, multiplier) = if let Some(amount) = size.strip_suffix("KiB") {
        (amount, 1024)
    } else {
        (size.strip_suffix("KB")?, 1000)
    };
    amount
        .trim_end()
        .parse::<u32>()
        .ok()
        .and_then(|n| n.checked_mul(multiplier))
}

// Normalize authored sizes before emitting schema metadata or codec limits.
fn byte_limit(meta: &Meta, minimum: u32) -> syn::Result<u32> {
    let invalid = || {
        syn::Error::new_spanned(
            meta,
            "expected integer bytes or a size such as \"30 KB\" or \"64 KiB\"",
        )
    };
    let bytes = match literal(meta)? {
        Lit::Int(n)
            if n.suffix().is_empty()
                || n.suffix().strip_prefix(['u', 'i']).is_some_and(|width| {
                    matches!(width, "8" | "16" | "32" | "64" | "128" | "size")
                }) =>
        {
            n.base10_parse::<u32>()?
        }
        Lit::Str(s) => quoted_byte_count(s).ok_or_else(invalid)?,
        _ => return Err(invalid()),
    };
    if !(minimum..=131072).contains(&bytes) {
        return Err(syn::Error::new_spanned(
            meta,
            format!("byte limit must be {minimum}..=131072 bytes"),
        ));
    }
    Ok(bytes)
}

fn text(meta: &Meta) -> syn::Result<String> {
    if let Lit::Str(value) = literal(meta)? {
        return Ok(value.value());
    }

    Err(syn::Error::new_spanned(meta, "expected a string"))
}

fn once<T>(slot: &mut Option<T>, value: T, meta: &Meta) -> syn::Result<()> {
    if slot.replace(value).is_some() {
        return Err(syn::Error::new_spanned(meta, "duplicate attribute"));
    }

    Ok(())
}

fn fields(meta: &Meta) -> syn::Result<Vec<String>> {
    if let Meta::NameValue(value) = meta
        && let Expr::Array(values) = &value.value
    {
        return values
            .elems
            .iter()
            .map(|value| {
                if let Expr::Lit(value) = value
                    && let Lit::Str(value) = &value.lit
                {
                    return Ok(value.value());
                }

                Err(syn::Error::new_spanned(value, "expected field name"))
            })
            .collect();
    }

    Err(syn::Error::new_spanned(
        meta,
        "expected an array of field names",
    ))
}

fn declaration_name(name: Option<String>, ident: &syn::Ident, kind: &str) -> syn::Result<String> {
    let name = name.unwrap_or_else(|| ident.to_string());
    if !(1..=64).contains(&name.len()) {
        return Err(syn::Error::new_spanned(
            ident,
            format!("{kind} name must contain 1..64 UTF-8 bytes"),
        ));
    }

    Ok(name)
}

fn entity_name(
    local: Option<String>,
    namespace: Option<String>,
    ident: &syn::Ident,
) -> syn::Result<String> {
    let fail = |message| syn::Error::new_spanned(ident, message);
    let logical_name = declaration_name(local, ident, "entity")?;
    if logical_name.contains('.') {
        return Err(fail(
            "entity name cannot contain a dot; declare its namespace separately",
        ));
    }
    if let Some(namespace) = namespace {
        if namespace.is_empty() || namespace.contains('.') {
            return Err(fail("namespace must be one nonempty name without dots"));
        }
        let qualified = format!("{namespace}.{logical_name}");
        if qualified.len() > 64 {
            return Err(fail("qualified entity name exceeds 64 UTF-8 bytes"));
        }
        Ok(qualified)
    } else {
        Ok(logical_name)
    }
}

fn declaration(item: Tokens, kind: &str) -> syn::Result<ItemStruct> {
    let item: ItemStruct = syn::parse2(item)?;
    if !matches!(&item.fields, syn::Fields::Named(fields) if fields.named.is_empty())
        || !item.generics.params.is_empty()
        || item.generics.where_clause.is_some()
    {
        return Err(syn::Error::new_spanned(
            &item,
            format!("{kind} requires an empty, nongeneric struct body without a where clause"),
        ));
    }

    Ok(item)
}

fn field_constants(fields: &[Field], owner: &syn::Ident) -> syn::Result<Vec<Tokens>> {
    let mut constant_names = BTreeSet::new();
    let mut field_constants = Vec::with_capacity(fields.len());
    for field in fields {
        let source = &field.name;
        let constant = source
            .strip_prefix("r#")
            .unwrap_or(source)
            .to_ascii_uppercase();
        if !constant_names.insert(constant.clone()) {
            return Err(syn::Error::new_spanned(
                owner,
                format!("fields generate the same associated constant `{constant}`"),
            ));
        }
        let ident = syn::parse_str::<syn::Ident>(&constant)?;
        let doc = format!("Logical field name `{source}` for fluent queries.");
        field_constants.push(quote! { #[doc = #doc] pub const #ident: &'static str = #source; });
    }
    Ok(field_constants)
}

struct EntityDeclaration {
    logical_name: String,
    store: syn::Path,
    primary: Vec<String>,
    auto_increment: bool,
    max_row_bytes: Option<usize>,
    authored: Vec<Field>,
    indexes: Vec<Index>,
}

impl EntityDeclaration {
    fn parse(args: Tokens, ident: &syn::Ident) -> syn::Result<Self> {
        let mut logical_name = None;
        let mut namespace = None;
        let mut primary = None;
        let mut auto_increment = None;
        let mut max_row_bytes = None;
        let mut store = None;
        let mut authored = None;
        let mut timestamps = None;
        let mut indexes = Vec::new();
        for meta in metas(args)? {
            if meta.path().is_ident("name") {
                once(&mut logical_name, text(&meta)?, &meta)?;
            } else if meta.path().is_ident("namespace") {
                once(&mut namespace, text(&meta)?, &meta)?;
            } else if meta.path().is_ident("store") {
                once(&mut store, owner_path(&meta)?, &meta)?;
            } else if meta.path().is_ident("timestamps") {
                once(&mut timestamps, timestamp_fields(&meta)?, &meta)?;
            } else if meta.path().is_ident("max_row_bytes") {
                let limit = byte_limit(&meta, 1)? as usize;
                once(&mut max_row_bytes, limit, &meta)?;
            } else if meta.path().is_ident("pk") {
                let mut key = None;
                for part in meta_items(&meta)? {
                    if part.path().is_ident("field") {
                        once(&mut key, vec![text(&part)?], &part)?;
                    } else if part.path().is_ident("fields") {
                        once(&mut key, fields(&part)?, &part)?;
                    } else if matches!(&part, Meta::Path(path) if path.is_ident("auto_increment")) {
                        once(&mut auto_increment, (), &part)?;
                    } else {
                        return Err(syn::Error::new_spanned(
                            part,
                            "pk accepts field, or fields with up to four required names; auto_increment requires one integer field",
                        ));
                    }
                }
                let key = key
                    .ok_or_else(|| syn::Error::new_spanned(&meta, "pk requires field or fields"))?;
                once(&mut primary, key, &meta)?;
            } else if meta.path().is_ident("fields") {
                once(&mut authored, Field::parse_all(&meta)?, &meta)?;
            } else if meta.path().is_ident("index") {
                indexes.push(Index::parse(&meta)?);
            } else {
                return Err(syn::Error::new_spanned(meta, "unsupported entity option"));
            }
        }
        let fail = |message| syn::Error::new_spanned(ident, message);
        let logical_name = entity_name(logical_name, namespace, ident)?;
        let store = store.ok_or_else(|| fail("entity requires store = StoreType"))?;
        let primary = primary.ok_or_else(|| fail("entity requires pk"))?;
        let mut authored = authored.ok_or_else(|| fail("entity requires fields"))?;
        for &role in timestamps.unwrap_or_default() {
            authored.push(Field {
                managed: Some(role),
                ..Field::nested(
                    role.name(),
                    field::Kind::Scalar(field::Scalar::Timestamp),
                    false,
                    None,
                )
            });
        }
        Ok(Self {
            logical_name,
            store,
            primary,
            auto_increment: auto_increment.is_some(),
            max_row_bytes,
            authored,
            indexes,
        })
    }
}

fn expand(args: Tokens, item: Tokens) -> syn::Result<Tokens> {
    let item = declaration(item, "entity")?;
    let EntityDeclaration {
        logical_name,
        store,
        primary,
        auto_increment,
        max_row_bytes,
        mut authored,
        mut indexes,
    } = EntityDeclaration::parse(args, &item.ident)?;
    let fail = |message| syn::Error::new_spanned(&item.ident, message);
    let names: BTreeSet<_> = authored.iter().map(|field| &field.name).collect();
    if names.len() != authored.len()
        || authored.is_empty()
        || authored.len() > 32
        || !(1..=4).contains(&primary.len())
        || primary.iter().any(|key| !names.contains(key))
        || primary
            .iter()
            .enumerate()
            .any(|(i, name)| primary[..i].contains(name))
        || authored.iter().any(|field| field.name.len() > 64)
    {
        return Err(fail(
            "invalid, duplicate or excessive fields/primary key (1..32 fields)",
        ));
    }
    let field_ids: Vec<syn::Ident> = authored
        .iter()
        .map(|field| syn::parse_str(&field.name))
        .collect::<syn::Result<_>>()?;
    let field_constants = field_constants(&authored, &item.ident)?;
    let mut scalar_key = quote!(None);
    let mut components = Vec::new();
    for component in &primary {
        let (field, id) = authored.iter().zip(&field_ids)
            .find(|(field, _)| &field.name == component && field.required_key(primary.len() > 1))
            .ok_or_else(|| fail("primary keys require supported, required scalar fields; compound keys also accept unit enums and Timestamp"))?;
        if field.default.is_some() || field.managed.is_some() {
            return Err(fail(
                "primary key components must be supplied and cannot have an insert default or managed timestamp",
            ));
        }
        if auto_increment
            && (primary.len() != 1
                || !matches!(field.kind, field::Kind::Integer(i) if !i.signed && matches!(i.bits, 32 | 64)))
        {
            return Err(fail(
                "auto_increment requires a primitive Nat32 or Nat64 primary key",
            ));
        }
        if primary.len() == 1 {
            let kind = field.type_description();
            scalar_key = quote!(Some((#component, #kind)));
        }
        components.push((
            id,
            field.rust_type(),
            matches!(field.kind, field::Kind::Named(_, false)),
        ));
    }
    let (key_type, key_expr, key_declaration) = if components.len() > 1 {
        let ids: Vec<_> = components.iter().map(|(id, _, _)| id).collect();
        let types = components.iter().map(|(_, ty, _)| ty);
        let hashes = components.iter().map(|(id, _, named)| {
            if *named {
                quote!(::core::hash::Hash::hash(&(self.#id as u8), state);)
            } else {
                quote!(::core::hash::Hash::hash(&self.#id, state);)
            }
        });
        let key = quote::format_ident!("{}Key", item.ident);
        let entity = &item.ident;
        let vis = &item.vis;
        (
            quote!(#key),
            quote!(#key { #(#ids: self.#ids),* }),
            quote! {
                #[doc = "Ordered primary key."]
                #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, ::ic_db::__private::serde::Serialize, ::ic_db::__private::serde::Deserialize)]
                #[serde(crate = "::ic_db::__private::serde")]
                #vis struct #key {
                    #(#[doc = "Primary key component in declaration order."] pub #ids: #types,)*
                }
                impl ::core::hash::Hash for #key {
                    fn hash<H: ::core::hash::Hasher>(&self, state: &mut H) { #(#hashes)* }
                }
                impl ::ic_db::__private::KeySealed for #key {}
                impl ::ic_db::PrimaryKey for #key {
                    fn into_row_key(self) -> ::ic_db::__private::RowKey {
                        [#(self.#ids.into()),*].into()
                    }
                    fn from_row_key(key: ::ic_db::__private::RowKey) -> Result<Self, ::ic_db::Error> {
                        let [#(#ids),*] = key.components() else { return Err(::ic_db::Error::Corrupt); };
                        Ok(Self { #(#ids: (*#ids).try_into()?),* })
                    }
                }
                impl From<#key> for ::ic_db::Id<#entity> {
                    fn from(value: #key) -> Self { Self::from_key(value) }
                }
            },
        )
    } else {
        let (id, ty, _) = &components[0];
        (quote!(#ty), quote!(self.#id), quote!())
    };
    indexes.sort_by(|left, right| left.name.cmp(&right.name));
    if indexes.len() > 8
        || indexes.windows(2).any(|pair| pair[0].name == pair[1].name)
        || indexes
            .iter()
            .any(|index| index.name.is_empty() || index.name.len() > 64)
    {
        return Err(fail(
            "indexes require distinct names of 1..64 bytes (maximum eight); use name to disambiguate",
        ));
    }
    let mut compound_targets = Vec::new();
    let mut descriptions = Vec::new();
    let mut encoded_indexes = Vec::new();
    for field in &mut authored {
        if let Some(reference) = &mut field.reference {
            let field::ReferenceKind::Strong { index: selected } = &mut reference.kind else {
                continue;
            };
            if field.many.is_some() {
                if selected.is_some() {
                    return Err(fail("list references maintain their own reverse index"));
                }
                *selected = Some(field.name.clone());
                continue;
            }
            let path = reference.member.as_ref().map_or_else(
                || field.name.clone(),
                |member| format!("{}.{member}", field.name),
            );
            if primary.first() == Some(&path) {
                if selected.is_some() {
                    return Err(fail(&format!(
                        "reference {}.{} uses the primary key; remove `index` from `references`",
                        item.ident, field.name
                    )));
                }
                continue;
            }
            let candidates: Vec<_> = indexes
                .iter()
                .filter(|index| {
                    !index.present_only
                        && index.filter.is_none()
                        && index.fields.first() == Some(&path)
                })
                .map(|index| index.name.as_str())
                .collect();
            match (selected.as_deref(), candidates.as_slice()) {
                (Some(name), _) if candidates.contains(&name) => {}
                (None, [name]) => *selected = Some((*name).to_owned()),
                (requested, eligible) => {
                    let reason = match requested {
                        Some(name) => format!("cannot use index {name:?}"),
                        None => "requires one matching index".to_owned(),
                    };
                    let hint = if eligible.is_empty() {
                        format!("declare an unfiltered index beginning with {:?}", path)
                    } else {
                        format!("select one with `index = ...` from {eligible:?}")
                    };
                    return Err(fail(&format!(
                        "reference {}.{} {reason}; {hint}",
                        item.ident, field.name
                    )));
                }
            }
        }
    }
    let named_fields = || authored.iter().zip(&field_ids);
    let mut unique_keys = unique::Keys::default();
    for index in indexes {
        let index_name = &index.name;
        let unique = index.unique;
        let present_only = index.present_only;
        let names = &index.fields;
        let mut filter_schema = quote!(None);
        let mut membership = None;
        if let Some((field, expected)) = &index.filter {
            let (_, ident) = named_fields()
                .find(|(f, _)| {
                    f.name == *field
                        && !f.optional
                        && f.many.is_none()
                        && matches!(f.kind, field::Kind::Bool)
                })
                .ok_or_else(|| fail("index filter requires a required primitive Bool field"))?;
            if unique || names.iter().any(|name| name.contains('.')) {
                return Err(fail(
                    "filtered indexes require nonunique top-level key fields",
                ));
            }
            filter_schema = quote!(Some((#field, #expected)));
            membership = Some(if *expected {
                quote!(row.#ident)
            } else {
                quote!(!row.#ident)
            });
        }
        let reference = match &index.reference {
            None => quote!(None),
            Some(target) => {
                if !(2..=4).contains(&names.len())
                    || index.filter.is_some()
                    || present_only
                    || !names.iter().all(|name| {
                        authored
                            .iter()
                            .any(|f| f.name == *name && f.required_key(true))
                    })
                {
                    return Err(fail(
                        "a compound reference requires an unfiltered index over two to four required key fields",
                    ));
                }
                compound_targets.push(target.clone());
                quote!(Some(<#target as ::ic_db::__private::ReferenceTarget>::NAME))
            }
        };
        descriptions.push(quote! { ::ic_db::IndexSchema { id: ::ic_db::__private::handle(#index_name), name: #index_name, fields: &[#(#names),*], unique: #unique, present_only: #present_only, filter: #filter_schema, reference: #reference } });
        if let [path] = index.fields.as_slice()
            && let Some((parent, member)) = path.split_once('.')
        {
            let (parent_field, parent) = named_fields()
                .find(|(field, _)| field.name == parent)
                .ok_or_else(|| fail("unknown record-member index parent"))?;
            if index.unique || index.present_only {
                return Err(fail(
                    "a record-member index requires one scalar member and cannot be unique or present-only",
                ));
            }
            let optional = parent_field.optional;
            let member: syn::Ident = syn::parse_str(member)?;
            let component = quote! {{
                let (member, optional) = (&parent.#member).__ic_db_member_presence();
                ::ic_db::__private::IndexComponent { value: member.map(|value| (*value).__ic_db_member_operand()).into(), optional: #optional || optional }
            }};
            let component = if optional {
                quote! { row.#parent.as_ref().map_or(::ic_db::__private::IndexComponent { value: ::ic_db::IndexValue::Absent, optional: true }, |parent| #component) }
            } else {
                quote! {{ let parent = &row.#parent; #component }}
            };
            encoded_indexes.push(quote! {{
                use ::ic_db::__private::{MemberOperand as _, MemberPresence as _};
                ::ic_db::__private::encode_index(&[#component], false)
            }});
            continue;
        }
        let invalid_components =
            || fail("index requires 1..4 distinct supported scalar or unit-enum fields");
        let unique_fields: BTreeSet<_> = index.fields.iter().collect();
        if index.fields.is_empty()
            || index.fields.len() > 4
            || unique_fields.len() != index.fields.len()
        {
            return Err(invalid_components());
        }
        let components = index
            .fields
            .iter()
            .map(|name| {
                named_fields()
                    .find(|(f, _)| &f.name == name && f.many.is_none())
                    .ok_or_else(invalid_components)
            })
            .collect::<syn::Result<Vec<_>>>()?;
        let has_optional = components.iter().any(|(field, _)| field.optional);
        if present_only != (unique && has_optional) {
            return Err(fail(
                "optional unique indexes require present_only; present_only requires uniqueness and an optional component",
            ));
        }
        let operands = components.iter().map(|(field, ident)| {
            let value = field.index_value(ident);
            let optional = field.optional;

            quote!(::ic_db::__private::IndexComponent { value: #value, optional: #optional })
        });
        if unique {
            unique_keys.add(&item, index_name, &components);
        }
        let encoded = quote!(::ic_db::__private::encode_index(&[#(#operands),*], #present_only));
        encoded_indexes.push(match membership {
            Some(condition) => quote!(if #condition { #encoded } else { None }),
            None => encoded,
        });
    }
    let lookup_keys = unique_keys.declarations;
    let name = &item.ident;
    let attrs = crate::schema_attrs(&item.attrs)?;
    let visibility = &item.vis;
    let mut ordered: Vec<_> = named_fields().collect();
    ordered.sort_by_key(|(field, _)| &field.name);
    let ordered_ids: Vec<_> = ordered.iter().map(|(_, id)| id).collect();
    let declaration_order = authored.iter().map(|field| {
        ordered
            .binary_search_by_key(&&field.name, |(field, _)| &field.name)
            .expect("authored field in canonical order") as u8
    });
    let columns = quote::format_ident!("__IcDb{}Columns", name);
    let column_types = ordered.iter().map(|(field, _)| field.rust_type());
    let column_positions = (0..ordered.len()).map(|position| position as u8);
    let (writes, reads) = field::codecs(ordered.iter().copied());
    let nested_writes: Vec<_> = ordered
        .iter()
        .zip(&writes)
        .filter(|((f, _), _)| f.many.is_some() || matches!(f.kind, field::Kind::Named(..)))
        .map(|(_, write)| write)
        .collect();
    let nested_validation = if nested_writes.is_empty() {
        quote!()
    } else {
        quote! { let mut writer = ::ic_db::__private::Encoder::for_entity(<Self as ::ic_db::Entity>::SCHEMA); #(#nested_writes)* }
    };
    let authored_types: Vec<_> = authored.iter().map(Field::rust_type).collect();
    let descriptions_fields: Vec<_> = ordered
        .iter()
        .map(|(field, _)| field.description())
        .collect();
    let validations: Vec<_> = authored
        .iter()
        .zip(&field_ids)
        .map(|(field, id)| field.validation(id))
        .collect();
    let insert_input = insert::emit(&item, named_fields(), &primary, auto_increment);
    let mut managed_fields = [None, None];
    for (field, id) in authored.iter().zip(&field_ids) {
        if let Some(policy) = field.managed {
            let slot = usize::from(policy == field::Management::UpdatedAt);
            let timestamp = if matches!(field.kind, field::Kind::Named(..)) {
                quote!(#id.0)
            } else {
                quote!(#id)
            };
            if managed_fields[slot].replace(timestamp).is_some() {
                return Err(syn::Error::new_spanned(
                    id,
                    "each managed timestamp role may appear once per entity",
                ));
            }
        }
    }
    let managed_check = |owner: Tokens| {
        if managed_fields.iter().all(Option::is_none) {
            return quote!();
        }
        let values = managed_fields.iter().map(|field| {
            field
                .as_ref()
                .map_or_else(|| quote!(None), |field| quote!(Some(#owner.#field)))
        });

        quote!(::ic_db::__private::validate_managed_order([#(#values),*])?;)
    };
    let max_row_bytes = max_row_bytes.map_or_else(
        || quote!(::ic_db::__private::DEFAULT_ROW_BYTES),
        |limit| quote!(#limit),
    );
    let membership = membership(name);
    let reference_checks = authored.iter().filter_map(|field| {
        let reference = field.reference.as_ref()?;
        let target = &reference.target;
        if matches!(reference.kind, field::ReferenceKind::Weak) {
            return Some(quote! {
                { fn same_canister<S: ::ic_db::Store<Canister = <#store as ::ic_db::Store>::Canister>>() {}
                  let _ = same_canister::<<#target as ::ic_db::Entity>::Store>; }
            });
        }
        Some(quote! {
            { fn same_store<T: ::ic_db::Entity<Store = #store>>() {} let _ = same_store::<#target>; }
        })
    });
    let list_links = named_fields().filter(|(f, _)| f.reference.as_ref().is_some_and(|r| matches!(r.kind, field::ReferenceKind::Strong { .. })) && f.many.is_some()).map(|(f, ident)| {
        let logical = &f.name;
        let items = if f.optional { quote!(row.#ident.iter().flatten()) } else { quote!(row.#ident.iter()) };
        quote!(links.extend(#items.map(|key| (::ic_db::__private::handle(#logical), ::ic_db::PrimaryKey::into_row_key(*key))));)
    }).collect::<Vec<_>>();
    let links = if list_links.is_empty() {
        quote!(::std::vec::Vec::new())
    } else {
        quote!({ let mut links = ::std::vec::Vec::new(); #(#list_links)* links })
    };
    let validate_managed = managed_check(quote!(self));
    let decode_managed = managed_check(quote!(row));

    Ok(quote! {
        #key_declaration
        #insert_input
        #(#lookup_keys)*
        #attrs
        #[derive(Clone, Debug, PartialEq, Eq)]
        #visibility struct #name { #(#[doc = "Authored stored field."] pub #field_ids: #authored_types,)* }

        const _: () = {
            #[doc(hidden)]
            #visibility struct #columns {
                #(pub #ordered_ids: ::ic_db::Column<#name, #column_types>,)*
            }
            impl ::ic_db::SelectColumns for #name {
                type Columns = #columns;
                const COLUMNS: #columns = #columns {
                    #(#ordered_ids: ::ic_db::Column::new(#column_positions, |reader| #reads),)*
                };
            }
        };

        impl #name { #(#field_constants)* }

        impl ::ic_db::Entity for #name {
            const FIELD_ORDER: &'static [u8] = &[#(#declaration_order),*];
            type Store = #store;
            type Key = #key_type;
            fn declaration_path() -> &'static str { #(#reference_checks)* #( { fn same_store<T: ::ic_db::Entity<Store = #store>>() {} let _ = same_store::<#compound_targets>; } )* concat!(module_path!(), "::", stringify!(#name)) }
            const SCHEMA: &'static ::ic_db::EntitySchema = &::ic_db::EntitySchema {
                max_row_bytes: #max_row_bytes, id: ::ic_db::__private::handle(#logical_name), name: #logical_name, fields: &[#(#descriptions_fields),*], primary_key: &[#(#primary),*], auto_increment: #auto_increment,
                indexes: &[#(#descriptions),*],
            };
            fn key(&self) -> Self::Key { #key_expr }

            fn __row_info(&self) -> ::ic_db::__private::RowInfo {
                let row = self;

                ::ic_db::__private::RowInfo {
                    key: ::ic_db::PrimaryKey::into_row_key(<Self as ::ic_db::Entity>::key(row)),
                    list_links: #links, indexes: ::std::vec![#(#encoded_indexes),*]
                }
            }

            fn validate(&self) -> Result<(), ::ic_db::Error> {
                #validate_managed
                #(#validations)*
                #nested_validation

                Ok(())
            }

            fn encode(&self) -> Result<::std::vec::Vec<u8>, ::ic_db::Error> {
                #validate_managed
                let mut writer = ::ic_db::__private::Encoder::for_entity(<Self as ::ic_db::Entity>::SCHEMA);
                #(#writes)*

                Ok(writer.finish())
            }

            fn decode(bytes: &[u8]) -> Result<Self, ::ic_db::Error> {
                let mut reader = ::ic_db::__private::Decoder::for_entity(bytes, <Self as ::ic_db::Entity>::SCHEMA)?;
                let row = Self { #(#ordered_ids: (#reads)?,)* };
                reader.finish()?;
                #decode_managed

                Ok(row)
            }
        }

        impl ::ic_db::__private::ReferenceTarget for #name {
            const NAME: &'static str = #logical_name;
            const SCALAR_KEY: Option<(&'static str, ::ic_db::FieldType)> = #scalar_key;
        }

        #membership
        ::ic_db::__register_schema!(#name);
    })
}
