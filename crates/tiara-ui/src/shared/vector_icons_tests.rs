use super::{is_vector, load, packaged};

// SE-VISUAL-SVG-ONLY-001: bitmap wrappers are not vector icons.
#[test]
fn rejects_raster_and_active_content() {
    for bytes in [
        "not an SVG",
        "<svg><image href='x.png'/></svg>",
        "<svg><image href='data:image/png;base64,AAAA'/></svg>",
        "<svg><script/></svg>",
        "<svg onload='run()'/>",
        "<svg><use href='external.svg#icon'/></svg>",
        "<svg><path fill='url(https://example.com/image)'/></svg>",
    ] {
        assert!(!is_vector(bytes.as_bytes()), "accepted {bytes}");
    }
    assert!(is_vector(b"<svg><path d='M0 0L1 1'/></svg>"));
}

#[test]
fn every_packaged_icon_is_a_self_contained_vector() {
    for (name, bytes) in super::super::icon_catalog::COMMANDS
        .iter()
        .chain(super::super::icon_catalog::COMPONENTS)
    {
        assert!(is_vector(bytes), "not a vector: {name}");
        let source = std::str::from_utf8(bytes).unwrap();
        assert!(source.contains("SPDX-License-Identifier: MIT"), "{name}");
        assert!(
            source.contains("dct:license=\"https://github.com/MovGP0/TIARA/blob/main/LICENSE\""),
            "{name}"
        );
        let root = xmltree::Element::parse(*bytes).unwrap();
        assert_eq!(
            root.namespaces.as_ref().unwrap().get("dct"),
            Some("http://purl.org/dc/terms/")
        );
        assert_eq!(
            root.attributes["license"],
            "https://github.com/MovGP0/TIARA/blob/main/LICENSE"
        );
    }
}

#[test]
fn overrides_are_per_icon_and_invalid_overrides_keep_defaults() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.temp")
        .join(format!("tiara-vector-overrides-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("save.svg"), "<svg><path d='M1 1L2 2'/></svg>").unwrap();
    std::fs::write(
        folder.join("open.svg"),
        "<svg><image href='old.png'/></svg>",
    )
    .unwrap();
    std::fs::write(folder.join("close.png"), "raster").unwrap();
    let mut icons = packaged(super::super::icon_catalog::COMMANDS);
    let open = icons["open"].clone();
    let save = icons["save"].clone();
    let count = icons.len();
    icons.extend(load(&folder));
    assert_eq!(icons.len(), count);
    assert_eq!(icons["open"], open);
    assert_ne!(icons["save"], save);
    std::fs::remove_dir_all(folder).unwrap();
}
