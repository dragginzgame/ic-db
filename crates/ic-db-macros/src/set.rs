//! Named scalar/unit-enum sets; field parsing and codecs retain their existing owner.

use super::{
    declaration,
    field::{Field, parse_max_items},
    wrapped::{WrapperOptions, options},
};
use proc_macro2::TokenStream;
use quote::quote;

pub(super) fn expand(args: TokenStream, item: TokenStream) -> syn::Result<TokenStream> {
    let item = declaration(item, "set")?;
    let WrapperOptions {
        name,
        kind,
        extra: max,
    } = options(args, &item.ident, "set", "max_items", parse_max_items)?;
    let max = max.ok_or_else(|| syn::Error::new_spanned(&item.ident, "set requires max_items"))?;
    let field = Field::nested("item", kind, false, None);
    let ty = field.rust_type();
    let description = field.type_description();
    let write = field.encode_with(&quote!(value));
    let read = field.read_result();
    let ident = item.ident;
    let visibility = item.vis;
    let attrs = crate::schema_attrs(&item.attrs)?;

    let codec = super::wrapped::value_impl(
        &ident,
        &name,
        &quote!(::ic_db::TypeBody::Set { item: #description, max_items: #max }),
        &quote!(writer.set(&self.0, #max, |writer, value| { #write; Ok(()) })?),
        &quote!(reader.set(#max, |reader| #read)),
    );

    Ok(quote! {
        #attrs
        #[derive(Clone, Debug, Default, PartialEq, Eq)]
        #visibility struct #ident(#[doc="Authored bounded set."] pub ::std::collections::BTreeSet<#ty>);
        #codec
    })
}
