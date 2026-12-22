use iced::mouse::{Button, Event as MouseEvent};
use iced::{Event, Point, Size};

use super::{Message, SchematicEditor};
use crate::shared::theme::CustomThemeFile;
use crate::widget_test_host::WidgetTestHost;

fn send(editor: &mut SchematicEditor, host: &mut WidgetTestHost, event: MouseEvent, at: Point) {
    let theme = CustomThemeFile::default();
    let messages = host.event(editor.view(&theme), Event::Mouse(event), at);
    for message in messages {
        if let Message::MenuCommand(command) = &message {
            assert_eq!(
                *command, "mnNew",
                "headless input must not execute another menu command at {at:?}"
            );
        }
        editor.update(message);
    }
}

fn click(editor: &mut SchematicEditor, host: &mut WidgetTestHost, at: Point) {
    send(editor, host, MouseEvent::CursorMoved { position: at }, at);
    send(editor, host, MouseEvent::ButtonPressed(Button::Left), at);
    send(editor, host, MouseEvent::ButtonReleased(Button::Left), at);
}

#[test]
fn menu_dismissal_real_root_click_toggles_the_open_menu() {
    let mut editor = SchematicEditor::default();
    let mut host = WidgetTestHost::new(Size::new(1000.0, 700.0));
    let root = Point::new(12.0, 15.0);
    click(&mut editor, &mut host, root);
    assert!(
        editor.menu_is_open(),
        "the actual File button must open the menu"
    );
    click(&mut editor, &mut host, root);
    assert!(
        !editor.menu_is_open(),
        "the actual File button must close its menu"
    );
}

#[test]
fn menu_dismissal_outside_click_does_not_place_a_component() {
    let mut editor = SchematicEditor::default();
    let mut host = WidgetTestHost::new(Size::new(1000.0, 700.0));
    editor.update(Message::PickUp("R"));
    click(&mut editor, &mut host, Point::new(12.0, 15.0));
    assert!(editor.menu_is_open());
    click(&mut editor, &mut host, Point::new(700.0, 400.0));
    assert!(
        !editor.menu_is_open(),
        "the outside click must dismiss the menu"
    );
    assert!(
        editor.sheet().document().parts().is_empty(),
        "dismissal must not reach the placement tool"
    );
    click(&mut editor, &mut host, Point::new(700.0, 400.0));
    assert_eq!(editor.sheet().document().parts().len(), 1);
}

#[test]
fn menu_dismissal_hover_switches_roots_and_clicking_the_caption_closes_it() {
    let mut editor = SchematicEditor::default();
    let mut host = WidgetTestHost::new(Size::new(1000.0, 700.0));
    click(&mut editor, &mut host, Point::new(12.0, 15.0));
    let edit = Point::new(super::menu::root_offset(1, editor.state()) + 12.0, 15.0);
    send(
        &mut editor,
        &mut host,
        MouseEvent::CursorMoved { position: edit },
        edit,
    );
    assert_eq!(editor.open_menu.root, Some(1));
    click(&mut editor, &mut host, edit);
    assert!(!editor.menu_is_open());
}

#[test]
fn menu_dismissal_command_caption_runs_once_and_closes_the_menu() {
    let mut editor = SchematicEditor::default();
    let mut host = WidgetTestHost::new(Size::new(1000.0, 700.0));
    click(&mut editor, &mut host, Point::new(12.0, 15.0));
    click(&mut editor, &mut host, Point::new(88.0, 51.0));
    assert!(!editor.menu_is_open());
    assert_eq!(editor.workspace.count(), 2, "New must run exactly once");
}

#[test]
fn menu_dismissal_disabled_item_does_not_close_or_execute() {
    let mut editor = SchematicEditor::default();
    let mut host = WidgetTestHost::new(Size::new(1000.0, 700.0));
    let edit_x = super::menu::root_offset(1, editor.state());
    click(&mut editor, &mut host, Point::new(edit_x + 12.0, 15.0));
    click(&mut editor, &mut host, Point::new(edit_x + 85.0, 51.0));
    assert!(
        editor.menu_is_open(),
        "disabled Undo must consume the press without dismissing"
    );
    assert!(editor.invoked.is_none());
    assert!(editor.sheet().document().is_empty());
}

#[test]
fn menu_dismissal_outside_press_preserves_the_tool_and_document() {
    for outside in [
        Point::new(400.0, 55.0),
        Point::new(700.0, 105.0),
        Point::new(500.0, 685.0),
    ] {
        let mut editor = SchematicEditor::default();
        let mut host = WidgetTestHost::new(Size::new(1000.0, 700.0));
        editor.update(Message::PickUp("C"));
        let before = editor.sheet().document().clone();
        click(&mut editor, &mut host, Point::new(12.0, 15.0));
        click(&mut editor, &mut host, outside);
        assert!(!editor.menu_is_open());
        assert_eq!(editor.sheet().document(), &before);
        assert_eq!(editor.tool, super::Tool::Place("C"));
    }
}
