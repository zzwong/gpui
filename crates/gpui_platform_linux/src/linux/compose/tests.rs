use super::{ComposeTarget, ComposeUpdate, FocusId, Keystroke, Keysym, XkbCompose, xkb};
use gpui::KeybindingKeystroke;

fn new_compose() -> XkbCompose {
    let context = xkb::Context::new(xkb::CONTEXT_NO_DEFAULT_INCLUDES);
    let table = xkb::compose::Table::new_from_buffer(
        &context,
        "<dead_acute> <e> : \"é\" eacute\n<Multi_key> <o> <e> : \"œ\" oe\n",
        "C",
        xkb::compose::FORMAT_TEXT_V1,
        xkb::compose::COMPILE_NO_FLAGS,
    )
    .unwrap();
    XkbCompose::new(xkb::compose::State::new(
        &table,
        xkb::compose::STATE_NO_FLAGS,
    ))
}

fn press_dead_acute(
    compose: &mut XkbCompose,
    before_dispatch: ComposeTarget,
    after_dispatch: ComposeTarget,
) -> ComposeUpdate {
    let mut key = Keystroke::parse("dead_acute").unwrap();
    let update = compose.feed(Keysym::dead_acute, &mut key, || before_dispatch);
    if update.recheck {
        compose.confirm_focus(after_dispatch, Keysym::dead_acute);
    }
    update
}

#[test]
fn compose_without_handler_matches_base_and_composed_keys() {
    let mut compose = new_compose();
    let target = ComposeTarget::Bindings;
    let _ = press_dead_acute(&mut compose, target, target);

    let mut key = Keystroke::parse("e->e").unwrap();
    let _ = compose.feed(Keysym::e, &mut key, || target);
    assert_eq!(key.key, "e");
    assert_eq!(key.key_char.as_deref(), Some("é"));
    for binding in ["e", "é"] {
        let binding = KeybindingKeystroke::from_keystroke(Keystroke::parse(binding).unwrap());
        assert!(key.should_match(&binding), "did not match {binding:?}");
    }
}

#[test]
fn compose_with_refusing_handler_leaves_keys_uncomposed() {
    let mut compose = new_compose();
    let target = ComposeTarget::Disabled;
    let prefix = press_dead_acute(&mut compose, target, target);
    assert_eq!((prefix.mark, prefix.commit), (None, None));

    let mut key = Keystroke::parse("e->e").unwrap();
    let update = compose.feed(Keysym::e, &mut key, || target);
    assert_eq!((update.mark, update.commit), (None, None));
    assert_eq!(key.key, "e");
    assert_eq!(key.key_char.as_deref(), Some("e"));
}

#[test]
fn compose_uses_handler_focused_during_dead_key_dispatch() {
    let mut compose = new_compose();
    let text = ComposeTarget::Text(FocusId::default());
    let prefix = press_dead_acute(&mut compose, ComposeTarget::Bindings, text);
    assert!(prefix.recheck);

    let mut key = Keystroke::parse("e->e").unwrap();
    let _ = compose.feed(Keysym::e, &mut key, || text);
    assert_eq!(key.key, "eacute");
    assert_eq!(key.key_char.as_deref(), Some("é"));
}

#[test]
fn restarted_sequence_uses_the_new_text_field() {
    let mut compose = new_compose();
    let bindings = ComposeTarget::Bindings;
    let text = ComposeTarget::Text(FocusId::default());
    press_dead_acute(&mut compose, bindings, bindings);
    let restart = press_dead_acute(&mut compose, bindings, text);
    assert_eq!(restart.commit, None);

    let mut key = Keystroke::parse("e->e").unwrap();
    compose.feed(Keysym::e, &mut key, || text);
    assert_eq!(key.key_char.as_deref(), Some("é"));
}

#[test]
fn invalid_sequence_just_after_focus_commits_the_accent() {
    let mut compose = new_compose();
    let text = ComposeTarget::Text(FocusId::default());
    press_dead_acute(&mut compose, ComposeTarget::Bindings, text);

    let mut key = Keystroke::parse("x->x").unwrap();
    let update = compose.feed(Keysym::x, &mut key, || text);
    assert_eq!(update.commit.as_deref(), Some("´"));
    assert_eq!(key.key_char.as_deref(), Some("x"));
}

#[test]
fn scrolling_does_not_cancel_a_sequence_without_pre_edit_text() {
    let mut compose = new_compose();
    let text = ComposeTarget::Text(FocusId::default());
    for (symbol, name) in [(Keysym::Multi_key, "multi_key"), (Keysym::o, "o->o")] {
        compose.feed(symbol, &mut Keystroke::parse(name).unwrap(), || text);
    }
    assert!(compose.finish_pre_edit().is_none());

    let mut key = Keystroke::parse("e->e").unwrap();
    compose.feed(Keysym::e, &mut key, || text);
    assert_eq!(key.key_char.as_deref(), Some("œ"));
}

#[test]
fn compose_cancels_after_leaving_text_focus() {
    let mut compose = new_compose();
    let text = ComposeTarget::Text(FocusId::default());
    let prefix = press_dead_acute(&mut compose, text, text);
    assert_eq!(prefix.mark.as_deref(), Some("´"));

    let mut key = Keystroke::parse("e->e").unwrap();
    let update = compose.feed(Keysym::e, &mut key, || ComposeTarget::Bindings);
    assert_eq!(update.commit, None);
    assert_eq!(key.key, "e");
    assert_eq!(key.key_char.as_deref(), Some("e"));
}
