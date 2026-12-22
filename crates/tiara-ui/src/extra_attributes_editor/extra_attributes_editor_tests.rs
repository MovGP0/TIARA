use super::*;

fn configured_names() -> [String; 4] {
    [
        "Model".to_owned(),
        String::new(),
        "Package".to_owned(),
        "Variant".to_owned(),
    ]
}

#[test]
fn initialization_sets_headers_names_fallbacks_and_later_duplicate_values()
-> Result<(), ParameterEditorError> {
    let mut caller = vec![
        "bad|first".to_owned(),
        "0|second".to_owned(),
        "4|fifth".to_owned(),
    ];

    let window = Window::new(&mut caller, &configured_names())?;

    assert_eq!(window.headers(), &["Name", "Value"]);
    assert_eq!(window.rows()[0].name, "Model");
    assert_eq!(window.rows()[1].name, "Extra attribute 2");
    assert_eq!(window.rows()[0].value, "second");
    assert_eq!(window.rows()[4].name, "");
    assert_eq!(window.rows()[4].value, "fifth");
    Ok(())
}

#[test]
fn accept_mutates_the_same_caller_list_and_normalizes_supported_slots()
-> Result<(), ParameterEditorError> {
    let mut caller = vec!["0|old".to_owned(), "8|unsupported".to_owned()];
    let caller_address = std::ptr::from_ref(&caller);

    {
        let mut window = Window::new(&mut caller, &configured_names())?;
        assert_eq!(std::ptr::from_ref(&*window.caller_entries), caller_address);
        drop(window.update(Message::ValueChanged {
            row: 0,
            value: " new ".to_owned(),
        }));
        drop(window.update(Message::ValueChanged {
            row: 4,
            value: "fifth".to_owned(),
        }));
        drop(window.update(Message::Accept));

        assert_eq!(window.modal_result(), Some(1));
        assert_eq!(window.caller_entries(), ["0|new", "4|fifth"]);
    }

    assert_eq!(caller, ["0|new", "4|fifth"]);
    Ok(())
}

#[test]
fn blank_values_commit_an_empty_list_and_accept() -> Result<(), ParameterEditorError> {
    let mut caller = vec!["0|old".to_owned()];
    let mut window = Window::new(&mut caller, &configured_names())?;

    drop(window.update(Message::ValueChanged {
        row: 0,
        value: " \t ".to_owned(),
    }));
    window.accept();

    assert!(window.caller_entries().is_empty());
    assert_eq!(window.modal_result(), Some(1));
    Ok(())
}

#[test]
fn cancel_leaves_the_caller_list_unchanged() -> Result<(), ParameterEditorError> {
    let mut caller = vec!["0|old".to_owned()];
    {
        let mut window = Window::new(&mut caller, &configured_names())?;
        drop(window.update(Message::ValueChanged {
            row: 0,
            value: "new".to_owned(),
        }));
        drop(window.update(Message::Cancel));
        assert_eq!(window.modal_result(), None);
    }

    assert_eq!(caller, ["0|old"]);
    Ok(())
}
