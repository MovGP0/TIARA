use super::*;
use tiara_format_ports::{Export, Raster};

type Checked = Result<(), Box<dyn std::error::Error>>;

#[test]
fn unavailable_interpreters_are_named_and_batch_launchers_are_rejected() -> Checked {
    let dir = tempfile::tempdir()?;
    for path in [PathBuf::from("python"), dir.path().join("missing-python")] {
        assert!(
            probe(path).is_err_and(|message| message.starts_with("Python distribution not found!"))
        );
    }
    #[cfg(windows)]
    for name in ["python.cmd", "python.bat", "WindowsApps/python.exe"] {
        let path = dir.path().join(name);
        fs::create_dir_all(dir.path().join("WindowsApps"))?;
        fs::write(&path, [])?;
        assert!(!executable(&path));
    }
    Ok(())
}

#[test]
fn result_must_be_a_bounded_regular_png() -> Checked {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("PyImage.png");
    assert!(image(&path)?.is_none());
    assert!(image(dir.path()).is_err());
    fs::write(&path, b"wrong type")?;
    assert!(image(&path).is_err());
    File::create(&path)?.set_len(IMAGE_LIMIT + 1)?;
    assert!(image(&path).is_err());
    let mut png = Vec::new();
    tiara_format_png::Png.export(&Raster::new(1, 1, vec![0, 20, 127, 255])?, &mut png)?;
    fs::write(&path, &png)?;
    assert_eq!(image(&path)?, Some(png));
    #[cfg(unix)]
    {
        let link = dir.path().join("linked.png");
        std::os::unix::fs::symlink(&path, &link)?;
        assert!(image(&link).is_err());
    }
    Ok(())
}

#[test]
fn real_python_runs_utf8_code_and_isolates_commands_and_errors() -> Checked {
    let Ok(py) = discover() else {
        return Ok(());
    };
    assert!(py.version.starts_with("Python 3."));
    let cancel = AtomicBool::new(false);
    let execute_python =
        |source: &str, prompt| execute(&py, PythonMode::Normal, source.into(), prompt, &cancel);
    let first = execute_python(
        "import sys\nx = 21\nprint('Ω')\nprint(x * 2, file=sys.stderr)",
        false,
    )?;
    assert_eq!(first.exit_code, Some(0), "{}", first.output);
    assert_eq!(first.output.lines().collect::<Vec<_>>(), ["Ω", "42"]);
    let command = execute_python("3 * 7", true)?;
    assert_eq!(command.output.trim(), "21");
    let multiline = execute_python("a = 21\na * 2", true)?;
    assert_eq!(multiline.output.trim(), "42");
    let next = execute_python("print(x)", false)?;
    assert_ne!(next.exit_code, Some(0));
    assert!(next.output.contains("NameError"));
    let invalid = execute_python("if :", false)?;
    assert_ne!(invalid.exit_code, Some(0));
    assert!(invalid.output.contains("SyntaxError"));
    Ok(())
}

#[test]
fn result_image_is_scoped_to_one_python_run() -> Checked {
    let Ok(py) = discover() else {
        return Ok(());
    };
    let mut png = Vec::new();
    tiara_format_png::Png.export(&Raster::new(1, 1, vec![0, 20, 127, 255])?, &mut png)?;
    let cancel = AtomicBool::new(false);
    let run = |source| execute(&py, PythonMode::Normal, source, false, &cancel);
    let script = format!("with open('PyImage.png', 'wb') as out:\n    out.write(bytes({png:?}))");
    let result = run(script)?;
    assert_eq!(result.image, Some(png), "{}", result.output);
    let blank = run("print(42)".into())?;
    assert_eq!(blank.output.trim(), "42");
    assert!(blank.image.is_none());
    let invalid = run("print('done')\nopen('PyImage.png', 'w').close()".into())?;
    assert!(invalid.image.is_none());
    assert!(invalid.output.starts_with("done"));
    assert!(invalid.output.contains("Cannot display PyImage.png"));
    Ok(())
}

#[test]
fn real_python_respects_time_cancellation_and_output_limits() -> Checked {
    let Ok(py) = discover() else {
        return Ok(());
    };
    let cancel = AtomicBool::new(false);
    let mut request = prepare_run(PythonMode::Normal, "import time\ntime.sleep(10)".into());
    request.timeout = Duration::from_millis(100);
    let timed = execute_request(&py, &request, false, &cancel)?;
    assert!(timed.timed_out && !timed.cancelled);
    request.timeout = Duration::from_secs(3);
    let stopped = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(100));
            cancel.store(true, Ordering::Release);
        });
        execute_request(&py, &request, false, &cancel)
    })?;
    assert!(stopped.cancelled && !stopped.timed_out);
    cancel.store(false, Ordering::Release);
    let large = execute(
        &py,
        PythonMode::Normal,
        "print('a' * (2**21))".into(),
        false,
        &cancel,
    )?;
    assert!(large.output.ends_with("Output truncated at 1 MiB."));
    assert!(large.output.len() as u64 <= OUTPUT_LIMIT + 64);
    Ok(())
}
