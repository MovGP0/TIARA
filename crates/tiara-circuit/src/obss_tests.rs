use super::{Container, END_TAG, Error, MAGIC, VERSION_TAG, read_string};
use std::io::Cursor;

#[test]
fn every_obss_error_has_a_specific_message() {
    assert_eq!(Error::NotAnObssFile.to_string(), "invalid OBSS file header");
    assert_eq!(Error::Io("read error".to_owned()).to_string(), "read error");
    assert_eq!(
        Error::RecordRunsPastTheEnd { at: 11, size: 24 }.to_string(),
        "the record at 11 says it holds 24 bytes and the file has fewer"
    );
    assert_eq!(
        Error::StringRunsPastTheEnd.to_string(),
        "a string runs past the end of its record"
    );
}

/// A container holding the records given, written the way the original
/// writes them.
fn a_file(records: &[(u16, u16, &[u8])]) -> Vec<u8> {
    let mut file = Vec::new();
    file.extend_from_slice(&MAGIC);
    file.extend_from_slice(&0_u32.to_le_bytes());
    for (tag, sub, data) in records {
        file.extend_from_slice(&tag.to_le_bytes());
        file.extend_from_slice(&sub.to_le_bytes());
        #[allow(
            clippy::cast_possible_truncation,
            reason = "the test writes records of a few bytes"
        )]
        file.extend_from_slice(&(data.len() as u32).to_le_bytes());
        file.extend_from_slice(data);
    }
    file
}

/// A string as a record carries one: a count that includes the NUL.
fn a_string(text: &str) -> Vec<u8> {
    let mut bytes = vec![0_u8];
    bytes.extend_from_slice(text.as_bytes());
    bytes.push(0);
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the test writes short strings"
    )]
    {
        bytes[0] = (text.len() + 1) as u8;
    }
    bytes
}

#[test]
fn a_file_that_does_not_start_with_the_signature_is_refused() {
    let not_one = Cursor::new(b"this is not a device database".to_vec());
    assert_eq!(
        Container::open(not_one).map(|_| ()).unwrap_err(),
        Error::NotAnObssFile
    );

    // One cut off before the header is finished is refused the same way.
    let cut_short = Cursor::new(b"OBSS".to_vec());
    assert_eq!(
        Container::open(cut_short).map(|_| ()).unwrap_err(),
        Error::NotAnObssFile
    );
}

#[test]
fn the_records_are_walked_from_the_first_to_the_end_marker() {
    let file = a_file(&[
        (VERSION_TAG, 0, b"first"),
        (0x0301, 0x0102, b"a longer one"),
        (END_TAG, 0, b""),
    ]);
    let mut container = Container::open(Cursor::new(file)).unwrap();

    let records = container.records().unwrap();
    assert_eq!(records.len(), 3);
    assert_eq!(records[0].tag, VERSION_TAG);
    assert_eq!(records[0].size, 5);
    assert_eq!(records[1].sub, 0x0102);
    assert_eq!(records[1].size, 12);
    assert!(records[2].ends_the_file());
}

#[test]
fn nothing_after_the_end_marker_is_read() {
    let mut file = a_file(&[(VERSION_TAG, 0, b"first"), (END_TAG, 0, b"")]);
    file.extend_from_slice(b"whatever the writer left behind");

    let mut container = Container::open(Cursor::new(file)).unwrap();
    assert_eq!(container.records().unwrap().len(), 2);
}

#[test]
fn a_record_is_read_by_itself() {
    let file = a_file(&[(7, 0, b"the bytes"), (END_TAG, 0, b"")]);
    let mut container = Container::open(Cursor::new(file)).unwrap();

    let record = container.find(7).unwrap().unwrap();
    assert_eq!(container.read(record).unwrap(), b"the bytes");
    assert_eq!(container.find(9).unwrap(), None);
}

#[test]
fn a_record_that_says_it_holds_more_than_the_file_has_is_refused() {
    let mut file = a_file(&[(7, 0, b"short")]);
    // Say the record holds a great deal more than it does.
    let size_at = file.len() - 5 - 4;
    file[size_at..size_at + 4].copy_from_slice(&9_999_u32.to_le_bytes());

    let mut container = Container::open(Cursor::new(file)).unwrap();
    assert!(matches!(
        container.records(),
        Err(Error::RecordRunsPastTheEnd { .. })
    ));
}

#[test]
fn a_string_is_counted_with_its_nul_and_read_without_it() {
    let mut data = a_string("TINA Device Database");
    data.extend_from_slice(&a_string("V1.0"));
    data.extend_from_slice(&a_string(""));

    let mut at = 0;
    assert_eq!(read_string(&data, &mut at).unwrap(), "TINA Device Database");
    assert_eq!(at, 22);
    assert_eq!(read_string(&data, &mut at).unwrap(), "V1.0");
    assert_eq!(read_string(&data, &mut at).unwrap(), "");
    assert_eq!(
        read_string(&data, &mut at),
        Err(Error::StringRunsPastTheEnd)
    );
}

#[test]
fn a_string_whose_count_runs_past_the_end_is_refused() {
    let data = [9_u8, b'a', b'b'];
    let mut at = 0;
    assert_eq!(
        read_string(&data, &mut at),
        Err(Error::StringRunsPastTheEnd)
    );
}

#[test]
fn what_the_file_says_it_is_comes_out_of_the_version_record() {
    let mut version = Vec::new();
    for text in [
        "TINA Device Database",
        "V1.0",
        "30/04/97",
        "",
        "TINA Device Editor V1.0",
        " Copyright 1997 DesignSoft, Inc.",
    ] {
        version.extend_from_slice(&a_string(text));
    }
    let file = a_file(&[(VERSION_TAG, 0, &version), (END_TAG, 0, b"")]);

    let mut container = Container::open(Cursor::new(file)).unwrap();
    let said = container.description().unwrap().unwrap();
    assert_eq!(said.len(), 6);
    assert_eq!(said[0], "TINA Device Database");
    assert_eq!(said[2], "30/04/97");
    assert_eq!(said[3], "");
    assert_eq!(said[5], " Copyright 1997 DesignSoft, Inc.");
}

#[test]
fn a_file_with_no_version_record_says_so_rather_than_failing() {
    let file = a_file(&[(7, 0, b"something else"), (END_TAG, 0, b"")]);
    let mut container = Container::open(Cursor::new(file)).unwrap();
    assert_eq!(container.description().unwrap(), None);
}

#[test]
fn an_installed_library_is_walked_from_end_to_end() {
    // The proprietary file is never committed and never required: where
    // there is no installation there is nothing to check, and the rest of
    // the tests stand on files this test writes itself. Where there is
    // one, this is what proves the format above against the real thing.
    let Some(library) = installed_library() else {
        return;
    };
    let file = std::fs::File::open(&library).unwrap();
    let mut container = Container::open(std::io::BufReader::new(file)).unwrap();

    let records = container.records().unwrap();
    let last = records.last().unwrap();
    assert!(
        last.ends_the_file(),
        "{} should end with the end marker",
        library.display()
    );
    // The walk lands on the end of the file, give or take the marker's
    // own header - which is what a wrong record length would break.
    assert!(last.next() + 8 >= container.length());

    let said = container.description().unwrap().unwrap();
    assert_eq!(said[0], "TINA Device Database");
}

/// The installed `DEVICES.DDB`, where this machine has one.
fn installed_library() -> Option<std::path::PathBuf> {
    let named = std::env::var_os("TIARA_TINA_HOME")?;
    let file = std::path::PathBuf::from(named).join("DEVICES.DDB");
    file.is_file().then_some(file)
}
