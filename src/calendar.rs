//! The Calendar module: month grid, mini calendar with the day's agenda, and event editing.

use crate::data::Event;
use crate::theme::{self, *};
use crate::{App, NewEvent};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Vec2};

const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

pub fn month_start(d: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap()
}

fn shift_month(d: NaiveDate, delta: i32) -> NaiveDate {
    let total = d.year() * 12 + d.month0() as i32 + delta;
    NaiveDate::from_ymd_opt(total.div_euclid(12), total.rem_euclid(12) as u32 + 1, 1).unwrap()
}

/// First cell of a 6-week grid, starting on Sunday or Monday.
fn grid_start(month: NaiveDate, monday: bool) -> NaiveDate {
    let back = if monday {
        month.weekday().num_days_from_monday()
    } else {
        month.weekday().num_days_from_sunday()
    };
    month - Duration::days(back as i64)
}

fn weekday_names(monday: bool) -> Vec<&'static str> {
    let mut v = WEEKDAYS.to_vec();
    if monday {
        v.rotate_left(1);
    }
    v
}

fn events_on(app: &App, day: NaiveDate) -> Vec<Event> {
    let mut v: Vec<Event> = app.store.events.iter().filter(|e| e.date == day).cloned().collect();
    v.sort_by(|a, b| a.start.cmp(&b.start));
    v
}

fn open_new_event(app: &mut App, day: NaiveDate) {
    let start = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
    let end = start + Duration::minutes(app.store.settings.default_event_minutes as i64);
    app.new_event = Some(NewEvent {
        editing: None,
        title: String::new(),
        date: day.format("%Y-%m-%d").to_string(),
        start: start.format("%H:%M").to_string(),
        end: end.format("%H:%M").to_string(),
        location: String::new(),
        error: None,
    });
}

fn open_edit_event(app: &mut App, e: &Event) {
    app.new_event = Some(NewEvent {
        editing: Some(e.id),
        title: e.title.clone(),
        date: e.date.format("%Y-%m-%d").to_string(),
        start: e.start.clone(),
        end: e.end.clone(),
        location: e.location.clone(),
        error: None,
    });
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let today = chrono::Local::now().date_naive();
    egui::TopBottomPanel::top("cal_ribbon")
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
                        if primary_button(ui, "📅  New event").clicked() {
                            let d = app.cal_day;
                            open_new_event(app, d);
                        }
                        ui.separator();
                        if command(ui, "◎", "Today", true) {
                            app.cal_day = today;
                            app.cal_month = month_start(today);
                        }
                        if ui.button("◀").on_hover_text("Previous month").clicked() {
                            app.cal_month = shift_month(app.cal_month, -1);
                        }
                        if ui.button("▶").on_hover_text("Next month").clicked() {
                            app.cal_month = shift_month(app.cal_month, 1);
                        }
                        ui.label(egui::RichText::new(app.cal_month.format("%B %Y").to_string()).size(18.0).color(text()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if command(ui, "⚙", "Calendar settings", true) {
                                app.settings_open = true;
                                app.settings_page = crate::settings::Page::CalendarView;
                            }
                        });
                    });
                });
        });

    egui::SidePanel::left("cal_side")
        .show_separator_line(false)
        .exact_width(240.0)
        .resizable(false)
        .frame(egui::Frame::default().fill(app_bg()).inner_margin(egui::Margin { left: 0, right: 6, top: 0, bottom: 8 }))
        .show(ctx, |ui| {
            mini_month(app, ui, today);
            ui.add_space(12.0);
            agenda(app, ui);
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(app_bg()).inner_margin(egui::Margin { left: 0, right: 8, top: 0, bottom: 8 }))
        .show(ctx, |ui| {
            theme::card_frame().show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                month_grid(app, ui, today);
            });
        });

    event_window(app, ctx);
}

fn mini_month(app: &mut App, ui: &mut egui::Ui, today: NaiveDate) {
    let monday = app.store.settings.week_starts_monday;
    ui.horizontal(|ui| {
        if ui.small_button("◀").clicked() {
            app.cal_month = shift_month(app.cal_month, -1);
        }
        ui.label(egui::RichText::new(app.cal_month.format("%B %Y").to_string()).color(text()).strong());
        if ui.small_button("▶").clicked() {
            app.cal_month = shift_month(app.cal_month, 1);
        }
    });
    let cell = (ui.available_width() / 7.0).floor();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(cell * 7.0, cell * 7.0), Sense::hover());
    let p = ui.painter().clone();
    for (i, d) in weekday_names(monday).iter().enumerate() {
        p.text(
            Pos2::new(rect.left() + cell * (i as f32 + 0.5), rect.top() + cell * 0.5),
            egui::Align2::CENTER_CENTER,
            &d[..1],
            FontId::proportional(11.0),
            text2(),
        );
    }
    let start = grid_start(app.cal_month, monday);
    for i in 0..42 {
        let day = start + Duration::days(i);
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + cell * (i % 7) as f32, rect.top() + cell * (1 + i / 7) as f32),
            Vec2::splat(cell),
        );
        let resp = ui.interact(r, ui.id().with(("mini", i)), Sense::click());
        if day == today {
            p.circle_filled(r.center(), cell * 0.42, ACCENT);
        } else if day == app.cal_day {
            p.circle_filled(r.center(), cell * 0.42, selected());
        } else if resp.hovered() {
            p.circle_filled(r.center(), cell * 0.42, nav_hover());
        }
        let color = if day == today {
            Color32::WHITE
        } else if day.month() == app.cal_month.month() {
            text()
        } else {
            text3()
        };
        p.text(r.center(), egui::Align2::CENTER_CENTER, day.day().to_string(), FontId::proportional(12.0), color);
        if !events_on(app, day).is_empty() && day != today {
            p.circle_filled(r.center() + Vec2::new(0.0, cell * 0.32), 1.5, link());
        }
        if resp.clicked() {
            app.cal_day = day;
            app.cal_month = month_start(day);
        }
    }
}

fn agenda(app: &mut App, ui: &mut egui::Ui) {
    ui.label(egui::RichText::new(app.cal_day.format("%A, %B %-d").to_string()).color(text()).strong());
    ui.add_space(4.0);
    let events = events_on(app, app.cal_day);
    if events.is_empty() {
        ui.label(egui::RichText::new("Nothing planned").color(text2()));
        if ui.link("+ Add an event").clicked() {
            let d = app.cal_day;
            open_new_event(app, d);
        }
    }
    let mut remove = None;
    let mut edit = None;
    for e in events {
        let inner = egui::Frame::default()
            .fill(card())
            .corner_radius(6.0)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&e.title).color(text()).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("🗑").on_hover_text("Delete event").clicked() {
                            remove = Some(e.id);
                        }
                        if ui.small_button("✏").on_hover_text("Edit event").clicked() {
                            edit = Some(e.clone());
                        }
                    });
                });
                let s = &app.store.settings;
                let mut line = format!("{} – {}", s.hhmm(&e.start), s.hhmm(&e.end));
                if !e.location.is_empty() {
                    line.push_str(&format!("  ·  {}", e.location));
                }
                ui.label(egui::RichText::new(line).size(12.0).color(text2()));
            });
        if ui.interact(inner.response.rect, ui.id().with(("agenda", e.id)), Sense::click()).double_clicked() {
            edit = Some(e.clone());
        }
        ui.add_space(4.0);
    }
    if let Some(id) = remove {
        app.store.events.retain(|e| e.id != id);
        app.notify(&ui.ctx().clone(), "Event deleted");
        app.changed();
    }
    if let Some(e) = edit {
        open_edit_event(app, &e);
    }
}

fn month_grid(app: &mut App, ui: &mut egui::Ui, today: NaiveDate) {
    let monday = app.store.settings.week_starts_monday;
    let mut area = ui.max_rect().shrink(8.0);
    let head = 28.0;
    let weeks = app.store.settings.show_week_numbers;
    let gutter = if weeks { 34.0 } else { 0.0 };
    area.min.x += gutter;
    let cw = area.width() / 7.0;
    let ch = (area.height() - head) / 6.0;
    let p = ui.painter().clone();
    for (i, d) in weekday_names(monday).iter().enumerate() {
        p.text(
            Pos2::new(area.left() + cw * i as f32 + 8.0, area.top() + head / 2.0),
            egui::Align2::LEFT_CENTER,
            *d,
            FontId::proportional(12.0),
            text2(),
        );
    }
    let start = grid_start(app.cal_month, monday);
    let mut new_on = None;
    let mut edit = None;
    for i in 0..42 {
        let day = start + Duration::days(i);
        let r = Rect::from_min_size(
            Pos2::new(area.left() + cw * (i % 7) as f32, area.top() + head + ch * (i / 7) as f32),
            Vec2::new(cw, ch),
        );
        let resp = ui.interact(r, ui.id().with(("day", i)), Sense::click());
        if weeks && i % 7 == 0 {
            let wk = (day + Duration::days(3)).iso_week().week();
            p.text(Pos2::new(r.left() - gutter / 2.0, r.top() + 14.0), egui::Align2::CENTER_CENTER, format!("W{wk}"), FontId::proportional(11.0), text3());
        }
        let fill = if day == app.cal_day {
            day_selected()
        } else if resp.hovered() {
            hover()
        } else {
            card()
        };
        p.rect_filled(r, 0.0, fill);
        p.rect_stroke(r, 0.0, egui::Stroke::new(1.0_f32, divider()), egui::StrokeKind::Inside);
        let num_color = if day.month() == app.cal_month.month() { text() } else { text3() };
        let num_pos = Pos2::new(r.left() + 14.0, r.top() + 14.0);
        if day == today {
            p.circle_filled(num_pos, 11.0, ACCENT);
            p.text(num_pos, egui::Align2::CENTER_CENTER, day.day().to_string(), FontId::proportional(12.0), Color32::WHITE);
        } else {
            p.text(num_pos, egui::Align2::CENTER_CENTER, day.day().to_string(), FontId::proportional(12.0), num_color);
        }
        let events = events_on(app, day);
        let max = (((ch - 30.0) / 20.0).floor() as usize).max(1);
        let mut chip_clicked = false;
        for (k, e) in events.iter().take(max).enumerate() {
            let er = Rect::from_min_size(Pos2::new(r.left() + 4.0, r.top() + 28.0 + k as f32 * 20.0), Vec2::new(cw - 8.0, 18.0));
            let chip_resp = ui.interact(er, ui.id().with(("chip", e.id)), Sense::click());
            p.rect_filled(er, 3.0, if chip_resp.hovered() { selected() } else { chip() });
            p.rect_filled(Rect::from_min_size(er.min, Vec2::new(3.0, er.height())), 1.5, ACCENT);
            let label = format!("{} {}", app.store.settings.hhmm(&e.start), e.title);
            let g = theme::one_line(ui, &label, 12.0, text(), er.width() - 10.0);
            p.galley(Pos2::new(er.left() + 7.0, er.center().y - g.size().y / 2.0), g, text());
            if chip_resp.on_hover_text(format!("{}\n{} – {}  {}", e.title, e.start, e.end, e.location)).clicked() {
                edit = Some(e.clone());
                chip_clicked = true;
            }
        }
        if events.len() > max {
            p.text(
                Pos2::new(r.right() - 6.0, r.top() + 14.0),
                egui::Align2::RIGHT_CENTER,
                format!("+{} more", events.len() - max),
                FontId::proportional(11.0),
                text2(),
            );
        }
        if chip_clicked {
            app.cal_day = day;
        } else if resp.double_clicked() {
            new_on = Some(day);
        } else if resp.clicked() {
            app.cal_day = day;
        }
    }
    if let Some(d) = new_on {
        app.cal_day = d;
        open_new_event(app, d);
    }
    if let Some(e) = edit {
        open_edit_event(app, &e);
    }
}

fn event_window(app: &mut App, ctx: &egui::Context) {
    let Some(editing) = app.new_event.as_ref().map(|e| e.editing) else { return };
    let mut open = true;
    let mut save = false;
    let mut cancel = false;
    let mut delete = false;
    egui::Window::new(if editing.is_some() { "Edit event" } else { "New event" })
        .id(egui::Id::new("event_window"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(360.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            let Some(ne) = app.new_event.as_mut() else { return };
            egui::Grid::new("event_form").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                ui.label("Title");
                ui.add(egui::TextEdit::singleline(&mut ne.title).id(egui::Id::new("event_title")).hint_text("Add a title").desired_width(240.0));
                ui.end_row();
                ui.label("Date");
                ui.add(egui::TextEdit::singleline(&mut ne.date).hint_text("YYYY-MM-DD").desired_width(240.0));
                ui.end_row();
                ui.label("Start");
                ui.add(egui::TextEdit::singleline(&mut ne.start).hint_text("HH:MM (24-hour)").desired_width(240.0));
                ui.end_row();
                ui.label("End");
                ui.add(egui::TextEdit::singleline(&mut ne.end).hint_text("HH:MM (24-hour)").desired_width(240.0));
                ui.end_row();
                ui.label("Location");
                ui.add(egui::TextEdit::singleline(&mut ne.location).hint_text("Add a location").desired_width(240.0));
                ui.end_row();
            });
            if let Some(e) = &ne.error {
                ui.label(egui::RichText::new(e).color(FLAG));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if primary_button(ui, "Save").clicked() {
                    save = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
                if ne.editing.is_some() && ui.button("🗑  Delete").clicked() {
                    delete = true;
                }
            });
        });
    if delete {
        if let Some(id) = editing {
            app.store.events.retain(|e| e.id != id);
            app.new_event = None;
            app.notify(ctx, "Event deleted");
            app.changed();
        }
        return;
    }
    if save {
        let ne = app.new_event.as_mut().unwrap();
        let date = NaiveDate::parse_from_str(ne.date.trim(), "%Y-%m-%d");
        let start = NaiveTime::parse_from_str(ne.start.trim(), "%H:%M");
        let end = NaiveTime::parse_from_str(ne.end.trim(), "%H:%M");
        let err = if ne.title.trim().is_empty() {
            Some("Add a title.")
        } else if date.is_err() {
            Some("Use a date like 2026-12-24.")
        } else if start.is_err() || end.is_err() {
            Some("Use 24-hour times like 09:30.")
        } else if end.unwrap() <= start.unwrap() {
            Some("The end time must be after the start.")
        } else {
            None
        };
        if let Some(e) = err {
            ne.error = Some(e.into());
        } else {
            let ne = app.new_event.take().unwrap();
            let date = date.unwrap();
            let event = Event {
                id: 0,
                title: ne.title.trim().into(),
                date,
                start: start.unwrap().format("%H:%M").to_string(),
                end: end.unwrap().format("%H:%M").to_string(),
                location: ne.location.trim().into(),
            };
            match ne.editing.and_then(|id| app.store.events.iter_mut().find(|e| e.id == id)) {
                Some(slot) => {
                    let id = slot.id;
                    *slot = Event { id, ..event };
                }
                None => {
                    let id = app.store.new_id();
                    app.store.events.push(Event { id, ..event });
                }
            }
            app.cal_day = date;
            app.cal_month = month_start(date);
            app.notify(ctx, "Event saved");
            app.changed();
        }
    }
    if cancel || !open {
        app.new_event = None;
    }
}
