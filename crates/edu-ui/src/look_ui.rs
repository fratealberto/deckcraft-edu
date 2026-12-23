//! # look_ui — the interface theme and density, as submenus of the Edu tab's Settings (UX18, UX27),
//! whether the wheel turns slides in the show (D-096), how many lines a console keeps, the
//! show's slide number and how many presentations stay open (D-106)
//!
//! Two submenus with a radio mark on the current choice: the interface theme
//! ([`crate::look::themes`]) and the density. A change applies on the next frame and is saved in
//! `look.json`; a failed save goes to the status line.

use craft::i18n::Word;
use craft::ui::contract::Show as _;
use craft::ui::menu::{Menu, MenuItem};
use deckcraft_ui_egui::{SlideApp, tl};
use egui::Ui;

use crate::look;

pub(crate) fn submenus(app: &mut SlideApp, ui: &mut Ui) {
    let now = look::current();
    let mut next = now.clone();
    Menu::submenu_row(ui, Word::plain(tl!("Interface Theme")), |ui, _| {
        for (id, name) in look::themes() {
            if MenuItem::new(name).radio_mark(now.theme == id).show(ui).response.clicked() {
                next.theme = id;
            }
        }
    });
    Menu::submenu_row(ui, Word::plain(tl!("Density")), |ui, _| {
        for (roomy, label) in [(None, tl!("DeckCraft's density")), (Some(false), tl!("Compact")), (Some(true), tl!("Roomy"))] {
            if MenuItem::new(Word::plain(label)).radio_mark(now.roomy == roomy).show(ui).response.clicked() {
                next.roomy = roomy;
            }
        }
    });
    if MenuItem::new(Word::plain(tl!("Wheel Turns Slides in the Show"))).check(now.wheel_turns).show(ui).response.clicked() {
        next.wheel_turns = !now.wheel_turns;
    }
    Menu::submenu_row(ui, Word::plain(tl!("Console Lines Kept")), |ui, _| {
        for n in look::CONSOLE_LINES {
            if MenuItem::new(n.to_string()).radio_mark(now.console_lines == n).show(ui).response.clicked() {
                next.console_lines = n;
            }
        }
    });
    if MenuItem::new(Word::plain(tl!("Slide Number in the Show"))).check(now.slide_number).show(ui).response.clicked() {
        next.slide_number = !now.slide_number;
    }
    Menu::submenu_row(ui, Word::plain(tl!("Most Open Presentations")), |ui, _| {
        for n in look::MAX_OPEN {
            let label = if n == 0 { tl!("No Limit").to_string() } else { n.to_string() };
            if MenuItem::new(label).radio_mark(now.max_open == n).show(ui).response.clicked() {
                next.max_open = n;
            }
        }
    });
    if next != now
        && let Err(e) = look::set(next)
    {
        app.set_status(e);
    }
}
