use super::*;
use tiara_kicad_sexpr::parse;

const BOX: &str = r#"(file (name "Box.wrl") (type model)
(data |KLUv/SA2sQEAI1ZSTUwgVjIuMCB1dGY4ClNoYXBlIHsgZ2VvbWV0cnkgQm94IHsgc2l6ZSAxIDEg
       MSB9IH0K|)
(checksum "56849F06B47A1773E520378305064F6B"))"#;
const BOX_BYTES: &[u8] = b"#VRML V2.0 utf8\nShape { geometry Box { size 1 1 1 } }\n";
const SHA256: &str = "b06eb69af003e2a1cc0e70e8833473a5dff8f0a4487d65fb96a5e79cc6e1b179";

fn from_files(files: &str) -> Result<Vec<Resource>> {
    let text = format!("(footprint Test (embedded_files {files}))");
    resources(&parse(text.as_bytes(), "footprint")?)
}

#[test]
fn direct_children_only_and_wrapped_base64() -> Result<()> {
    let text = format!(
        r#"(symbol "Base" (embedded_files {BOX})
        (symbol "Base_1_1" (embedded_files (file (name "../unsafe")))))"#
    );
    let symbol = parse(text.as_bytes(), "symbol")?;
    let list = resources(&symbol)?;
    assert_eq!(list.len(), 1);
    let model = &list[0];
    assert_eq!(model.name, "Box.wrl");
    assert_eq!(model.kind, "model");
    assert_eq!(model.verify()?, (BOX_BYTES.to_vec(), false));
    assert_eq!(model.decode()?, BOX_BYTES);
    assert_eq!(model.clone(), *model);
    assert!(!format!("{model:?}").contains("KLUv"));
    Ok(())
}

#[test]
fn older_sha256_validates_raw_bytes_and_never_falls_back() -> Result<()> {
    let mut res = from_files(BOX)?.remove(0);
    SHA256.clone_into(&mut res.checksum);
    assert_eq!(res.verify()?, (BOX_BYTES.to_vec(), false));
    res.checksum.replace_range(..1, "0");
    assert!(
        res.verify()
            .is_err_and(|e| e.to_string().contains("checksum"))
    );
    res.checksum = "06849F06B47A1773E520378305064F6B".into();
    assert!(res.decode().is_err());
    Ok(())
}

#[test]
fn verifies_kicad_cli_10_0_9_legacy_file_checksums() -> Result<()> {
    // Convert SHA-256 fixtures with kicad-cli sym upgrade 10.0.9. Compare
    // both the application example and every block remainder with its CLI
    // output, generated from the byte sequence 0,1,...,len-1.
    let mut res = from_files(BOX)?.remove(0);
    res.checksum = "92A60957565497AAC149544AF334AA19".into();
    assert_eq!(res.verify()?, (BOX_BYTES.to_vec(), true));
    let expected = [
        "FA03DBB5E3A1C1BAF12D125E128A2FED",
        "AE4D43D9369D8AD162B817F10D62B375",
        "3C69E01718405226F100CEFAC25077C4",
        "6A0487F78D9209D5409B64449B22E05D",
        "D1F687124B4B8DB8355948A9F1C478B3",
        "36EB3809D25C027C633F1787A16829C3",
        "5927F72B068668CBDEF6A99B892AC88D",
        "282E0BE5CA96A46162F7E3898C7BE781",
        "B3072526587F10E560BC00BCE136E9E0",
        "588584461E7422DE3740E3B601B30AD4",
        "F55DB822B39C0D9E8D0A2ABDEFAB03D7",
        "BB4BFB7F1D5AFD51F78708D32948539A",
        "0135EB51A8669012E5791EDD9F812277",
        "0135EB51A8669012E5791EDD9F812277",
        "0135EB51A8669012E5791EDD9F812277",
        "0135EB51A8669012E5791EDD9F812277",
    ];
    for (len, digest) in (16u8..32).zip(expected) {
        assert_eq!(
            checksum::mmh3(&(0..len).collect::<Vec<_>>(), digest)?,
            Some(len != 16),
            "length {len}"
        );
    }
    Ok(())
}

#[test]
fn absent_or_damaged_attachment_does_not_hide_its_neighbors() -> Result<()> {
    let entries = from_files(&format!(
        r#"
       (file (name "copy") (type font) (data))
       (file (name "missing") (type datasheet))
       (file (name "worksheet") (type worksheet) (data |?==|))
       (file (name "damaged") (type other) (data |YWJj|) (checksum "0AC553AFE4450D03867E0553B62B3A79"))
       {BOX}"#
    ))?;
    assert_eq!(entries.len(), 5);
    for unavailable in &entries[..4] {
        assert!(unavailable.decode().is_err());
    }
    assert_eq!(entries[4].decode()?, BOX_BYTES);
    Ok(())
}

fn file(name: &str, frame: &[u8]) -> String {
    format!(
        r#"(file (name "{name}") (type other) (data |{}|) (checksum "0AC553AFE4450D03867E0553B62B3A79"))"#,
        STANDARD.encode(frame)
    )
}

#[test]
fn reject_trailing_data_multiple_frames_and_unknown_sizes() -> Result<()> {
    let bytes = b"TIARA\n";
    let frame = zstd::bulk::compress(bytes, 3)?;
    assert_eq!(from_files(&file("good", &frame))?[0].decode()?, bytes);
    let trailing = [frame.as_slice(), b"?"].concat();
    let truncated = &frame[..frame.len() - 1];
    let multiple = frame.repeat(2);
    // A small input can fit in one block and advertise its size even in streaming mode.
    let mut encoder = zstd::stream::Encoder::new(Vec::new(), 3)?;
    encoder.include_contentsize(false)?;
    std::io::Write::write_all(&mut encoder, bytes)?;
    let unknown = encoder.finish()?;
    assert!(matches!(
        zstd_safe::get_frame_content_size(&unknown),
        Ok(None)
    ));
    for (case, invalid) in [
        ("trailing data", trailing.as_slice()),
        ("multiple frames", multiple.as_slice()),
        ("truncated frame", truncated),
        ("unknown size", unknown.as_slice()),
    ] {
        assert!(
            from_files(&file("bad", invalid))?[0].decode().is_err(),
            "{case}"
        );
    }
    Ok(())
}

#[test]
fn size_checks_before_allocating_the_declared_output() -> Result<()> {
    // Single-segment header with four-byte size. No body allocation needed.
    let header = |size: u32| [&[0x28, 0xb5, 0x2f, 0xfd, 0xa0][..], &size.to_le_bytes()].concat();
    let limit = u32::try_from(MAX_DECODED).map_err(std::io::Error::other)?;
    assert!(from_files(&file("large", &header(limit + 1))).is_err());
    let first = file("first", &header(limit));
    let second = file("second", &header(limit));
    assert_eq!(from_files(&format!("{first}{second}"))?.len(), 2);
    assert!(from_files(&format!("{first}{second}{BOX}")).is_err());
    let mut budget = Budget {
        compressed: 1,
        decoded: MAX_TOTAL_DECODED,
    };
    assert!(budget.read(&parse(BOX.as_bytes(), "file")?).is_err());
    assert!(from_files(&"(file (name x))".repeat(MAX_FILES + 1)).is_err());
    Ok(())
}

#[test]
fn names_must_be_unambiguous_portable_basenames() -> Result<()> {
    assert_eq!(
        reference("kicad-embed://résistance SMD.step")?,
        "résistance SMD.step"
    );
    assert!(is_embedded(" KICAD-EMBED:../unsafe"));
    assert!(!is_embedded("model.step"));
    assert!(reference("file:///box").is_err());
    for name in [
        "",
        "..",
        ".",
        "../escape",
        r"folder\name",
        "/abs",
        "C:relative",
        "..%2fescape",
        "name?query",
        "name#fragment",
        "CON.txt",
        "nul",
        "aux .step",
        "lpt¹.ext",
        "ending.",
        " space",
        "a\0b",
        "unsafe\nx",
    ] {
        assert!(
            reference(&format!("kicad-embed://{name}")).is_err(),
            "{name:?}"
        );
    }
    for entry in [
        "(file (name A)) (file (name a))",
        "(file (name A) (name B))",
        "(file (name A) (type unknown))",
        "(file (name ../out))",
        "(file (name A) (data) (data))",
        "(file (name A) (link url))",
        "(file (name A) (type font unexpected))",
    ] {
        assert!(from_files(entry).is_err(), "{entry}");
    }
    let dup = parse(b"(symbol X (embedded_files)(embedded_files))", "symbol")?;
    assert!(resources(&dup).is_err());
    Ok(())
}
