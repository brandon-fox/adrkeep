//! `init --force` must not follow a symbolic link and erase somebody else's directory.
#![cfg(unix)]

use std::fs;
use std::process::Command;

#[test]
fn force_refuses_a_symlinked_records_dir_and_erases_a_real_one() {
    let repo = tempfile::tempdir().unwrap();
    let notes = repo.path().join("notes/keep.md");
    fs::create_dir_all(notes.parent().unwrap()).unwrap();
    fs::write(&notes, "keep").unwrap();
    fs::create_dir(repo.path().join("docs")).unwrap();
    let records = repo.path().join("docs/adr");
    std::os::unix::fs::symlink("../notes", &records).unwrap();
    let init_force = || {
        Command::new(env!("CARGO_BIN_EXE_pyadr"))
            .args(["init", "--force"])
            .current_dir(repo.path())
            .output()
            .unwrap()
    };

    let refused = init_force();
    assert_eq!(refused.status.code(), Some(2), "{refused:?}");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("symbolic link"));
    assert_eq!(fs::read_to_string(&notes).unwrap(), "keep");

    fs::remove_file(&records).unwrap();
    fs::create_dir(&records).unwrap();
    fs::write(records.join("0009-old.md"), "old").unwrap();
    let erased = init_force();
    assert!(erased.status.success(), "{erased:?}");
    assert!(!records.join("0009-old.md").exists());
}
