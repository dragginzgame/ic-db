//! Bounded one-hop reads for the local RecordsStore explorer.
use crate::{Document, Entry, console::message, open, queries::decode_cursor, runtime};
use ic_db_cli::fixture_codec::method;

use ic_db_cli::relations::{DocumentPage, DocumentRow, Documents, EntryRow};

fn entry_row(row: &Entry) -> EntryRow {
    EntryRow {
        id: row.id.to_string(),
        category: row.category.to_string(),
        amount: row.amount.to_string(),
    }
}

// explorer_entry
// Read one referenced entry by its primary key.
// guard  : private fixture frame.
// limits : one row.
#[ic_platform_runtime::query(runtime = ic_platform_runtime, name = "explorer_entry",
    guard = crate::transport::admit::<{ method::EXPLORER_ENTRY }>, decode = crate::transport::decode::<_, { method::EXPLORER_ENTRY }>,
    encode = crate::transport::encode::<_, { method::EXPLORER_ENTRY }>, max_bytes = 65_536, on_error = crate::transport::endpoint_error)]
fn explorer_entry(id: u64) -> Result<Option<EntryRow>, String> {
    open(&runtime())
        .get::<Entry>(id)
        .map(|row| row.as_ref().map(entry_row))
        .map_err(message)
}

// explorer_documents
// Resolve document and entry rows in the same canister query.
// guard  : private fixture frame.
// limits : at most 32 parent positions and one bulk lookup.
#[ic_platform_runtime::query(runtime = ic_platform_runtime, name = "explorer_documents",
    guard = crate::transport::admit::<{ method::EXPLORER_DOCUMENTS }>, decode = crate::transport::decode::<_, { method::EXPLORER_DOCUMENTS }>,
    encode = crate::transport::encode::<_, { method::EXPLORER_DOCUMENTS }>, max_bytes = 65_536, on_error = crate::transport::endpoint_error)]
fn explorer_documents(
    Documents {
        entry_id,
        after,
        take,
        include_entry,
    }: Documents,
) -> Result<DocumentPage, String> {
    if !(1..=32).contains(&take) {
        return Err("take must be between 1 and 32".into());
    }
    let db = open(&runtime());
    let cursor = decode_cursor(after.as_deref()).map_err(message)?;
    let mut query = db.query::<Document>();
    if let Some(id) = entry_id {
        query = query
            .eq(Document::ENTRY_ID, id)
            .order_by(&[Document::SCORE, Document::ID]);
    }
    let page = query
        .after(cursor.as_ref())
        .limit(usize::from(take))
        .work_limit(64)
        .fetch()
        .map_err(message)?;
    let entries = if include_entry {
        let keys: Vec<_> = page.rows.iter().map(|row| row.entry_id).collect();
        db.get_many::<Entry>(&keys).fetch().map_err(message)?
    } else {
        Vec::new()
    };
    let mut entries = entries.iter();
    let mut rows = Vec::with_capacity(page.rows.len());
    for row in page.rows {
        let entry = if include_entry {
            Some(entry_row(
                entries
                    .next()
                    .and_then(Option::as_ref)
                    .ok_or("Missing referenced entry")?,
            ))
        } else {
            None
        };
        rows.push(DocumentRow {
            id: row.id.to_string(),
            entry_id: row.entry_id.to_string(),
            title: row.title,
            note: row.note,
            published: row.published,
            score: row.score.to_string(),
            previous_score: row.previous_score.map(|n| n.to_string()),
            priority: row.priority.map(|n| n.to_string()),
            entry,
        });
    }
    Ok(DocumentPage {
        rows,
        next: page.next.map(|c| c.to_bytes()),
    })
}
