use super::*;
use std::fs;
use std::io;
use tiara_core::tina_migration::{SETUP_FILE, TINA_EXECUTABLE};

// A resource-only Windows image, assembled in memory without an installed SDK.
// The file and product versions deliberately disagree.
fn versioned_image(major: u16, x64: bool) -> Vec<u8> {
    let mut image = vec![0_u8; 1024];
    image[..2].copy_from_slice(b"MZ");
    image[0x3c] = 0x80;
    image[0x80..0x84].copy_from_slice(b"PE\0\0");
    let (machine, magic, size) = if x64 {
        (0x8664_u16, 0x20b_u16, 240_u16)
    } else {
        (0x14c_u16, 0x10b_u16, 224_u16)
    };
    image[0x84..0x86].copy_from_slice(&machine.to_le_bytes());
    image[0x86] = 1;
    image[0x94..0x96].copy_from_slice(&size.to_le_bytes());
    image[0x96] = 2;
    let optional = &mut image[0x98..];
    optional[..2].copy_from_slice(&magic.to_le_bytes());
    optional[33] = 0x10; // section alignment 4096
    optional[37] = 2; // file alignment 512
    optional[57] = 0x20; // image size 8192
    optional[61] = 2; // header size 512
    optional[68] = 2;
    let section = usize::from(size);
    let directories = section - 16 * 8;
    optional[directories - 4] = 16;
    optional[directories + 17] = 0x10;
    optional[directories + 21] = 2;
    let resource = &mut optional[section..];
    resource[..5].copy_from_slice(b".rsrc");
    resource[9] = 2;
    resource[13] = 0x10;
    resource[17] = 2;
    resource[21] = 2;
    resource[36..40].copy_from_slice(&0x4000_0040_u32.to_le_bytes());

    // RT_VERSION -> ID 1 -> en-US -> IMAGE_RESOURCE_DATA_ENTRY
    let tree = &mut image[512..];
    for (offset, id, child) in [
        (0, 16_u16, 0x8000_0018_u32),
        (24, 1, 0x8000_0030),
        (48, 0x409, 72),
    ] {
        tree[offset + 14] = 1;
        tree[offset + 16..offset + 18].copy_from_slice(&id.to_le_bytes());
        tree[offset + 20..offset + 24].copy_from_slice(&child.to_le_bytes());
    }
    tree[72..76].copy_from_slice(&0x1058_u32.to_le_bytes());
    tree[76] = 92;
    let version = &mut tree[88..];
    version[0] = 92;
    version[2] = 52;
    for (pair, ch) in version[6..40]
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip("VS_VERSION_INFO".encode_utf16())
    {
        pair.copy_from_slice(&ch.to_le_bytes());
    }
    version[40..44].copy_from_slice(&0xfeef_04bd_u32.to_le_bytes());
    version[46] = 1;
    version[50..52].copy_from_slice(&major.to_le_bytes());
    version[58] = if major < 8 { 16 } else { 7 };
    image
}

fn pick(
    current: &Path,
    choices: &mut impl Iterator<Item = PathBuf>,
) -> Result<Option<Installation>, String> {
    tauri::async_runtime::block_on(browse_installation(current, async || choices.next()))
}

#[test]
fn browse_uses_file_version_and_retries_only_invalid_sources()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let current = root.path().join("TIARA");
    fs::create_dir(&current)?;
    let old = root.path().join("TINA 16");
    let valid = root.path().join("TINA 6");
    for (folder, label, version) in [(&old, "TINA 16", 7), (&valid, "TINA 6", 8)] {
        fs::create_dir(folder)?;
        fs::write(
            folder.join(TINA_EXECUTABLE),
            versioned_image(version, false),
        )?;
        fs::write(
            folder.join(SETUP_FILE),
            format!(
                "[Setup Settings]\nStart Menu Folder={label}\nSettings Folder=Prefs\nShared Catalog Folder=Parts\n"
            ),
        )?;
    }
    let mut choices = [
        root.path().to_owned(),
        old.clone(),
        valid.clone(),
        current.clone(),
    ]
    .into_iter();
    let selected = pick(&current, &mut choices)?.ok_or("missing installation")?;
    assert_eq!(Path::new(&selected.install_location), valid);
    assert_eq!(selected.display_name, "TINA 6");
    assert_eq!(selected.settings_dir.as_deref(), Some("Prefs"));
    assert_eq!(selected.catalog_dir.as_deref(), Some("Parts"));
    assert_eq!(choices.len(), 1);

    let mut choices = [old, current.clone(), valid.clone()].into_iter();
    assert_eq!(pick(&current, &mut choices)?, None);
    assert_eq!(choices.next(), Some(valid.clone()));
    assert_eq!(pick(&current, &mut choices)?, None);
    fs::write(valid.join(TINA_EXECUTABLE), versioned_image(16, true))?;
    assert!(pick(&current, &mut std::iter::once(valid))?.is_some());
    Ok(())
}

#[test]
fn invalid_or_absent_resource_cannot_fall_back_to_the_display_name() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    fs::write(
        root.path().join(SETUP_FILE),
        "[Setup Settings]\nStart Menu Folder=TINA 16",
    )?;
    let mut invalid = versioned_image(16, true);
    invalid[512 + 88 + 40] = 0;
    let mut missing = versioned_image(16, false);
    missing[512 + 16] = 0;
    for image in [invalid, missing, b"MZ".to_vec()] {
        fs::write(root.path().join(TINA_EXECUTABLE), image)?;
        assert_eq!(
            check_installation_folder(root.path(), Path::new("other")),
            InstallationPick::Retry
        );
    }
    Ok(())
}
