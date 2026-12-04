//! Attribute-owned enums with unit or typed payload variants.

use super::{declaration, field::parse_value, meta_items, once, text};
use proc_macro2::TokenStream;
use quote::quote;

pub(super) fn expand(args: TokenStream, item: TokenStream) -> syn::Result<TokenStream> {
    let item = declaration(item, "enum_")?;
    let fail = |message| syn::Error::new_spanned(&item.ident, message);
    let mut name = None;
    let mut variants = Vec::new();
    for meta in crate::metas(args)? {
        if meta.path().is_ident("name") {
            once(&mut name, text(&meta)?, &meta)?;
        } else if meta.path().is_ident("variant") {
            let mut variant = None;
            let mut payload = None;
            for part in meta_items(&meta)? {
                if part.path().is_ident("name") {
                    once(&mut variant, text(&part)?, &part)?;
                } else if part.path().is_ident("value") {
                    once(&mut payload, parse_value(&part)?, &part)?;
                } else {
                    return Err(syn::Error::new_spanned(
                        part,
                        "variant accepts name and optional value",
                    ));
                }
            }
            if let Some(value) = &mut payload {
                value.resolve_self(&item.ident);
            }
            variants.push((
                variant.ok_or_else(|| fail("variant requires name"))?,
                payload,
            ));
        } else {
            return Err(syn::Error::new_spanned(meta, "expected name or variant"));
        }
    }
    let name = super::declaration_name(name, &item.ident, "enum")?;
    variants.sort_by(|a, b| a.0.cmp(&b.0));
    if variants.is_empty()
        || variants.len() > 64
        || variants.iter().any(|(n, _)| n.is_empty() || n.len() > 64)
        || variants.windows(2).any(|w| w[0].0 == w[1].0)
    {
        return Err(fail(
            "enum requires 1..64 distinct variants with names of 1..64 UTF-8 bytes",
        ));
    }
    let mut declarations = Vec::new();
    let mut descriptions = Vec::new();
    let mut writes = Vec::new();
    let mut reads = Vec::new();
    let ident = item.ident;
    let unit_only = variants.iter().all(|(_, payload)| payload.is_none());
    for (ordinal, (name, payload)) in variants.iter().enumerate() {
        let id: syn::Ident = syn::parse_str(name)?;
        let ordinal = ordinal as u8;

        if let Some(field) = payload {
            let ty = field.rust_type();
            let value = field.type_description();
            let optional = field.optional;
            let (write, read) = field.codec(&quote!(value));
            declarations.push(quote!(#[doc="Authored payload variant."] #id(#ty)));
            descriptions.push(quote!(::ic_db::VariantSchema {name:#name,payload:Some(::ic_db::ValueSchema {value:#value,optional:#optional})}));
            writes.push(quote!(Self::#id(value) => { writer.nat8(#ordinal)?; #write; }));
            reads.push(quote!(#ordinal => Ok(Self::#id((#read)?))));
        } else {
            declarations.push(quote!(#[doc="Authored unit variant."] #id));
            descriptions.push(quote!(::ic_db::VariantSchema {name:#name,payload:None}));
            if !unit_only {
                writes.push(quote!(Self::#id => writer.nat8(#ordinal)?));
            }
            reads.push(quote!(#ordinal => Ok(Self::#id)));
        }
    }
    let encode = if unit_only {
        quote!(writer.nat8(*self as u8))
    } else {
        quote!({ match self {#(#writes,)*} Ok(()) })
    };
    let copy = if unit_only {
        quote!(#[derive(Copy, PartialOrd, Ord)])
    } else {
        quote!()
    };
    let index_value = if unit_only {
        quote! {
            impl From<#ident> for ::ic_db::__private::KeyComponent {
                fn from(value: #ident) -> Self {
                    Self::unit_enum(<#ident as ::ic_db::Value>::definition(), value as u8)
                }
            }
            impl TryFrom<::ic_db::__private::KeyComponent> for #ident {
                type Error = ::ic_db::Error;
                fn try_from(value: ::ic_db::__private::KeyComponent) -> Result<Self, ::ic_db::Error> {
                    let ordinal = value.enum_ordinal(<Self as ::ic_db::Value>::definition())?;
                    match ordinal { #(#reads,)* _ => Err(::ic_db::Error::Corrupt) }
                }
            }
            impl From<&#ident> for ::ic_db::IndexValue<'_> {
                fn from(value: &#ident) -> Self {
                    Self::UnitEnum {
                        definition: <#ident as ::ic_db::Value>::definition(),
                        ordinal: *value as u8,
                    }
                }
            }
        }
    } else {
        quote!()
    };
    let visibility = item.vis;
    let attrs = crate::schema_attrs(&item.attrs)?;

    Ok(quote! {
        #attrs #copy #[derive(Clone,Debug,PartialEq,Eq)]
        #visibility enum #ident { #(#declarations,)* }
        #index_value
        impl ::ic_db::Value for #ident {
            const NAME: &'static str = #name;
            fn definition() -> &'static ::ic_db::TypeSchema {
                static DEFINITION: ::ic_db::TypeSchema = ::ic_db::TypeSchema {name:#name,body: ::ic_db::TypeBody::Enum(&[#(#descriptions),*])};
                &DEFINITION
            }

            fn encode_into(&self,writer:&mut ::ic_db::__private::Encoder) -> Result<(),::ic_db::Error> { #encode }

            fn decode_from(reader:&mut ::ic_db::__private::Decoder<'_>) -> Result<Self,::ic_db::Error> { match reader.nat8()? {#(#reads,)* _=>Err(::ic_db::Error::Corrupt)} }
        }
    })
}
