//! Spec 012, O10: a second process for tests. All data is made up.

use kafkade_testkit::child::{self, Child};
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kafkade-testkit-child-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

/// Runs only as a child: holds until the parent is done, and leaves a note on each side of the wait.
#[test]
fn child_holding() {
    let Some((role, dir)) = child::role() else {
        return;
    };
    fs::write(dir.join("held"), b"made-up").unwrap();
    child::ready();
    child::wait_until_done();
    fs::write(dir.join("let-go"), b"made-up").unwrap();
    match role.as_str() {
        "write-and-hold" => {}
        "fail-after-ready" => panic!("a made-up failure after the child was ready"),
        other => panic!("unknown role: {other}"),
    }
}

#[test]
fn a_child_holds_until_the_parent_is_done() {
    let dir = folder("holds");
    {
        let _child = Child::start("child_holding", "write-and-hold", &dir);
        assert!(dir.join("held").exists(), "ready only after it holds");
        assert!(
            !dir.join("let-go").exists(),
            "it holds until the parent is done"
        );
    }
    assert!(
        dir.join("let-go").exists(),
        "dropping the parent's side ends the child"
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_parent_that_fails_still_ends_its_child() {
    let dir = folder("fails");
    let failed = catch_unwind(AssertUnwindSafe(|| {
        let _child = Child::start("child_holding", "write-and-hold", &dir);
        panic!("a made-up failure while the child holds");
    }));
    assert!(failed.is_err());
    assert!(
        dir.join("let-go").exists(),
        "the child ended though the parent failed"
    );
    // And a new child can start on the same folder.
    fs::remove_file(dir.join("let-go")).unwrap();
    drop(Child::start("child_holding", "write-and-hold", &dir));
    assert!(dir.join("let-go").exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn there_is_no_role_in_a_normal_run() {
    assert!(child::role().is_none());
}

#[test]
fn a_child_that_fails_after_it_was_ready_fails_the_parent() {
    let dir = folder("child-fails");
    let parent = catch_unwind(AssertUnwindSafe(|| {
        drop(Child::start("child_holding", "fail-after-ready", &dir));
    }));
    assert!(parent.is_err(), "the child's failure must fail the parent");
    fs::remove_dir_all(&dir).unwrap();
}
