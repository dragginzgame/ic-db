//! Resolve reverse lookups and generate matching metadata and row encoders for secondary indexes.

use super::{Field, Index, Tokens, field, unique};
use quote::quote;
use std::collections::BTreeSet;
use syn::{Ident, ItemStruct};

pub(super) fn resolve_references(
    entity: &Ident,
    fields: &mut [Field],
    primary: &[String],
    indexes: &[Index],
) -> syn::Result<()> {
    let fail = |message: &str| syn::Error::new_spanned(entity, message);
    for field in fields {
        let Some(reference) = &mut field.reference else {
            continue;
        };
        let field::ReferenceKind::Strong { index: selected } = &mut reference.kind else {
            continue;
        };
        if field.value.max_items.is_some() {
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
                    entity, field.name
                )));
            }
            continue;
        }
        let candidates: Vec<_> = indexes
            .iter()
            .filter(|index| {
                !index.present_only && index.filter.is_none() && index.fields.first() == Some(&path)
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
                    entity, field.name
                )));
            }
        }
    }
    Ok(())
}

pub(super) struct ResolvedIndex {
    pub schema: Tokens,
    pub encoded: Tokens,
}

pub(super) fn resolve(
    index: &Index,
    item: &ItemStruct,
    fields: &[Field],
    unique_keys: &mut unique::Keys,
) -> syn::Result<ResolvedIndex> {
    let fail = |message: &str| syn::Error::new_spanned(&item.ident, message);
    let index_name = &index.name;
    let unique = index.unique;
    let present_only = index.present_only;
    let names = &index.fields;
    let mut filter_schema = quote!(None);
    let mut membership = None;
    if let Some((field, expected)) = &index.filter {
        let filter_field = fields
            .iter()
            .find(|f| {
                f.name == *field
                    && !f.value.optional
                    && f.value.max_items.is_none()
                    && matches!(f.value.kind, field::Kind::Bool)
            })
            .ok_or_else(|| fail("index filter requires a required primitive Bool field"))?;
        if unique || names.iter().any(|name| name.contains('.')) {
            return Err(fail(
                "filtered indexes require nonunique top-level key fields",
            ));
        }
        let ident = &filter_field.ident;
        filter_schema = quote!(Some((#field, #expected)));
        membership = Some(if *expected {
            quote!(row.#ident)
        } else {
            quote!(!row.#ident)
        });
    }
    let encoded = if let [path] = index.fields.as_slice()
        && let Some((parent, member)) = path.split_once('.')
    {
        let parent_field = fields
            .iter()
            .find(|field| field.name == parent)
            .ok_or_else(|| fail("unknown record-member index parent"))?;
        if index.reference.is_some() {
            return Err(fail(
                "a compound reference requires an unfiltered index over two to four required key fields",
            ));
        }
        if index.unique || index.present_only {
            return Err(fail(
                "a record-member index requires one scalar member and cannot be unique or present-only",
            ));
        }
        let parent = &parent_field.ident;
        let optional = parent_field.value.optional;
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
        quote! {{
            use ::ic_db::__private::{MemberOperand as _, MemberPresence as _};
            ::ic_db::__private::encode_index(&[#component], false)
        }}
    } else {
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
                fields
                    .iter()
                    .find(|f| &f.name == name && f.value.max_items.is_none())
                    .ok_or_else(invalid_components)
            })
            .collect::<syn::Result<Vec<_>>>()?;
        if index.reference.is_some()
            && (!(2..=4).contains(&components.len())
                || index.filter.is_some()
                || present_only
                || components
                    .iter()
                    .any(|field| !field.value.required_key(true)))
        {
            return Err(fail(
                "a compound reference requires an unfiltered index over two to four required key fields",
            ));
        }
        let has_optional = components.iter().any(|field| field.value.optional);
        if present_only != (unique && has_optional) {
            return Err(fail(
                "optional unique indexes require present_only; present_only requires uniqueness and an optional component",
            ));
        }
        let operands = components.iter().map(|field| {
            let ident = &field.ident;
            let value = field.value.index_value(ident);
            let optional = field.value.optional;

            quote!(::ic_db::__private::IndexComponent { value: #value, optional: #optional })
        });
        if unique {
            unique_keys.add(item, index_name, &components);
        }
        let encoded = quote!(::ic_db::__private::encode_index(&[#(#operands),*], #present_only));
        match membership {
            Some(condition) => quote!(if #condition { #encoded } else { None }),
            None => encoded,
        }
    };
    let reference = match &index.reference {
        None => quote!(None),
        Some(target) => quote!(Some(<#target as ::ic_db::__private::ReferenceTarget>::NAME)),
    };
    let schema = quote! { ::ic_db::IndexSchema { id: ::ic_db::__private::handle(#index_name), name: #index_name, fields: &[#(#names),*], unique: #unique, present_only: #present_only, filter: #filter_schema, reference: #reference } };
    Ok(ResolvedIndex { schema, encoded })
}
