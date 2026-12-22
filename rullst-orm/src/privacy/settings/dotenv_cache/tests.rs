#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

/// A directory removed when dropped.
struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "rullst-orm-dotenv-cache-{}-{}",
            std::process::id(),
            rand::random::<u64>()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        Self(directory)
    }

    fn dotenv(&self) -> PathBuf {
        self.0.join(".env")
    }

    fn write(&self, content: &str) {
        std::fs::write(self.dotenv(), content).unwrap();
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn reads() -> usize {
    READS.with(std::cell::Cell::get)
}

/// A lookup time at which every file written by the test has settled.
fn later() -> SystemTime {
    SystemTime::now() + Duration::from_secs(60)
}

fn unique_name() -> String {
    format!("RULLST_ORM_DOTENV_CACHE_TEST_{}", rand::random::<u64>())
}

#[test]
fn a_settled_file_is_read_once_for_every_name() {
    let project = Project::new();
    project.write("FIRST=one\nSECOND=two\nFIRST=last\n");
    let before = reads();
    let now = later();
    assert_eq!(
        value_at(&project.dotenv(), "FIRST", now)
            .unwrap()
            .as_deref(),
        Some("last")
    );
    assert_eq!(
        value_at(&project.dotenv(), "SECOND", now)
            .unwrap()
            .as_deref(),
        Some("two")
    );
    assert_eq!(value_at(&project.dotenv(), "THIRD", now).unwrap(), None);
    assert_eq!(reads(), before + 1);
}

#[test]
fn a_recently_changed_file_is_read_on_every_lookup() {
    let project = Project::new();
    project.write("NAME=value\n");
    let before = reads();
    for _ in 0..2 {
        assert_eq!(
            value(&project.dotenv(), "NAME").unwrap().as_deref(),
            Some("value")
        );
    }
    assert_eq!(reads(), before + 2);
}

#[test]
fn a_changed_file_is_read_again() {
    let project = Project::new();
    project.write("NAME=first\n");
    let now = later();
    assert_eq!(
        value_at(&project.dotenv(), "NAME", now).unwrap().as_deref(),
        Some("first")
    );
    // Another size.
    project.write("NAME=second-value\n");
    assert_eq!(
        value_at(&project.dotenv(), "NAME", later())
            .unwrap()
            .as_deref(),
        Some("second-value")
    );
    // The same size, written to a new file and renamed over the old one, as
    // editors save. The pause outlasts a coarse clock tick (about 16 ms on
    // Windows), so the new file's timestamps differ.
    std::thread::sleep(Duration::from_millis(100));
    let replacement = project.0.join(".env.new");
    std::fs::write(&replacement, "NAME=third--value\n").unwrap();
    std::fs::rename(&replacement, project.dotenv()).unwrap();
    assert_eq!(
        value_at(&project.dotenv(), "NAME", later())
            .unwrap()
            .as_deref(),
        Some("third--value")
    );
}

#[test]
fn a_deleted_file_is_an_absent_setting() {
    let project = Project::new();
    project.write("NAME=value\n");
    assert!(
        value_at(&project.dotenv(), "NAME", later())
            .unwrap()
            .is_some()
    );
    std::fs::remove_file(project.dotenv()).unwrap();
    let before = reads();
    assert_eq!(value_at(&project.dotenv(), "NAME", later()).unwrap(), None);
    assert_eq!(reads(), before, "a missing file is not opened");
    assert!(
        CACHE.with(|cache| cache.borrow().is_none()),
        "the copy is dropped"
    );
}

#[test]
fn each_path_is_its_own_file() {
    let (first, second) = (Project::new(), Project::new());
    first.write("NAME=first\n");
    second.write("NAME=second\n");
    for _ in 0..2 {
        assert_eq!(
            value_at(&first.dotenv(), "NAME", later())
                .unwrap()
                .as_deref(),
            Some("first")
        );
        assert_eq!(
            value_at(&second.dotenv(), "NAME", later())
                .unwrap()
                .as_deref(),
            Some("second")
        );
    }
}

#[test]
fn a_parse_error_is_cached_like_the_entries() {
    let project = Project::new();
    project.write("FINE=1\nBROKEN='canary\n");
    let before = reads();
    let now = later();
    for _ in 0..2 {
        assert_eq!(
            value_at(&project.dotenv(), "FINE", now).unwrap_err(),
            PrivacyError::EnvError("invalid .env syntax in entry 2".to_string())
        );
    }
    assert_eq!(reads(), before + 1);
}

#[test]
fn a_changed_substituted_variable_is_parsed_again() {
    let (braced, bare) = (unique_name(), format!("BARE{}", rand::random::<u64>()));
    let project = Project::new();
    project.write(&format!("A=${{{braced}}}\nB=x${bare}-y\n"));
    // SAFETY: no other test reads or writes these randomly named variables.
    unsafe { std::env::set_var(&braced, "one") };
    let now = later();
    assert_eq!(
        value_at(&project.dotenv(), "A", now).unwrap().as_deref(),
        Some("one")
    );
    assert_eq!(
        value_at(&project.dotenv(), "B", now).unwrap().as_deref(),
        Some("x-y")
    );
    let before = reads();
    // SAFETY: as above.
    unsafe { std::env::set_var(&braced, "two") };
    assert_eq!(
        value_at(&project.dotenv(), "A", now).unwrap().as_deref(),
        Some("two")
    );
    // SAFETY: as above.
    unsafe { std::env::set_var(&bare, "bare") };
    let found = value_at(&project.dotenv(), "B", now);
    // SAFETY: as above.
    unsafe {
        std::env::remove_var(&braced);
        std::env::remove_var(&bare);
    }
    assert_eq!(found.unwrap().as_deref(), Some("xbare-y"));
    assert_eq!(reads(), before + 2);
}

#[test]
fn unchanged_substituted_variables_keep_the_cached_copy() {
    let (first, second) = (unique_name(), unique_name());
    let project = Project::new();
    project.write(&format!("A=${{{first}}}\nB=${{{second}}}\n"));
    // SAFETY: no other test reads or writes these randomly named variables.
    unsafe { std::env::set_var(&first, "one") };
    let now = later();
    let read_a = || {
        value_at(&project.dotenv(), "A", now)
            .unwrap()
            .unwrap_or_default()
    };
    let before = reads();
    // One variable is set and the other is not: neither changes.
    assert_eq!((read_a(), read_a()), ("one".into(), "one".into()));
    assert_eq!(reads(), before + 1);
    // Both change at once: the set one goes, the other appears.
    // SAFETY: as above.
    unsafe {
        std::env::remove_var(&first);
        std::env::set_var(&second, "two");
    }
    let (a, b) = (read_a(), value_at(&project.dotenv(), "B", now));
    // SAFETY: as above.
    unsafe { std::env::remove_var(&second) };
    assert_eq!(a, "");
    assert_eq!(b.unwrap().as_deref(), Some("two"));
    assert_eq!(reads(), before + 2);
}

#[test]
fn every_dollar_names_a_variable_to_watch() {
    let names: Vec<String> = substitutions("A=${X_Y}\nB=$AB_C\nC='$Q'\nD=\\$R\nE=$AB$\nF=${OPEN")
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["X_Y", "AB", "Q", "R", "", "OPEN"]);
    assert!(substitutions("A=plain\n").is_empty());
}

#[test]
fn a_file_settles_two_seconds_after_its_last_change() {
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let stamp = |modified: SystemTime, changed: Option<SystemTime>| FileStamp {
        len: 1,
        modified,
        changed,
        identity: identity(Path::new(".env"), &std::fs::metadata(".").unwrap()).unwrap(),
    };
    let modified_only = stamp(at, None);
    assert!(!modified_only.settled(at + Duration::from_millis(1_999)));
    assert!(modified_only.settled(at + SETTLE_MARGIN));
    // A later change time (a write that restored the modification time)
    // counts.
    let changed_later = stamp(at - Duration::from_secs(60), Some(at));
    assert!(!changed_later.settled(at + Duration::from_secs(1)));
    assert!(changed_later.settled(at + SETTLE_MARGIN));
    let changed_earlier = stamp(at, Some(at - Duration::from_secs(60)));
    assert!(!changed_earlier.settled(at + Duration::from_secs(1)));
}

#[test]
fn a_stamp_tells_files_apart() {
    let (first, second) = (Project::new(), Project::new());
    first.write("NAME=same\n");
    second.write("NAME=same\n");
    let stamp = |project: &Project| {
        FileStamp::new(
            &project.dotenv(),
            &std::fs::metadata(project.dotenv()).unwrap(),
        )
        .unwrap()
    };
    assert_eq!(stamp(&first), stamp(&first));
    assert_ne!(stamp(&first).identity, stamp(&second).identity);
    assert_eq!(stamp(&first).len, 10);
    #[cfg(unix)]
    {
        let before = stamp(&first);
        let file = std::fs::File::options()
            .write(true)
            .open(first.dotenv())
            .unwrap();
        // Restoring the modification time still changes the change time.
        std::thread::sleep(Duration::from_millis(20));
        file.set_modified(before.modified).unwrap();
        let after = stamp(&first);
        assert_eq!(after.modified, before.modified);
        assert_ne!(after.changed, before.changed);
    }
}

#[test]
fn a_directory_is_read_uncached_and_reports_the_read_error() {
    let project = Project::new();
    std::fs::create_dir(project.dotenv()).unwrap();
    let before = reads();
    for _ in 0..2 {
        assert!(matches!(
            value_at(&project.dotenv(), "NAME", later()),
            Err(PrivacyError::EnvError(message)) if message.starts_with(".env could not be read: ")
        ));
    }
    assert_eq!(reads(), before + 2);
}

/// A `metadata` error other than a missing file is not an absent setting:
/// the file is read, which reports the error.
#[cfg(unix)]
#[test]
fn a_path_that_cannot_be_examined_reports_the_read_error() {
    let project = Project::new();
    std::fs::write(project.0.join("file"), "").unwrap();
    let below_a_file = project.0.join("file").join(".env");
    let before = reads();
    let error = value_at(&below_a_file, "NAME", later()).unwrap_err();
    assert!(
        matches!(&error, PrivacyError::EnvError(message) if message.starts_with(".env could not be read: ")),
        "{error:?}"
    );
    assert_eq!(reads(), before + 1);
}

/// Only a regular file is cached: a device or pipe may give other content on
/// every open.
#[cfg(unix)]
#[test]
fn a_file_that_is_not_regular_is_read_on_every_lookup() {
    let project = Project::new();
    std::os::unix::fs::symlink("/dev/null", project.dotenv()).unwrap();
    let before = reads();
    for _ in 0..2 {
        assert_eq!(value_at(&project.dotenv(), "NAME", later()).unwrap(), None);
    }
    assert_eq!(reads(), before + 2);
}
