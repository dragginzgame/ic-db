//! Named scalar/unit-enum sets; field parsing and codecs retain their existing owner.

use super::{declaration, wrapped};
use proc_macro2::TokenStream;
use quote::quote;

pub(super) fn expand(args: TokenStream, item: TokenStream) -> syn::Result<TokenStream> {
    let item = declaration(item, "set")?;
    let (name, field, max) = wrapped::collection_options(args, &item.ident, "set")?;
    let ty = field.rust_type();
    let description = field.type_description();
    let (write, read) = field.codec(&quote!(value));
    let ident = item.ident;
    let visibility = item.vis;
    let attrs = crate::schema_attrs(&item.attrs)?;

    let codec = super::value_impl(
        &ident,
        &name,
        &quote!(::ic_db::TypeBody::Set { item: #description, max_items: #max }),
        &quote!(writer.set(&self.0, #max, |writer, value| { #write; Ok(()) })?),
        &quote!(reader.set(#max, |reader| #read).map(Self)),
    );

    Ok(quote! {
        #attrs
        #[derive(Clone, Debug, Default, PartialEq, Eq)]
        #visibility struct #ident(#[doc="Authored bounded set."] pub ::std::collections::BTreeSet<#ty>);
        #codec
    })
}
