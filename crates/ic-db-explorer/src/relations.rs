//! Relation contract shared by the local server and its bundled qualification fixture.
//! Decimal strings preserve all 64-bit values when the server returns JSON.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct EntryRow {
    pub id: String,
    pub category: String,
    pub amount: String,
}

#[derive(Serialize, Deserialize)]
pub struct DocumentRow {
    pub id: String,
    pub entry_id: String,
    pub title: String,
    pub note: Option<String>,
    pub published: bool,
    pub score: String,
    pub previous_score: Option<String>,
    pub priority: Option<String>,
    pub entry: Option<EntryRow>,
}

#[derive(Serialize, Deserialize)]
pub struct DocumentPage {
    pub rows: Vec<DocumentRow>,
    pub next: Option<Vec<u8>>,
}

#[derive(Serialize, Deserialize)]
pub struct Documents {
    pub entry_id: Option<u64>,
    pub after: Option<Vec<u8>>,
    pub take: u8,
    pub include_entry: bool,
}
