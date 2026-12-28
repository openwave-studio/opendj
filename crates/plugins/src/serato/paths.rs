//! Cross-platform drive-root discovery and native path assembly for Serato's
//! drive-less forward-slash paths (`"Dj/Playlists/track.flac"`).

use std::path::{Path, PathBuf};

/// The root (`E:\`) of the Windows drive `path` is on. Reads the text, so
/// it works on every system; `a:foo` is a file name on the others.
pub(crate) fn windows_drive_root(path: &Path) -> Option<PathBuf> {
    match *path.to_str()?.as_bytes() {
        [d, b':'] | [d, b':', b'\\' | b'/', ..] if d.is_ascii_alphabetic() => Some(PathBuf::from(
            format!("{}:\\", char::from(d.to_ascii_uppercase())),
        )),
        _ => None,
    }
}

/// The drives Serato's paths can start from, the system's first: `/` and
/// then `/Volumes` on macOS; on Windows, the fixed and removable drives.
/// Network drives are left out there, as one that is offline can hold up
/// each look for a file, and so are card readers without a card.
pub(crate) fn drive_roots() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        const DRIVE_REMOVABLE: u32 = 2;
        const DRIVE_FIXED: u32 = 3;
        const DRIVE_RAMDISK: u32 = 6;
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLogicalDrives() -> u32;
            fn GetDriveTypeW(lp_root_path_name: *const u16) -> u32;
        }
        let mut roots = Vec::new();
        let primary = std::env::var_os("SystemDrive")
            .and_then(|v| windows_drive_root(Path::new(&v)))
            .or_else(|| opendj_engine::paths::home_dir().and_then(|h| windows_drive_root(&h)));
        if let Some(p) = primary {
            if p.is_dir() {
                roots.push(p);
            }
        }
        // SAFETY: GetLogicalDrives takes no pointers; GetDriveTypeW reads a
        // null-terminated UTF-16 drive root `[letter, ':', '\\', 0]`.
        let mask = unsafe { GetLogicalDrives() };
        for bit in 0..26u8 {
            if (mask & (1u32 << bit)) == 0 {
                continue;
            }
            let letter = (b'A' + bit) as char;
            let wide = [u16::from(b'A' + bit), u16::from(b':'), u16::from(b'\\'), 0];
            let kind = unsafe { GetDriveTypeW(wide.as_ptr()) };
            if matches!(kind, DRIVE_REMOVABLE | DRIVE_FIXED | DRIVE_RAMDISK) {
                let root = PathBuf::from(format!("{letter}:\\"));
                if !roots.contains(&root) && root.is_dir() {
                    roots.push(root);
                }
            }
        }
        if roots.is_empty() {
            roots.push(PathBuf::from("C:\\"));
        }
        roots
    }
    #[cfg(not(windows))]
    {
        let mut roots = vec![PathBuf::from("/")];
        if let Ok(dir) = std::fs::read_dir("/Volumes") {
            let mut vols: Vec<PathBuf> = dir
                .flatten()
                .map(|d| d.path())
                .filter(|p| std::fs::read_link(p).ok().as_deref() != Some(Path::new("/")))
                .collect();
            vols.sort();
            roots.extend(vols);
        }
        roots
    }
}

/// The file Serato names `portable_id` ("Dj/Sets/a.flac") on the drive at
/// `root`, joined part by part so Windows paths have `\` throughout, as the
/// folder scan writes them. Older Windows history has whole paths
/// (`D:\Dj\a.flac`), which stay as they are.
pub(crate) fn join_relative(root: &Path, portable_id: &str) -> PathBuf {
    let mut path = root.to_path_buf();
    path.extend(portable_id.split('/').filter(|part| !part.is_empty()));
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_paths_windows_drive() {
        let root = |p: &str| windows_drive_root(Path::new(p));
        assert_eq!(root(r"E:\_Serato_"), Some(PathBuf::from(r"E:\")));
        assert_eq!(root("e:/Dj/track.flac"), Some(PathBuf::from(r"E:\")));
        assert_eq!(root("C:"), Some(PathBuf::from(r"C:\")));
        assert_eq!(root("a:foo/_Serato_"), None);
        assert_eq!(root("/Volumes/Music/_Serato_"), None);
    }

    #[test]
    fn joins_seratos_paths_to_a_drive() {
        assert_eq!(
            join_relative(Path::new("/Volumes/Music"), "/Dj/Sets/a.flac"),
            Path::new("/Volumes/Music/Dj/Sets/a.flac")
        );
        // As text: `Path` finds `E:\Dj/a.flac` equal, the library doesn't.
        #[cfg(windows)]
        for (portable_id, file) in [
            ("Dj/Sets/a.flac", r"E:\Dj\Sets\a.flac"),
            (r"D:\Dj\a.flac", r"D:\Dj\a.flac"),
        ] {
            let joined = join_relative(Path::new(r"E:\"), portable_id);
            assert_eq!(joined.to_str(), Some(file));
        }
    }
}
