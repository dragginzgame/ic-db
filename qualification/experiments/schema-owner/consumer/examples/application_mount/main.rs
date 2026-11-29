//! Application-owned attachment of an imported schema to host-owned allocations.
mod host;

use accounts::model::{AuditEvent, AuditEventByRevision, Hub, Revision};
use host::{ALLOCATIONS, Host};
use ic_db::{CanisterSession, Database, DatabaseSession};
use ic_storage::DefaultMemoryImpl;
use std::error::Error;

#[derive(Clone, Copy)]
enum Lifecycle {
    Install,
    Reopen,
}

fn mount(host: &Host, lifecycle: Lifecycle) -> Result<CanisterSession<Hub>, Box<dyn Error>> {
    CanisterSession::try_attach(|store| {
        let lease = host.lease(store.key)?;
        let schema = (store.schema)();
        let db = match lifecycle {
            Lifecycle::Install => {
                Database::create(lease, schema, host::install_incarnation(store.key)?)
            }
            Lifecycle::Reopen => Database::open(lease, schema),
        }?;
        Ok(DatabaseSession::new(db))
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let backing = DefaultMemoryImpl::default();
    let event = AuditEvent {
        id: 42,
        revision: Revision(9),
    };
    {
        let host = Host::admit(backing.clone(), ALLOCATIONS)?;
        mount(&host, Lifecycle::Install)?.insert(&event)?;
    }

    let host = Host::admit(backing, ALLOCATIONS)?;
    let db = mount(&host, Lifecycle::Reopen)?;
    assert_eq!(db.get::<AuditEvent>(42)?, Some(event.clone()));
    assert_eq!(
        db.get_unique(&AuditEventByRevision {
            revision: Revision(9)
        })?,
        Some(event)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use accounts::model::{Accounts, hub::User};
    use ic_db::{Entity, Schema};
    use ic_storage::RuntimeOpenError;

    #[test]
    fn row_and_unique_index_reopen() -> Result<(), Box<dyn Error>> {
        main()
    }

    #[test]
    fn missing_second_lease_preserves_the_database() -> Result<(), Box<dyn Error>> {
        let backing = DefaultMemoryImpl::default();
        let event = AuditEvent {
            id: 42,
            revision: Revision(9),
        };
        {
            let host = Host::admit(backing.clone(), ALLOCATIONS)?;
            mount(&host, Lifecycle::Install)?.insert(&event)?;
        }
        {
            let host = Host::admit(backing.clone(), &ALLOCATIONS[..1])?;
            let before = backing.borrow().clone();
            let Err(error) = mount(&host, Lifecycle::Reopen) else {
                panic!("missing audit lease accepted")
            };
            assert!(matches!(error.downcast_ref::<RuntimeOpenError>(),
                Some(RuntimeOpenError::NotAdmitted(key)) if key.as_str() == "probe.audit.v1"));
            assert_eq!(*backing.borrow(), before);
            // The failed callback dropped the already-open accounts session.
            drop(host.lease("probe.account.v1")?);
        }
        let host = Host::admit(backing, ALLOCATIONS)?;
        let db = mount(&host, Lifecycle::Reopen)?;
        assert_eq!(db.get::<AuditEvent>(42)?, Some(event.clone()));
        assert_eq!(
            db.get_unique(&AuditEventByRevision {
                revision: Revision(9)
            })?,
            Some(event)
        );
        Ok(())
    }

    #[test]
    fn incompatible_second_schema_preserves_the_original_index() -> Result<(), Box<dyn Error>> {
        let backing = DefaultMemoryImpl::default();
        let event = AuditEvent {
            id: 42,
            revision: Revision(9),
        };
        // The older audit store also contained User. Its stored fingerprint differs.
        let original = Schema::new(&[AuditEvent::SCHEMA, User::SCHEMA])?;
        let host = Host::admit(backing.clone(), ALLOCATIONS)?;
        Database::create(
            host.lease("probe.account.v1")?,
            Accounts::compiled(),
            [1; 16],
        )?;
        {
            let db = Database::create(host.lease("probe.audit.v1")?, original.clone(), [2; 16])?;
            DatabaseSession::new(db).insert(&event)?;
        }
        let before = backing.borrow().clone();
        let Err(error) = mount(&host, Lifecycle::Reopen) else {
            panic!("incompatible audit schema accepted")
        };
        assert!(matches!(
            error.downcast_ref::<ic_db::Error>(),
            Some(ic_db::Error::IncompatibleSchema)
        ));
        assert_eq!(*backing.borrow(), before);
        let db = Database::open(host.lease("probe.audit.v1")?, original)?;
        assert_eq!(db.get::<AuditEvent>(42)?, Some(event.clone()));
        assert_eq!(
            db.get_unique(&AuditEventByRevision {
                revision: Revision(9)
            })?,
            Some(event)
        );
        Ok(())
    }
}
