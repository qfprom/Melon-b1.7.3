//! Writing files so that a crash or a full disk leaves the old one whole.

use std::path::{Path, PathBuf};
use std::{fs, io};

/// Replace a file, or make it. The data goes to `<name>.tmp` beside it first, which then takes its place, so the
/// file is always either the old or the new one. On failure the old one stays and the other is removed.
pub fn replace_file(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?.to_os_string();
    name.push(".tmp");
    let new: PathBuf = path.with_file_name(name);
    let done = fs::write(&new, data).and_then(|()| fs::rename(&new, path));
    if done.is_err() { let _ = fs::remove_file(&new); }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_replaced_whole_or_not_at_all() {
        let dir = std::env::temp_dir().join(format!("melon-disk-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("options.txt");
        replace_file(&file, b"one").unwrap();
        replace_file(&file, b"two").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"two");
        // The new file cannot be made here.
        fs::create_dir(dir.join("options.txt.tmp")).unwrap();
        assert!(replace_file(&file, b"three").is_err());
        assert_eq!(fs::read(&file).unwrap(), b"two");
        fs::remove_dir_all(dir).unwrap();
    }
}
