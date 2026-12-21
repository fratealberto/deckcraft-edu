//! # look_ui — the Edu tab's **Look** group (UX18)
//!
//! Two selects: the interface theme ([`crate::look::themes`]) and the density. A change applies on
//! the next frame and is saved in `look.json`; a failed save goes to the status line.

use craft::i18n::Word;
use craft::ui::contract::{Bind, Entry, Show as _};
use craft::ui::pickers::Select;
use deckcraft_ui_egui::{SlideApp, tl};
use egui::Ui;

use crate::look;

pub(crate) fn controls(app: &mut SlideApp, ui: &mut Ui) {
    let now = look::current();
    let mut next = now.clone();
    let themes: Vec<Entry<String>> = look::themes().into_iter().map(|(id, name)| Entry::new(id, name)).collect();
    if let Some(id) = Select::new(Word::plain(tl!("Interface theme")), Bind::given(now.theme.clone()), &themes).show(ui).events.committed() {
        next.theme = id.clone();
    }
    let densities = [Entry::new(None, tl!("DeckCraft's density")), Entry::new(Some(false), tl!("Compact")), Entry::new(Some(true), tl!("Roomy"))];
    if let Some(d) = Select::new(Word::plain(tl!("Density")), Bind::given(now.roomy), &densities).show(ui).events.committed() {
        next.roomy = *d;
    }
    if next != now
        && let Err(e) = look::set(next)
    {
        app.set_status(e);
    }
}
