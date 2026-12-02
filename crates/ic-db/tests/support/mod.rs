//! Shared storage fixtures and independent byte oracles.
pub mod fingerprint;

use ic_storage::{
    AllocationGrants, GenericAllocationPolicy, MemoryAuthority, MemoryBacking, MemoryRequest,
    MemoryRuntime, SealedDeclarationSnapshot,
};

/// Bootstrap a test runtime with the requested allocation names.
///
/// # Panics
/// Panics if the backing or allocation declarations fail storage admission.
pub fn host_with<M: MemoryBacking>(backing: M, names: &[&str]) -> MemoryRuntime<M> {
    let mut host = MemoryRuntime::new(backing).unwrap();
    let requests = names
        .iter()
        .map(|&name| MemoryRequest::new("test", name).unwrap())
        .collect();
    let req = SealedDeclarationSnapshot::new(requests).unwrap();
    let grants =
        AllocationGrants::new(vec![MemoryAuthority::new("test", "test.").unwrap()]).unwrap();
    host.bootstrap(&req, &grants, &GenericAllocationPolicy)
        .unwrap();

    host
}

/// Bootstrap the standard test allocation.
pub fn host<M: MemoryBacking>(backing: M) -> MemoryRuntime<M> {
    host_with(backing, &["test.db.v1"])
}
