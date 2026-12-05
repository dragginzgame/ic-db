//! Validate typed ownership and emit the target roster for each canister.

use super::{Error, Registry, SelectedSchema, StoreDeclaration};
use std::{collections::BTreeMap, fmt::Write};

type Owners = (Vec<&'static str>, Vec<StoreDeclaration>);

impl Registry {
    fn ownership(&self, subtree: &str) -> Result<Owners, Error> {
        let mut canisters: Vec<_> = self
            .canisters
            .iter()
            .copied()
            .filter(|path| path.starts_with(subtree))
            .collect();
        canisters.sort_unstable();
        if canisters.is_empty() {
            return Err(Error::Ownership(format!("{subtree} declares no canisters")));
        }
        let mut stores: Vec<_> = self
            .stores
            .iter()
            .copied()
            .filter(|store| store.path.starts_with(subtree))
            .collect();
        stores.sort_unstable_by_key(|store| (store.canister, store.key, store.path));
        for store in &stores {
            if canisters.binary_search(&store.canister).is_err() {
                return Err(Error::Ownership(format!(
                    "{} names missing canister {}",
                    store.path, store.canister
                )));
            }
            ic_storage::StableKey::parse(store.key).map_err(|e| {
                Error::Ownership(format!(
                    "{} has invalid stable key {}: {e}",
                    store.path, store.key
                ))
            })?;
        }
        for [left, right] in stores.array_windows() {
            if left.canister == right.canister && left.key == right.key {
                return Err(Error::Ownership(format!(
                    "{} and {} both declare {} in {}",
                    left.path, right.path, left.key, left.canister
                )));
            }
        }
        Ok((canisters, stores))
    }

    pub(super) fn generate(
        &mut self,
        source: &str,
        module: &str,
        owned: bool,
    ) -> Result<String, Error> {
        let subtree = format!("{source}::");
        let target = format!("crate::{module}");
        if !owned
            && !self
                .nodes
                .iter()
                .any(|entity| entity.path.starts_with(&subtree))
        {
            return Err(Error::EmptyModule);
        }
        let (canisters, stores) = self.ownership(&subtree)?;
        let mut groups: Vec<_> = stores
            .into_iter()
            .map(|store| (store, Vec::new()))
            .collect();
        let mut members_by_store: BTreeMap<_, _> = groups
            .iter_mut()
            .map(|(store, members)| (store.path, members))
            .collect();
        for entity in &self.nodes {
            if let Some(path) = entity.path.strip_prefix(&subtree) {
                let members = members_by_store.get_mut(entity.store).ok_or_else(|| {
                    Error::Ownership(format!(
                        "{} names missing store {}",
                        entity.path, entity.store
                    ))
                })?;
                members.push((path, entity.schema));
            }
        }
        if !owned && groups.len() != 1 {
            return Err(Error::Ownership(format!(
                "{source} requires one local store; use the producer-owned build for multiple stores"
            )));
        }
        // Store-owned builds include the allocation's declaration path in diagnostics.
        let context = |error: Error, path: &str| {
            if owned {
                Error::Ownership(format!("{path}: {error}"))
            } else {
                error
            }
        };
        if let Some((first, _)) = groups.first() {
            self.prepare(source)
                .map_err(|error| context(error, first.path))?;
        }
        let schemas = groups
            .into_iter()
            .map(|(store, mut members)| {
                let schema = SelectedSchema::admit(source, &mut members)
                    .map_err(|error| context(error, store.path))?;
                Ok((store, schema))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let assembly = if owned {
            emit_rosters(&subtree, &target, module, canisters, &schemas)?
        } else {
            let mut code = String::new();
            schemas[0].1.emit(&mut code, &target, "");
            code
        };
        self.state = super::RegistryState::Sealed;
        Ok(assembly)
    }
}

fn emit_rosters(
    subtree: &str,
    target: &str,
    module: &str,
    canisters: Vec<&'static str>,
    schemas: &[(StoreDeclaration, SelectedSchema)],
) -> Result<String, Error> {
    let mut assembly = String::new();
    let prefix = format!("::{module}::");
    let mut members = BTreeMap::<&str, Vec<String>>::new();

    let mut include = |path: &'static str| {
        let name = path.rsplit("::").next().unwrap();
        members
            .entry(name)
            .or_default()
            .push(format!("{prefix}{path}"));
    };
    for canister in canisters {
        let canister_suffix = canister.strip_prefix(subtree).unwrap();
        include(canister_suffix);
        let mut entries = String::new();
        let canister_path = format!("{target}::{canister_suffix}");
        for (slot, (declaration, schema)) in schemas
            .iter()
            .filter(|(store, _)| store.canister == canister)
            .enumerate()
        {
            let StoreDeclaration {
                path: store, key, ..
            } = *declaration;
            let store_suffix = store.strip_prefix(subtree).unwrap();
            include(store_suffix);
            let store_path = format!("{target}::{store_suffix}");
            let mut field_orders = String::new();
            for path in &schema.paths {
                write!(
                    field_orders,
                    "<{target}::{path} as ::ic_db::Entity>::FIELD_ORDER,"
                )
                .unwrap();
                include(path);
                writeln!(
                    assembly,
                    "const _: () = {{ fn member<E: ::ic_db::Entity<Store = {store_path}>>() {{}}
                         let _ = member::<{target}::{path}>; }};"
                )
                .unwrap();
            }
            write!(assembly, "impl {store_path} {{ ").unwrap();
            schema.emit(&mut assembly, target, "pub ");
            assembly.push_str(" }\n");
            writeln!(
                assembly,
                "const _: () = {{ fn owner<S: ::ic_db::Store<Canister = {canister_path}>>() {{}}
                     let _ = owner::<{store_path}>;
                     assert!(matches!(<{store_path} as ::ic_db::Store>::KEY.as_bytes(), {:?}),
                         \"store key differs from host\"); }};",
                key.as_bytes()
            )
            .unwrap();
            writeln!(
                assembly,
                "impl ::ic_db::MountedStore for {store_path} {{ const SLOT: usize = {slot}; }}"
            )
            .unwrap();
            writeln!(entries,
                    "::ic_db::CompiledStore {{ key: <{store_path} as ::ic_db::Store>::KEY, schema: {store_path}::compiled, field_order: &[{field_orders}] }},"
                ).unwrap();
        }
        if entries.is_empty() {
            return Err(Error::Ownership(format!("{canister} owns no stores")));
        }
        writeln!(assembly,"impl ::ic_db::CompiledCanister for {canister_path} {{ const STORES: &'static [::ic_db::CompiledStore] = &[{entries}]; }}").unwrap();
    }

    println!("cargo::rustc-env=IC_DB_SCHEMA_ROOT={prefix}");
    for (name, paths) in members {
        println!(
            "cargo::rustc-env=IC_DB_SCHEMA_MEMBER_{name}={}",
            paths.join("|")
        );
    }

    Ok(assembly)
}
