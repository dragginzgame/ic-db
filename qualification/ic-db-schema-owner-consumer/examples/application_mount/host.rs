//! Stand-in for the host's admitted allocation directory. Uses only IC Storage.
use ic_storage::{
    AllocationGrants, DefaultMemoryImpl, GenericAllocationPolicy, MemoryAuthority, MemoryRequest,
    MemoryRuntime, RuntimeMemory, SealedDeclarationSnapshot, StableKey,
};
use std::error::Error;

// Deterministic IDs for this disposable installation. A real host supplies a
// fresh incarnation per installation and allocation from its lifecycle policy.
pub(super) const ALLOCATIONS: &[(&str, [u8; 16])] =
    &[("probe.account.v1", [1; 16]), ("probe.audit.v1", [2; 16])];

pub(super) struct Host {
    runtime: MemoryRuntime<DefaultMemoryImpl>,
}

impl Host {
    pub(super) fn admit(
        backing: DefaultMemoryImpl,
        allocations: &[(&str, [u8; 16])],
    ) -> Result<Self, Box<dyn Error>> {
        let requests = allocations
            .iter()
            .map(|(key, _)| MemoryRequest::new("directory", key))
            .collect::<Result<Vec<_>, _>>()?;
        let declarations = SealedDeclarationSnapshot::new(requests)?;
        let grants = AllocationGrants::new(vec![MemoryAuthority::new("directory", "probe.")?])?;
        let mut runtime = MemoryRuntime::new(backing)?;
        runtime.bootstrap(&declarations, &grants, &GenericAllocationPolicy)?;
        Ok(Self { runtime })
    }

    pub(super) fn lease(
        &self,
        key: &str,
    ) -> Result<RuntimeMemory<DefaultMemoryImpl>, Box<dyn Error>> {
        Ok(self.runtime.open_memory(&StableKey::parse(key)?)?)
    }
}

pub(super) fn install_incarnation(key: &str) -> Result<[u8; 16], Box<dyn Error>> {
    ALLOCATIONS
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, id)| *id)
        .ok_or_else(|| format!("no install identity for {key}").into())
}
