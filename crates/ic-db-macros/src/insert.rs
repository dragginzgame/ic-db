//! Typed omission at the construction boundary; no second mutation executor.

use super::field::{Field, Kind};
use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::{Expr, ItemStruct, Lit, Meta};

pub(super) enum Literal {
    Nat(u128),
    Int(i128),
    Bool(bool),
    Text(String),
    Blob(Vec<u8>),
}

impl Literal {
    pub fn parse(meta: &Meta, kind: &Kind, many: Option<u32>) -> syn::Result<Self> {
        let fail = || {
            syn::Error::new_spanned(
                meta,
                "default requires an in-range unsuffixed integer, Bool, bounded Text string or Blob byte-string literal matching the field; other default types are not implemented",
            )
        };
        if many.is_some() {
            return Err(fail());
        }
        let Meta::NameValue(value) = meta else {
            return Err(fail());
        };
        let (literal, negative) = match &value.value {
            Expr::Lit(value) => (&value.lit, false),
            Expr::Unary(value) if matches!(value.op, syn::UnOp::Neg(_)) => {
                let Expr::Lit(value) = value.expr.as_ref() else {
                    return Err(fail());
                };

                (&value.lit, true)
            }
            _ => return Err(fail()),
        };
        match (kind, literal, negative) {
            (Kind::Bool, Lit::Bool(value), false) => return Ok(Self::Bool(value.value)),
            (Kind::Text(max), Lit::Str(value), false) if value.value().len() <= *max as usize => {
                return Ok(Self::Text(value.value()));
            }
            (Kind::Blob(max), Lit::ByteStr(value), false)
                if value.value().len() <= *max as usize =>
            {
                return Ok(Self::Blob(value.value()));
            }
            _ => {}
        }
        let Lit::Int(value) = literal else {
            return Err(fail());
        };
        if !value.suffix().is_empty() {
            return Err(fail());
        }
        // Syn may represent a negative integer inside LitInt or as unary negation.
        let digits = value.base10_digits();
        let (digits, negative) = if let Some(digits) = digits.strip_prefix('-') {
            if negative {
                return Err(fail());
            }

            (digits, true)
        } else {
            (digits, negative)
        };
        let magnitude = digits.parse::<u128>().map_err(|_| fail())?;
        let Kind::Integer(integer) = kind else {
            return Err(fail());
        };
        let bits = integer.bits;

        if integer.signed {
            let boundary = 1_u128 << (bits - 1);
            if magnitude > boundary - u128::from(!negative) {
                return Err(fail());
            }
            let value = if negative {
                if magnitude == (1_u128 << 127) {
                    i128::MIN
                } else {
                    -(magnitude as i128)
                }
            } else {
                magnitude as i128
            };

            Ok(Self::Int(value))
        } else {
            if negative || (bits < 128 && magnitude >= (1_u128 << bits)) {
                return Err(fail());
            }

            Ok(Self::Nat(magnitude))
        }
    }

    pub fn description(&self) -> TokenStream {
        match self {
            Self::Nat(v) => quote!(::ic_db::LiteralDefault::Nat(#v)),
            Self::Int(v) => quote!(::ic_db::LiteralDefault::Int(#v)),
            Self::Bool(v) => quote!(::ic_db::LiteralDefault::Bool(#v)),
            Self::Text(v) => quote!(::ic_db::LiteralDefault::Text(#v)),
            Self::Blob(v) => {
                let bytes = syn::LitByteStr::new(v, proc_macro2::Span::call_site());

                quote!(::ic_db::LiteralDefault::Blob(#bytes))
            }
        }
    }

    fn value(&self) -> TokenStream {
        match self {
            Self::Nat(v) => proc_macro2::Literal::u128_unsuffixed(*v).into_token_stream(),
            Self::Int(v) => proc_macro2::Literal::i128_unsuffixed(*v).into_token_stream(),
            Self::Bool(v) => quote!(#v),
            Self::Text(v) => quote!(::std::string::String::from(#v)),
            Self::Blob(v) => {
                let bytes = syn::LitByteStr::new(v, proc_macro2::Span::call_site());

                quote!(#bytes.to_vec())
            }
        }
    }
}

pub(super) fn emit(
    item: &ItemStruct,
    fields: &[Field],
    primary: &[String],
    auto_increment: bool,
) -> TokenStream {
    let entity = &item.ident;
    let visibility = &item.vis;
    let input = format_ident!("{}Insert", entity);
    let (ids, types): (Vec<_>, Vec<_>) = fields
        .iter()
        .filter(|field| {
            field.managed.is_none()
                && !(auto_increment && primary == std::slice::from_ref(&field.name))
        })
        .map(|field| (&field.ident, field.value.rust_type()))
        .unzip();
    let resolved = fields.iter().map(|field| {
        let id = &field.ident;
        if auto_increment && primary == std::slice::from_ref(&field.name) {
            return quote!(#id: _identity.ok_or(::ic_db::Error::ManagedField)?.try_into().map_err(|_| ::ic_db::Error::ArithmeticOverflow)?);
        }
        if field.managed.is_some() {
            let time = quote!(_time.ok_or(::ic_db::Error::MissingOperationTime)?);
            let value = match &field.value.kind {
                Kind::Named(path, false) => quote!(#path { 0: #time }),
                Kind::Named(path, true) => quote!(::std::boxed::Box::new(#path { 0: #time })),
                _ => time,
            };

            return quote!(#id: #value);
        }
        let name = &field.name;
        let omitted = match &field.default {
            Some(default) => {
                let value = default.value();

                if field.value.optional {
                    quote!(Some(#value))
                } else {
                    value
                }
            }
            None if primary == std::slice::from_ref(name)
                && matches!(field.value.kind, Kind::Scalar(crate::field::Scalar::Ulid)) =>
            {
                quote!(::ic_db::__private::insert_ulid(_time)?)
            }
            None if field.value.optional => quote!(None),
            None => quote!(return Err(::ic_db::Error::MissingField(#name))),
        };

        quote!(#id: match self.#id { Some(value) => value, None => #omitted })
    });

    let input_doc = format!(
        "\n{input}\nDistinguishes omitted fields from explicit values when inserting `{entity}`.\n"
    );

    quote! {
        #[doc = #input_doc]
        #visibility struct #input { #(#ids: Option<#types>,)* }
        impl #entity {
            #[doc = "Begin a typed insert input. Resolve it through Batch::insert_input."]
            #[must_use]
            pub fn insert() -> #input { #input { #(#ids: None,)* } }
        }
        impl #input {
            #(
                #[doc = "Supply this field explicitly, including optional absence."]
                #[must_use]
                pub fn #ids(mut self, value: #types) -> Self { self.#ids = Some(value); self }
            )*
        }
        impl ::ic_db::InsertInput for #input {
            type Entity = #entity;
            fn __into_entity(self, _time: Option<::ic_db::Timestamp>, _identity: Option<u64>) -> Result<#entity, ::ic_db::Error> {
                Ok(#entity { #(#resolved,)* })
            }
        }
    }
}
