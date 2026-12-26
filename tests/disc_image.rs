//! The disc image of the tests that need a real disc.

use std::path::PathBuf;

/// The file that `BODYJAR_DISC_ISO` names.
pub fn disc_image() -> PathBuf {
    let path = std::env::var_os("BODYJAR_DISC_ISO").map(PathBuf::from).expect(
        "this test needs a real disc: set BODYJAR_DISC_ISO to the image of the decrypted disc it was written for",
    );
    assert!(path.is_file(), "BODYJAR_DISC_ISO names no file: {}", path.display());
    path
}
