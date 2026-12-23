use tiara_format_ini::{Item, decode, encode};

#[test]
fn round_trip_keeps_spacing_comments_and_duplicate_names() -> std::io::Result<()> {
    for input in [
        &b"; test\r\n[ Main ]\n Key = a=b ; c \rKey=\x80\r\n[Main]\r\n# end"[..],
        b"\xef\xbb\xbf[Main]\r\nKey=value=2\n\n",
    ] {
        let file = decode(input)?;
        assert_eq!(encode(&file)?, input);
    }
    let file = decode(b"[Main]\n Key = a=b ; c \nKey=\x80")?;
    assert_eq!(
        file.items()?[1],
        Item::Entry {
            key: "Key",
            value: "a=b ; c"
        }
    );
    assert_eq!(
        file.items()?[2],
        Item::Entry {
            key: "Key",
            value: "€"
        }
    );
    Ok(())
}

#[test]
fn invalid_sections_and_lossy_edits_are_rejected() -> std::io::Result<()> {
    for input in [
        &b"K=V"[..],
        b"[ ]",
        b"[A\n",
        b"[A]\n=V",
        b"[A]\nk=\0",
        b"\xef\xbb\xbf[K]\nk=\xff",
    ] {
        assert!(decode(input).is_err());
    }
    let mut file = decode(b"[a]\nk=\x80")?;
    file.lines[1].text.push('Ω');
    assert!(encode(&file).is_err());
    Ok(())
}
