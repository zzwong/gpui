use gpui::{FocusId, Keystroke, PlatformInputHandler};
use xkbcommon::xkb::{self, Keysym, Status};

use super::keystroke_underlying_dead_key;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ComposeTarget {
    Text(FocusId),
    // Without an input handler, bindings can still match the composed character.
    Bindings,
    Disabled,
}

impl ComposeTarget {
    pub(super) fn for_handler(handler: &mut PlatformInputHandler) -> Self {
        if let Some(id) = handler.focus_id()
            && handler.query_accepts_focused_text_input()
        {
            Self::Text(id)
        } else {
            Self::Disabled
        }
    }
}

pub(super) struct XkbCompose {
    state: xkb::compose::State,
    target: Option<ComposeTarget>,
    pre_edit: Option<String>,
}

#[derive(Default)]
pub(super) struct ComposeUpdate {
    pub commit: Option<String>,
    pub mark: Option<String>,
    pub recheck: bool,
}

impl XkbCompose {
    pub(super) fn new(state: xkb::compose::State) -> Self {
        Self {
            state,
            target: None,
            pre_edit: None,
        }
    }

    pub(super) fn reset(&mut self) -> Option<(ComposeTarget, String)> {
        self.state.reset();
        self.target.take().zip(self.pre_edit.take())
    }

    pub(super) fn finish_pre_edit(&mut self) -> Option<(ComposeTarget, String)> {
        // X11 also sends button presses for scrolling. With no pending text,
        // don't interrupt a Compose sequence such as Multi_key, o, e.
        self.pre_edit.as_ref()?;
        self.reset()
    }

    #[cfg(feature = "wayland")]
    pub(super) fn has_pre_edit(&self) -> bool {
        self.pre_edit.is_some()
    }

    pub(super) fn feed(
        &mut self,
        keysym: Keysym,
        key: &mut Keystroke,
        focus: impl FnOnce() -> ComposeTarget,
    ) -> ComposeUpdate {
        let mut update = ComposeUpdate::default();
        self.state.feed(keysym);
        if self.state.status() == Status::Nothing {
            return update;
        }

        let target = focus();
        if self.state.status() == Status::Cancelled
            || self.target.is_some_and(|owner| owner != target)
        {
            // The cancelling key can itself start a sequence, even in a new field.
            if let Some((owner, text)) = self.reset()
                && owner == target
            {
                update.commit = Some(text);
            }
            self.state.feed(keysym);
        }
        let text = matches!(target, ComposeTarget::Text(_));
        match self.state.status() {
            Status::Nothing | Status::Cancelled => {}
            Status::Composing => {
                if target != ComposeTarget::Disabled {
                    key.key_char = None;
                }
                if text {
                    self.confirm_focus(target, keysym);
                    update.mark = Some(self.pre_edit.clone().unwrap_or_default());
                } else if self.target.is_none() {
                    // Dispatch draws a dirty window before routing the key. Only then
                    // may the newly focused field have installed its input handler.
                    update.recheck = true;
                }
            }
            Status::Composed => {
                if target != ComposeTarget::Disabled {
                    key.key_char = self.state.utf8();
                }
                if text && let Some(symbol) = self.state.keysym() {
                    key.key = xkb::keysym_get_name(symbol);
                }
                self.reset();
            }
        }
        update
    }

    pub(super) fn confirm_focus(&mut self, target: ComposeTarget, keysym: Keysym) {
        if self.state.status() != Status::Composing {
            return;
        }
        match target {
            ComposeTarget::Disabled => {
                self.reset();
                return;
            }
            ComposeTarget::Bindings => {}
            ComposeTarget::Text(_) => {
                // A field installed during dispatch missed the mark, but a cancelled
                // sequence still needs to insert the accent before the next key.
                self.pre_edit = self
                    .state
                    .utf8()
                    .or_else(|| keystroke_underlying_dead_key(keysym));
            }
        }
        self.target = Some(target);
    }
}

#[cfg(test)]
mod tests;
