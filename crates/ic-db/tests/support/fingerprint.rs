//! Display independently recorded schema fingerprints for comparison.

/// Compare the schema fingerprint with an independently recorded hex value.
///
/// # Panics
/// Panics when the fingerprints differ.
#[track_caller]
pub fn check(actual: [u8; 32], expected: &str) {
    assert_eq!(actual.map(|byte| format!("{byte:02x}")).concat(), expected);
}
