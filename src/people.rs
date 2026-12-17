//! The People module: a contact list with search, details, editing and "send email".

use crate::data::Contact;
use crate::theme::{self, *};
use crate::{App, Compose};
use eframe::egui::{self, Pos2, RichText, Sense, Vec2};

#[derive(Default)]
pub struct State {
    pub selected: Option<u64>,
    pub editing: Option<Contact>,
    pub search: String,
    pub favorites_only: bool,
}

fn sorted(app: &App) -> Vec<Contact> {
    let s = &app.store.settings;
    let q = app.people.search.trim().to_lowercase();
    let mut v: Vec<Contact> = app
        .store
        .contacts
        .iter()
        .filter(|c| !app.people.favorites_only || c.favorite)
        .filter(|c| {
            q.is_empty()
                || c.display(false).to_lowercase().contains(&q)
                || c.email.to_lowercase().contains(&q)
                || c.company.to_lowercase().contains(&q)
        })
        .cloned()
        .collect();
    v.sort_by_key(|c| {
        let key = if s.people_sort_last { format!("{} {}", c.last, c.first) } else { format!("{} {}", c.first, c.last) };
        key.to_lowercase()
    });
    v
}

/// Adds everyone who has written to you and isn't a contact yet.
fn add_from_mail(app: &mut App, ctx: &egui::Context) {
    let mut added = 0;
    let mine = app.store.account_addr.to_lowercase();
    let senders: Vec<(String, String)> = app
        .store
        .messages
        .iter()
        .filter(|m| m.from_addr.contains('@') && m.from_addr.to_lowercase() != mine && m.focused)
        .map(|m| (m.from_name.clone(), m.from_addr.clone()))
        .collect();
    for (name, addr) in senders {
        if app.store.contact_for(&addr).is_some() || app.store.accounts.iter().any(|a| a.email.eq_ignore_ascii_case(&addr)) {
            continue;
        }
        let mut parts = name.splitn(2, ' ');
        let id = app.store.new_id();
        app.store.contacts.push(Contact {
            id,
            first: parts.next().unwrap_or("").to_string(),
            last: parts.next().unwrap_or("").to_string(),
            email: addr,
            ..Default::default()
        });
        added += 1;
    }
    app.notify(ctx, format!("{added} contacts added from your mail"));
    app.changed();
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    egui::TopBottomPanel::top("people_ribbon")
        .show_separator_line(false)
        .frame(egui::Frame::default().fill(app_bg()).inner_margin(egui::Margin { left: 0, right: 8, top: 8, bottom: 8 }))
        .show(ctx, |ui| {
            egui::Frame::default()
                .fill(card())
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(8, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if primary_button(ui, "👤  New contact").clicked() {
                            let id = app.store.new_id();
                            app.people.editing = Some(Contact { id, ..Default::default() });
                        }
                        ui.separator();
                        if command(ui, "✉", "Add people from my mail", true) {
                            add_from_mail(app, ctx);
                        }
                        let mut fav = app.people.favorites_only;
                        if theme::toggle(ui, &mut fav, "Favorites only") {
                            app.people.favorites_only = fav;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if command(ui, "⚙", "People settings", true) {
                                app.settings_open = true;
                                app.settings_page = crate::settings::Page::PeopleView;
                            }
                        });
                    });
                });
        });

    egui::SidePanel::left("people_list")
        .show_separator_line(false)
        .exact_width(320.0)
        .resizable(false)
        .frame(egui::Frame::default().fill(app_bg()).inner_margin(egui::Margin { left: 0, right: 6, top: 0, bottom: 8 }))
        .show(ctx, |ui| {
            theme::card_frame().show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                egui::Frame::default().inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.people.search)
                            .hint_text("🔍 Search people")
                            .desired_width(f32::INFINITY),
                    );
                });
                let list = sorted(app);
                let last_first = app.store.settings.people_last_first;
                ui.label(RichText::new(format!("   {} contacts", list.len())).size(12.0).color(text2()));
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let mut last_letter = None;
                    for c in list {
                        let name = c.display(last_first);
                        let letter = name.chars().next().map(|l| l.to_ascii_uppercase());
                        if letter != last_letter {
                            last_letter = letter;
                            ui.label(RichText::new(format!("   {}", letter.unwrap_or('#'))).size(12.0).strong().color(link()));
                        }
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::click());
                        let on = app.people.selected == Some(c.id);
                        let p = ui.painter();
                        if on {
                            p.rect_filled(rect.shrink2(Vec2::new(4.0, 1.0)), 4.0, selected());
                        } else if resp.hovered() {
                            p.rect_filled(rect.shrink2(Vec2::new(4.0, 1.0)), 4.0, hover());
                        }
                        theme::avatar(p, Pos2::new(rect.left() + 30.0, rect.center().y), 16.0, &c.display(false));
                        let g = theme::one_line(ui, &name, 14.0, text(), rect.width() - 80.0);
                        p.galley(Pos2::new(rect.left() + 56.0, rect.top() + 8.0), g, text());
                        let g = theme::one_line(ui, &c.email, 12.0, text2(), rect.width() - 80.0);
                        p.galley(Pos2::new(rect.left() + 56.0, rect.top() + 28.0), g, text2());
                        if c.favorite {
                            p.text(Pos2::new(rect.right() - 14.0, rect.center().y), egui::Align2::RIGHT_CENTER, "★", egui::FontId::proportional(14.0), ACCENT);
                        }
                        if resp.clicked() {
                            app.people.selected = Some(c.id);
                            app.people.editing = None;
                        }
                    }
                });
            });
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(app_bg()).inner_margin(egui::Margin { left: 0, right: 8, top: 0, bottom: 8 }))
        .show(ctx, |ui| {
            theme::card_frame().show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                egui::Frame::default().inner_margin(egui::Margin::symmetric(28, 22)).show(ui, |ui| {
                    if app.people.editing.is_some() {
                        edit_form(app, ui, ctx);
                    } else {
                        details(app, ui, ctx);
                    }
                });
            });
        });
}

fn details(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    let Some(c) = app.people.selected.and_then(|id| app.store.contacts.iter().find(|c| c.id == id)).cloned() else {
        ui.add_space(ui.available_height() * 0.3);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("👥").size(44.0).color(text3()));
            ui.label(RichText::new("Select a contact to see their details").size(16.0).color(text2()));
        });
        return;
    };
    let name = c.display(app.store.settings.people_last_first);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
        theme::avatar(ui.painter(), r.center(), 34.0, &c.display(false));
        ui.vertical(|ui| {
            ui.label(RichText::new(&name).size(22.0).color(text()));
            if !c.company.is_empty() {
                ui.label(RichText::new(&c.company).color(text2()));
            }
        });
    });
    ui.add_space(10.0);
    let mut action = 0;
    ui.horizontal(|ui| {
        if primary_button(ui, "✉  Send email").clicked() {
            action = 1;
        }
        if outline_button(ui, "✏  Edit").clicked() {
            action = 2;
        }
        if outline_button(ui, if c.favorite { "★  Remove from favorites" } else { "☆  Add to favorites" }).clicked() {
            action = 3;
        }
        if outline_button(ui, "🗑  Delete").clicked() {
            action = 4;
        }
    });
    ui.add_space(14.0);
    egui::Grid::new("contact_info").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
        for (label, value) in [("Email", &c.email), ("Phone", &c.phone), ("Company", &c.company), ("Notes", &c.notes)] {
            if !value.is_empty() {
                ui.label(RichText::new(label).color(text2()));
                ui.add(egui::Label::new(RichText::new(value).color(text())).selectable(true));
                ui.end_row();
            }
        }
    });
    ui.add_space(14.0);
    ui.label(RichText::new("Recent emails").strong().color(text()));
    let addr = c.email.to_lowercase();
    let mut recent: Vec<(u64, String, String)> = app
        .store
        .messages
        .iter()
        .filter(|m| !addr.is_empty() && (m.from_addr.to_lowercase() == addr || m.to.to_lowercase().contains(&addr)))
        .map(|m| (m.id, m.subject.clone(), app.store.settings.date(m.received.date())))
        .collect();
    recent.truncate(8);
    if recent.is_empty() {
        ui.label(RichText::new("No emails with this person yet.").color(text2()));
    }
    let mut open = None;
    for (id, subject, when) in recent {
        if ui.link(format!("{when}   {subject}")).clicked() {
            open = Some(id);
        }
    }
    if let Some(id) = open {
        if let Some(m) = app.store.get(id) {
            app.module = crate::route::Module::Mail;
            app.folder = m.folder;
            app.focused_tab = m.focused;
            app.account = m.account.clone();
            app.search.clear();
            app.search_folder = None;
        }
        crate::mail::select(app, id, ctx);
    }
    match action {
        1 => {
            let from = app.account.clone();
            let mut compose = Compose::blank(&from);
            compose.to = c.email.clone();
            app.compose = Some(compose);
            app.module = crate::route::Module::Mail;
            app.opened = true;
        }
        2 => app.people.editing = Some(c.clone()),
        3 => {
            if let Some(x) = app.store.contacts.iter_mut().find(|x| x.id == c.id) {
                x.favorite = !x.favorite;
            }
            app.changed();
        }
        4 => {
            app.store.contacts.retain(|x| x.id != c.id);
            app.people.selected = None;
            app.notify(ctx, format!("Deleted {name}"));
            app.changed();
        }
        _ => {}
    }
}

fn edit_form(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    let mut save = false;
    let mut cancel = false;
    let mut error = None;
    {
        let Some(c) = app.people.editing.as_mut() else { return };
        let is_new = !app.store.contacts.iter().any(|x| x.id == c.id);
        ui.label(RichText::new(if is_new { "New contact" } else { "Edit contact" }).size(20.0).color(text()));
        ui.add_space(10.0);
        egui::Grid::new("contact_form").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
            for (label, value) in [
                ("First name", &mut c.first),
                ("Last name", &mut c.last),
                ("Email", &mut c.email),
                ("Phone", &mut c.phone),
                ("Company", &mut c.company),
            ] {
                ui.label(label);
                ui.add(egui::TextEdit::singleline(value).desired_width(320.0));
                ui.end_row();
            }
            ui.label("Notes");
            ui.add(egui::TextEdit::multiline(&mut c.notes).desired_rows(3).desired_width(320.0));
            ui.end_row();
        });
        ui.checkbox(&mut c.favorite, "Favorite");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if primary_button(ui, "Save").clicked() {
                save = true;
            }
            if ui.button("Cancel").clicked() {
                cancel = true;
            }
        });
        if save {
            if c.first.trim().is_empty() && c.last.trim().is_empty() && c.email.trim().is_empty() {
                error = Some("Add a name or an email address.");
                save = false;
            } else if !c.email.trim().is_empty() && !c.email.contains('@') {
                error = Some("That email address doesn't look right.");
                save = false;
            }
        }
    }
    if let Some(e) = error {
        app.notify(ctx, e);
    }
    if save {
        let c = app.people.editing.take().unwrap();
        app.people.selected = Some(c.id);
        match app.store.contacts.iter_mut().find(|x| x.id == c.id) {
            Some(slot) => *slot = c,
            None => app.store.contacts.push(c),
        }
        app.notify(ctx, "Contact saved");
        app.changed();
    }
    if cancel {
        app.people.editing = None;
    }
}
