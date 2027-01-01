//! Opening a file so that what was checked is what is read.
//!
//! Two callers need it: the file source, which refuses a symlink, and the
//! configuration, which follows one. It lives in neither because an
//! adapter and the configuration do not share a layer.

use std::fs::{File, Metadata};
use std::path::Path;

use crate::domain::{self, Error, IoContext};

/// What to do with a path whose last component is a symlink.
#[derive(Clone, Copy)]
pub(crate) enum Links {
    Follow,
    Refuse,
}

/// Open `path` for reading if `check` accepts it.
///
/// `check` is asked twice: about the path, so that a device is refused
/// before it is opened, and about the open file, which is the one read
/// whatever has happened to the path since. On Unix the open itself does
/// not wait for a FIFO's writer and, under [`Links::Refuse`], fails on a
/// symlink. Two things remain: on Windows, a symlink that replaces the
/// file between the two checks is followed, and on every platform a
/// symlink in place of a parent directory is.
pub(crate) fn checked(
    path: &Path,
    links: Links,
    check: impl Fn(&Metadata) -> domain::Result<()>,
) -> domain::Result<File> {
    let cannot = |e: std::io::Error| Error::Io(IoContext::cannot("read", path, &e));
    let recorded = match links {
        Links::Follow => std::fs::metadata(path),
        Links::Refuse => std::fs::symlink_metadata(path),
    };
    check(&recorded.map_err(cannot)?)?;
    let file = open(path, links).map_err(cannot)?;
    check(&file.metadata().map_err(cannot)?)?;
    Ok(file)
}

#[cfg(unix)]
fn open(path: &Path, links: Links) -> std::io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;

    let flags = match links {
        Links::Follow => libc::O_NONBLOCK,
        Links::Refuse => libc::O_NONBLOCK | libc::O_NOFOLLOW,
    };
    File::options().read(true).custom_flags(flags).open(path)
}

#[cfg(not(unix))]
fn open(path: &Path, _links: Links) -> std::io::Result<File> {
    File::open(path)
}

#[cfg(test)]
#[cfg(unix)]
pub(crate) mod tests {
    use super::*;
    use std::io::Read;
    use std::path::PathBuf;
    use std::time::Duration;

    /// A FIFO in `dir`. Opened for reading the usual way, it blocks until
    /// something opens it for writing, and nothing does.
    pub(crate) fn fifo(dir: &Path) -> PathBuf {
        let path = dir.join("fifo");
        let made = std::process::Command::new("mkfifo").arg(&path).status();
        assert!(made.unwrap().success(), "mkfifo failed");
        path
    }

    /// What `f` returns, or a panic if it is still running after ten
    /// seconds, so that a blocked open fails a test and does not hang it.
    pub(crate) fn within_ten_seconds<T: Send + 'static>(
        f: impl FnOnce() -> T + Send + 'static,
    ) -> T {
        let (done, result) = std::sync::mpsc::channel();
        std::thread::spawn(move || done.send(f()));
        result
            .recv_timeout(Duration::from_secs(10))
            .expect("still blocked after ten seconds")
    }

    fn regular(metadata: &Metadata, path: &Path) -> domain::Result<()> {
        if metadata.is_file() {
            return Ok(());
        }
        Err(Error::Io(IoContext::at_path(
            std::io::ErrorKind::InvalidInput,
            path,
            "not a regular file",
        )))
    }

    /// Read a regular file that `other` replaces between the check of its
    /// path and the open. The swap runs inside the first check, so it
    /// lands in that window every time.
    fn read_swapped(links: Links, other: PathBuf) -> domain::Result<String> {
        within_ten_seconds(move || {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("input.txt");
            std::fs::write(&path, "the file checked").unwrap();
            let swapped = std::cell::Cell::new(false);
            let mut file = checked(&path, links, |metadata| {
                let verdict = regular(metadata, &path);
                if !swapped.replace(true) {
                    std::fs::rename(&other, &path).unwrap();
                }
                verdict
            })?;
            let mut text = String::new();
            file.read_to_string(&mut text).unwrap();
            Ok(text)
        })
    }

    /// Regression (#223): the open resolved the path again and followed
    /// the symlink, so the file it pointed at was read.
    #[test]
    fn a_symlink_swapped_in_after_the_check_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let secret = dir.path().join("secret.txt");
        std::fs::write(&secret, "another file").unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&secret, &link).unwrap();

        let read = read_swapped(Links::Refuse, link);
        assert!(matches!(read, Err(Error::Io(_))), "{read:?}");
    }

    /// Regression (#223): the open blocked until the FIFO had a writer.
    #[test]
    fn a_fifo_swapped_in_after_the_check_is_refused_without_blocking() {
        for links in [Links::Refuse, Links::Follow] {
            let dir = tempfile::tempdir().unwrap();
            let read = read_swapped(links, fifo(dir.path()));
            match read {
                Err(Error::Io(e)) => assert_eq!(e.kind(), std::io::ErrorKind::InvalidInput),
                other => panic!("expected Io(InvalidInput), got {other:?}"),
            }
        }
    }
}
