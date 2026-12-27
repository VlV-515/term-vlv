//! What macOS knows about the processes of a terminal.

use std::ffi::CStr;
use std::mem::{MaybeUninit, size_of};
use std::path::{Path, PathBuf};

/// Current folder of a process.
pub fn folder(pid: i32) -> Option<PathBuf> {
    let mut info = MaybeUninit::<libc::proc_vnodepathinfo>::zeroed();
    let size = size_of::<libc::proc_vnodepathinfo>() as i32;
    // SAFETY: the buffer has the size that is passed, and zeros are a valid value for it.
    let read = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDVNODEPATHINFO, 0, info.as_mut_ptr().cast(), size) };
    if read != size {
        return None;
    }
    // SAFETY: the call filled the whole structure, whose path ends with a zero.
    let path = unsafe { CStr::from_ptr(info.assume_init_ref().pvi_cdir.vip_path.as_ptr().cast()) };
    let path = PathBuf::from(path.to_string_lossy().into_owned());
    path.is_absolute().then_some(path)
}

pub fn name(pid: i32) -> Option<String> {
    let mut buffer = [0u8; 256];
    // SAFETY: the buffer has the size that is passed.
    let length = unsafe { libc::proc_name(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
    (length > 0).then(|| String::from_utf8_lossy(&buffer[..length as usize]).into_owned())
}

/// Whether a program turned off the echo to read a secret, as `sudo` and `ssh` do.
pub fn reads_secret(terminal: i32) -> bool {
    let mut modes = MaybeUninit::<libc::termios>::zeroed();
    // SAFETY: the structure is valid to write; a closed terminal only gives an error.
    if unsafe { libc::tcgetattr(terminal, modes.as_mut_ptr()) } != 0 {
        return false;
    }
    // SAFETY: the call above filled it.
    let modes = unsafe { modes.assume_init() };
    modes.c_lflag & libc::ECHO == 0 && modes.c_lflag & libc::ICANON != 0
}

pub fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    unsafe { libc::kill(pid, 0) == 0 }
}

/// Git branch of a folder, or the short commit when there is none.
pub fn branch(folder: &Path) -> Option<String> {
    for folder in folder.ancestors() {
        let git = folder.join(".git");
        let head = if git.is_dir() {
            git.join("HEAD")
        } else if let Ok(link) = std::fs::read_to_string(&git) {
            // A worktree or a submodule.
            folder.join(link.strip_prefix("gitdir:")?.trim()).join("HEAD")
        } else {
            continue;
        };
        let head = std::fs::read_to_string(head).ok()?;
        let head = head.trim();
        return Some(head.strip_prefix("ref: refs/heads/").unwrap_or(head.get(..7)?).to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_this_process() {
        let pid = std::process::id() as i32;
        assert_eq!(folder(pid).unwrap(), std::env::current_dir().unwrap());
        assert!(name(pid).is_some());
        assert!(alive(pid));
        assert!(folder(-1).is_none());
    }

    #[test]
    fn finds_the_branch_from_inside_and_in_worktrees() {
        let dir = tempfile::tempdir().unwrap();
        let at = |path: &str| dir.path().join(path);
        std::fs::create_dir_all(at("repo/.git/worktrees/w")).unwrap();
        std::fs::create_dir_all(at("repo/src/deep")).unwrap();
        std::fs::create_dir_all(at("w")).unwrap();
        std::fs::write(at("repo/.git/HEAD"), "ref: refs/heads/feat/a\n").unwrap();
        std::fs::write(at("repo/.git/worktrees/w/HEAD"), "0123456789abcdef\n").unwrap();
        std::fs::write(at("w/.git"), "gitdir: ../repo/.git/worktrees/w\n").unwrap();
        assert_eq!(branch(&at("repo/src/deep")).unwrap(), "feat/a");
        assert_eq!(branch(&at("w")).unwrap(), "0123456");
        assert!(branch(dir.path()).is_none());
    }
}
