//! Typed input records for complete unique index lookups.

use super::Field;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use std::collections::BTreeSet;
use syn::ItemStruct;

#[derive(Default)]
pub(super) struct Keys {
    pub declarations: Vec<TokenStream>,
    components: BTreeSet<Vec<String>>,
    names: BTreeSet<String>,
}

impl Keys {
    pub fn add(&mut self, item: &ItemStruct, index: &str, components: &[&Field]) {
        // Equivalent named indexes share a lookup shape. Indexes arrive in logical name order.
        let fields = components.iter().map(|field| field.name.clone()).collect();
        if !self.components.insert(fields) {
            return;
        }
        let entity = &item.ident;
        let mut name = format!("{entity}By");
        for (position, field) in components.iter().enumerate() {
            if position != 0 {
                name.push_str("And");
            }
            for word in field.name.trim_start_matches("r#").split('_') {
                let mut chars = word.chars();
                if let Some(first) = chars.next() {
                    name.extend(first.to_uppercase());
                    name.push_str(chars.as_str());
                }
            }
        }
        // Distinct legal field spellings can have the same Rust type capitalization.
        while !self.names.insert(name.clone()) {
            name.push('_');
        }
        let key = format_ident!("{name}");
        let vis = &item.vis;
        let ids = components.iter().map(|field| &field.ident);
        let types = components.iter().map(|field| field.value.item_type());
        let operands = components
            .iter()
            .map(|field| field.value.index_operand(&field.ident, false));
        let doc = format!("\n{key}\nNamed key for the unique index `{index}` on `{entity}`.\n");
        self.declarations.push(quote! {
            #[doc = #doc]
            #vis struct #key { #(#[doc = "Present lookup component."] pub #ids: #types,)* }
            impl ::ic_db::UniqueKey for #key {
                type Entity = #entity;
                const INDEX: &'static str = #index;
                fn components(&self) -> impl ::std::convert::AsRef<[::ic_db::IndexValue<'_>]> {
                    let row = self;
                    [#(#operands),*]
                }
            }
        });
    }
}
