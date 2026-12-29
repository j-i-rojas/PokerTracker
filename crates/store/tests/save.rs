//! What becomes of an export file, whatever goes wrong with it.

use std::{
    cell::RefCell,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
};

use poker_store::{SaveTarget, Unsaved, save_checked};

const OLD: &[u8] = b"an older export";
const NEW: &str = "the new export";

/// A file whose steps go as told.
#[derive(Default)]
struct Fake {
    open: Option<&'static str>,
    write: Option<&'static str>,
    /// The number of the error, as Linux has it.
    flush: Option<i32>,
    remove: Option<&'static str>,
    /// What each read gives, in turn. The last one goes on.
    reads: RefCell<Vec<Result<&'static [u8], &'static str>>>,
    closes_late: bool,
    log: RefCell<Vec<&'static str>>,
}

impl Fake {
    fn step(&self, name: &'static str, fails: Option<&'static str>) -> Result<(), String> {
        self.log.borrow_mut().push(name);
        fails.map_or(Ok(()), |error| Err(error.to_string()))
    }

    fn did(&self, name: &str) -> usize {
        self.log
            .borrow()
            .iter()
            .filter(|step| **step == name)
            .count()
    }
}

// Only used on one thread.
unsafe impl Sync for Fake {}

impl SaveTarget for Fake {
    type Open = ();

    async fn open(&self) -> Result<(), String> {
        self.step("open", self.open)
    }

    async fn write(&self, _: (), text: &str) -> Result<io::Result<()>, String> {
        assert_eq!(text, NEW);
        self.step("write", self.write)?;
        self.step("flush", None)?;
        Ok(self
            .flush
            .map_or(Ok(()), |error| Err(io::Error::from_raw_os_error(error))))
    }

    async fn read(&self) -> Result<Vec<u8>, String> {
        self.step("read", None)?;
        let mut reads = self.reads.borrow_mut();
        let read = if reads.len() > 1 {
            reads.remove(0)
        } else {
            reads[0]
        };
        read.map(<[u8]>::to_vec).map_err(str::to_string)
    }

    async fn remove(&self) -> Result<(), String> {
        self.step("remove", self.remove)
    }

    async fn wait(&self) {
        self.log.borrow_mut().push("wait");
    }

    fn closes_late(&self) -> bool {
        self.closes_late
    }
}

/// The fake never has to wait.
fn save(file: &Fake) -> Result<(), Unsaved> {
    let mut saving = pin!(save_checked(file, NEW));
    match saving
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(result) => result,
        Poll::Pending => panic!("it waits"),
    }
}

fn reads(
    all: &[Result<&'static [u8], &'static str>],
) -> RefCell<Vec<Result<&'static [u8], &'static str>>> {
    RefCell::new(all.to_vec())
}

#[test]
fn a_file_that_reads_back_the_same_is_saved() {
    let file = Fake {
        reads: reads(&[Ok(NEW.as_bytes())]),
        ..Fake::default()
    };
    assert_eq!(save(&file), Ok(()));
    assert_eq!(*file.log.borrow(), ["open", "write", "flush", "read"]);
}

#[test]
fn an_older_file_that_cannot_be_opened_is_kept() {
    let file = Fake {
        open: Some("no permission"),
        reads: reads(&[Ok(OLD)]),
        ..Fake::default()
    };
    assert_eq!(save(&file), Err(Unsaved::NotOpened));
    assert_eq!(file.did("write"), 0);
    assert_eq!(file.did("remove"), 0);
}

#[test]
fn a_file_that_cannot_be_opened_or_read_is_kept() {
    let file = Fake {
        open: Some("no permission"),
        reads: reads(&[Err("no permission")]),
        ..Fake::default()
    };
    assert_eq!(save(&file), Err(Unsaved::NotOpened));
    assert_eq!(file.did("remove"), 0);
}

#[test]
fn the_empty_file_the_picker_made_goes_if_it_cannot_be_opened() {
    for remove in [None, Some("no")] {
        let file = Fake {
            open: Some("no permission"),
            remove,
            reads: reads(&[Ok(b"")]),
            ..Fake::default()
        };
        assert_eq!(save(&file), Err(Unsaved::NotOpened));
        assert_eq!(file.did("remove"), 1);
    }
}

#[test]
fn a_partly_written_file_is_removed() {
    let mut file = Fake {
        write: Some("no space left"),
        ..Fake::default()
    };
    assert_eq!(save(&file), Err(Unsaved::Removed));
    assert_eq!(*file.log.borrow(), ["open", "write", "remove"]);

    file.remove = Some("no");
    assert_eq!(save(&file), Err(Unsaved::NotRemoved));
}

#[test]
fn a_file_that_stays_different_is_removed() {
    let mut file = Fake {
        reads: reads(&[Ok(b"the new")]),
        ..Fake::default()
    };
    assert_eq!(save(&file), Err(Unsaved::Removed));
    assert!(file.did("read") > 1, "one read could be too early");
    assert_eq!(file.did("remove"), 1);

    file.remove = Some("no");
    assert_eq!(save(&file), Err(Unsaved::NotRemoved));
}

#[test]
fn a_file_that_only_takes_a_moment_is_saved() {
    let file = Fake {
        reads: reads(&[Ok(b""), Err("busy"), Ok(NEW.as_bytes())]),
        ..Fake::default()
    };
    assert_eq!(save(&file), Ok(()));
    assert_eq!(file.did("remove"), 0);
}

#[test]
fn a_file_that_cannot_be_read_back_is_kept() {
    let file = Fake {
        reads: reads(&[Err("no permission")]),
        ..Fake::default()
    };
    assert_eq!(save(&file), Err(Unsaved::NotChecked));
    assert_eq!(file.did("remove"), 0);
}

/// The last read decides nothing if it failed: an earlier one may have been too
/// early.
#[test]
fn a_difference_followed_by_a_failed_read_is_not_certain() {
    let file = Fake {
        reads: reads(&[Ok(b"the new"), Err("gone")]),
        ..Fake::default()
    };
    assert_eq!(save(&file), Err(Unsaved::NotChecked));
    assert_eq!(file.did("remove"), 0);
}

/// Such as Google Drive, which stores the file after it was closed.
#[test]
fn a_difference_proves_nothing_where_files_are_stored_later() {
    let file = Fake {
        closes_late: true,
        reads: reads(&[Ok(b"")]),
        ..Fake::default()
    };
    assert_eq!(save(&file), Err(Unsaved::NotChecked));
    assert_eq!(file.did("remove"), 0);
}

/// The phone goes on showing what it could not store, so reading it back proves
/// nothing. Seen on Android with a full disk.
#[test]
fn a_file_whose_contents_were_lost_is_removed() {
    // An I/O error, too large a file, a full disk and a full quota.
    for error in [5, 27, 28, 122] {
        let file = Fake {
            flush: Some(error),
            reads: reads(&[Ok(NEW.as_bytes())]),
            ..Fake::default()
        };
        assert_eq!(save(&file), Err(Unsaved::Removed), "error {error}");
        assert_eq!(file.did("remove"), 1);
    }
}

#[test]
fn a_file_that_does_not_know_flushing_is_judged_by_its_contents() {
    // Invalid argument, not implemented, and not supported.
    for error in [22, 38, 95] {
        let mut file = Fake {
            flush: Some(error),
            reads: reads(&[Ok(NEW.as_bytes())]),
            ..Fake::default()
        };
        assert_eq!(save(&file), Ok(()), "error {error}");
        file.reads = reads(&[Ok(b"the new")]);
        assert_eq!(save(&file), Err(Unsaved::Removed), "error {error}");
    }
}

/// Any other error says nothing certain about the contents.
#[test]
fn a_file_with_an_odd_flushing_error_is_kept_but_not_trusted() {
    let file = Fake {
        flush: Some(1),
        reads: reads(&[Ok(NEW.as_bytes())]),
        ..Fake::default()
    };
    assert_eq!(save(&file), Err(Unsaved::NotChecked));
    assert_eq!(file.did("remove"), 0);
}
