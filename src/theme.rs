//! Colours (light and dark), shared drawing helpers, the top bar and the left app rail.

use crate::route::Module;
use crate::App;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub const ACCENT: Color32 = Color32::from_rgb(0x0F, 0x6C, 0xBD);
pub const ACCENT_DARK: Color32 = Color32::from_rgb(0x11, 0x5E, 0xA3);
pub const FLAG: Color32 = Color32::from_rgb(0xC5, 0x0F, 0x1F);

static DARK: AtomicBool = AtomicBool::new(false);

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

fn pick(light: [u8; 3], dark: [u8; 3]) -> Color32 {
    let c = if is_dark() { dark } else { light };
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn app_bg() -> Color32 { pick([0xF0, 0xF0, 0xF0], [0x1F, 0x1F, 0x1F]) }
pub fn card() -> Color32 { pick([0xFF, 0xFF, 0xFF], [0x29, 0x29, 0x29]) }
pub fn text() -> Color32 { pick([0x24, 0x24, 0x24], [0xF5, 0xF5, 0xF5]) }
pub fn text2() -> Color32 { pick([0x61, 0x61, 0x61], [0xCC, 0xCC, 0xCC]) }
pub fn text3() -> Color32 { pick([0x8A, 0x8A, 0x8A], [0x8F, 0x8F, 0x8F]) }
pub fn selected() -> Color32 { pick([0xCF, 0xE4, 0xFA], [0x1B, 0x3A, 0x5C]) }
pub fn hover() -> Color32 { pick([0xF5, 0xF5, 0xF5], [0x33, 0x33, 0x33]) }
pub fn divider() -> Color32 { pick([0xE0, 0xE0, 0xE0], [0x3D, 0x3D, 0x3D]) }
pub fn nav_selected() -> Color32 { pick([0xE0, 0xE0, 0xE0], [0x3D, 0x3D, 0x3D]) }
pub fn nav_hover() -> Color32 { pick([0xE8, 0xE8, 0xE8], [0x33, 0x33, 0x33]) }
pub fn chip() -> Color32 { pick([0xDE, 0xEC, 0xF9], [0x1B, 0x3A, 0x5C]) }
pub fn day_selected() -> Color32 { pick([0xEB, 0xF3, 0xFC], [0x22, 0x30, 0x3F]) }
pub fn link() -> Color32 { pick([0x0F, 0x6C, 0xBD], [0x47, 0x9E, 0xF5]) }
fn top_bar_fill() -> Color32 { pick([0x0F, 0x6C, 0xBD], [0x0C, 0x3B, 0x5E]) }
fn search_fill() -> Color32 { pick([0xEB, 0xF3, 0xFC], [0x3D, 0x3D, 0x3D]) }

/// Applies the light or dark look; call again whenever the theme setting changes.
pub fn apply(ctx: &egui::Context, dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
    let mut style = (*ctx.style()).clone();
    style.visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    style.visuals.panel_fill = app_bg();
    style.visuals.window_fill = card();
    style.visuals.extreme_bg_color = if dark { Color32::from_rgb(0x1F, 0x1F, 0x1F) } else { Color32::from_rgb(0xF5, 0xF5, 0xF5) };
    style.visuals.selection.bg_fill = selected();
    style.visuals.selection.stroke = Stroke::new(1.0_f32, link());
    style.visuals.hyperlink_color = link();
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, text());
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text());
    style.visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    style.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    style.visuals.widgets.hovered.weak_bg_fill = nav_hover();
    style.visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    style.visuals.widgets.active.weak_bg_fill = nav_selected();
    style.spacing.item_spacing = Vec2::new(6.0, 6.0);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    for (ts, size) in [
        (egui::TextStyle::Body, 14.0),
        (egui::TextStyle::Button, 14.0),
        (egui::TextStyle::Small, 12.0),
        (egui::TextStyle::Heading, 20.0),
    ] {
        if let Some(f) = style.text_styles.get_mut(&ts) {
            f.size = size;
        }
    }
    ctx.set_style(style);
}

/// A single line of text cut with an ellipsis to fit `width`.
pub fn one_line(
    ui: &egui::Ui,
    text: &str,
    size: f32,
    color: Color32,
    width: f32,
) -> Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.to_owned(), FontId::proportional(size), color);
    job.wrap = egui::text::TextWrapping {
        max_width: width.max(10.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.fonts(|f| f.layout_job(job))
}

/// Text drawn twice with a small offset so it reads as bold.
pub fn bold_galley(painter: &egui::Painter, pos: Pos2, galley: Arc<egui::Galley>, color: Color32) {
    painter.galley(pos, galley.clone(), color);
    painter.galley(pos + Vec2::new(0.6, 0.0), galley, color);
}

pub fn avatar_color(name: &str) -> Color32 {
    const COLORS: [Color32; 8] = [
        Color32::from_rgb(0x00, 0x78, 0xD4),
        Color32::from_rgb(0x8A, 0x3F, 0xC7),
        Color32::from_rgb(0xC2, 0x39, 0xB3),
        Color32::from_rgb(0x03, 0x83, 0x87),
        Color32::from_rgb(0x49, 0x82, 0x05),
        Color32::from_rgb(0xCA, 0x50, 0x10),
        Color32::from_rgb(0x75, 0x0B, 0x1C),
        Color32::from_rgb(0x5C, 0x2E, 0x91),
    ];
    let h = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    COLORS[(h as usize) % COLORS.len()]
}

pub fn initials(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().collect();
    let mut s = String::new();
    if let Some(f) = parts.first() {
        s.extend(f.chars().next());
    }
    if parts.len() > 1 {
        s.extend(parts[parts.len() - 1].chars().next());
    }
    s.to_uppercase()
}

pub fn avatar(painter: &egui::Painter, center: Pos2, radius: f32, name: &str) {
    painter.circle_filled(center, radius, avatar_color(name));
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        initials(name),
        FontId::proportional(radius * 0.8),
        Color32::WHITE,
    );
}

/// Ribbon command button with an icon and a label.
pub fn command(ui: &mut egui::Ui, icon: &str, label: &str, enabled: bool) -> bool {
    let text = egui::RichText::new(format!("{icon}  {label}")).color(if enabled { text() } else { text3() });
    ui.add_enabled(enabled, egui::Button::new(text).min_size(Vec2::new(0.0, 30.0)))
        .clicked()
}

/// A ribbon toggle that shows whether it is on.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str) -> bool {
    let mark = if *on { "☑" } else { "☐" };
    let clicked = command(ui, mark, label, true);
    if clicked {
        *on = !*on;
    }
    clicked
}

pub fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(Color32::WHITE))
            .fill(ACCENT)
            .corner_radius(4.0)
            .min_size(Vec2::new(0.0, 30.0)),
    )
}

pub fn outline_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(egui::Button::new(label).stroke(Stroke::new(1.0_f32, divider())))
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::default()
        .fill(card())
        .corner_radius(8.0)
        .inner_margin(egui::Margin::same(0))
}

/// The tab row above the ribbon commands (Home / View / Help).
pub fn ribbon_tabs(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        for (tab, name) in [
            (crate::RibbonTab::Home, "Home"),
            (crate::RibbonTab::View, "View"),
            (crate::RibbonTab::Help, "Help"),
        ] {
            let on = app.tab == tab;
            let r = ui.add(
                egui::Button::new(egui::RichText::new(name).color(if on { link() } else { text2() }))
                    .frame(false),
            );
            if on {
                let line = Rect::from_min_max(
                    Pos2::new(r.rect.left() + 6.0, r.rect.bottom() - 1.0),
                    Pos2::new(r.rect.right() - 6.0, r.rect.bottom() + 2.0),
                );
                ui.painter().rect_filled(line, 1.5, link());
            }
            if r.clicked() {
                app.tab = tab;
            }
            ui.add_space(10.0);
        }
    });
}

pub fn top_bar(app: &mut App, ctx: &egui::Context) {
    egui::TopBottomPanel::top("top_bar")
        .show_separator_line(false)
        .exact_height(48.0)
        .frame(egui::Frame::default().fill(top_bar_fill()).inner_margin(egui::Margin::symmetric(12, 0)))
        .show(ctx, |ui| {
            let full = ui.max_rect();

            // App launcher: a grid of dots that opens a list of the app's modules.
            let launcher_rect = Rect::from_center_size(Pos2::new(full.left() + 16.0, full.center().y), Vec2::splat(32.0));
            let launcher = ui.interact(launcher_rect, ui.id().with("launcher"), Sense::click());
            if launcher.hovered() {
                ui.painter().rect_filled(launcher_rect, 4.0, Color32::from_white_alpha(40));
            }
            for r in 0..3 {
                for c in 0..3 {
                    ui.painter().circle_filled(
                        Pos2::new(launcher_rect.center().x - 6.0 + c as f32 * 6.0, full.center().y - 6.0 + r as f32 * 6.0),
                        1.6,
                        Color32::WHITE,
                    );
                }
            }
            let launcher_id = ui.id().with("launcher_popup");
            if launcher.on_hover_text("App launcher").clicked() {
                ui.memory_mut(|m| m.toggle_popup(launcher_id));
            }
            let launcher = ui.interact(launcher_rect, ui.id().with("launcher"), Sense::hover());
            egui::popup_below_widget(ui, launcher_id, &launcher, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                ui.set_min_width(180.0);
                if ui.button("✉  Mail").clicked() {
                    app.module = Module::Mail;
                }
                if ui.button("📅  Calendar").clicked() {
                    app.module = Module::Calendar;
                }
                if ui.button("👥  People").clicked() {
                    app.module = Module::People;
                }
            });

            let title = match app.module {
                Module::Mail => "Mail",
                Module::Calendar => "Calendar",
                Module::People => "People",
            };
            ui.painter().text(
                Pos2::new(full.left() + 40.0, full.center().y),
                egui::Align2::LEFT_CENTER,
                title,
                FontId::proportional(16.0),
                Color32::WHITE,
            );

            // Search box in the middle.
            let w = (full.width() * 0.4).clamp(220.0, 560.0);
            let search_rect = Rect::from_center_size(full.center(), Vec2::new(w, 32.0));
            ui.painter().rect_filled(search_rect, 4.0, search_fill());
            ui.painter().text(
                Pos2::new(search_rect.left() + 12.0, search_rect.center().y),
                egui::Align2::LEFT_CENTER,
                "🔍",
                FontId::proportional(14.0),
                text2(),
            );
            let inner = Rect::from_min_max(
                Pos2::new(search_rect.left() + 34.0, search_rect.top() + 5.0),
                Pos2::new(search_rect.right() - 30.0, search_rect.bottom() - 5.0),
            );
            let resp = ui.put(
                inner,
                egui::TextEdit::singleline(&mut app.search)
                    .id(egui::Id::new("search_box"))
                    .hint_text("Search")
                    .frame(false)
                    .text_color(text()),
            );
            if resp.changed() {
                app.module = Module::Mail;
                app.search_folder = None;
                app.compose = None;
                app.selected = app.visible_ids().first().copied();
            }
            if !app.search.is_empty() {
                let x = Rect::from_center_size(
                    Pos2::new(search_rect.right() - 16.0, search_rect.center().y),
                    Vec2::splat(20.0),
                );
                if ui.put(x, egui::Button::new(egui::RichText::new("✖").color(text2())).frame(false)).clicked() {
                    app.search.clear();
                    app.selected = app.visible_ids().first().copied();
                }
            }

            // Right side: settings gear and the account picture, both clickable.
            let gear_rect = Rect::from_center_size(Pos2::new(full.right() - 52.0, full.center().y), Vec2::splat(32.0));
            let gear = ui.interact(gear_rect, ui.id().with("gear"), Sense::click());
            if gear.hovered() {
                ui.painter().rect_filled(gear_rect, 4.0, Color32::from_white_alpha(40));
            }
            ui.painter().text(gear_rect.center(), egui::Align2::CENTER_CENTER, "⚙", FontId::proportional(18.0), Color32::WHITE);
            if gear.on_hover_text("Settings").clicked() {
                app.settings_open = !app.settings_open;
            }

            let av_rect = Rect::from_center_size(Pos2::new(full.right() - 16.0, full.center().y), Vec2::splat(32.0));
            let av = ui.interact(av_rect, ui.id().with("account"), Sense::click());
            ui.painter().circle_filled(av_rect.center(), 15.0, Color32::from_rgb(0xDE, 0xEC, 0xF9));
            ui.painter().text(
                av_rect.center(),
                egui::Align2::CENTER_CENTER,
                initials(&app.store.account_name),
                FontId::proportional(12.0),
                ACCENT_DARK,
            );
            let account_id = ui.id().with("account_popup");
            if av.clicked() {
                ui.memory_mut(|m| m.toggle_popup(account_id));
            }
            let av = ui.interact(av_rect, ui.id().with("account"), Sense::hover());
            egui::popup_below_widget(ui, account_id, &av, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                ui.set_min_width(240.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                    avatar(ui.painter(), r.center(), 22.0, &app.store.account_name);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&app.store.account_name).strong().color(text()));
                        ui.label(egui::RichText::new(&app.store.account_addr).color(text2()));
                        ui.label(egui::RichText::new(&app.store.account_kind).size(11.0).color(text3()));
                    });
                });
                ui.separator();
                if ui.button("⚙  Account settings").clicked() {
                    app.settings_open = true;
                    app.settings_page = crate::settings::Page::EmailAccounts;
                    ui.memory_mut(|m| m.close_popup());
                }
            });
        });
}

pub fn app_rail(app: &mut App, ctx: &egui::Context) {
    egui::SidePanel::left("app_rail")
        .show_separator_line(false)
        .exact_width(56.0)
        .resizable(false)
        .frame(egui::Frame::default().fill(app_bg()).inner_margin(egui::Margin::symmetric(4, 8)))
        .show(ctx, |ui| {
            for (module, icon, label) in [
                (Module::Mail, "✉", "Mail"),
                (Module::Calendar, "📅", "Calendar"),
                (Module::People, "👥", "People"),
            ] {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(48.0, 52.0), Sense::click());
                let on = app.module == module;
                let p = ui.painter();
                if on {
                    p.rect_filled(rect, 6.0, card());
                    p.rect_filled(
                        Rect::from_min_size(Pos2::new(rect.left(), rect.top() + 14.0), Vec2::new(3.0, 24.0)),
                        2.0,
                        ACCENT,
                    );
                } else if resp.hovered() {
                    p.rect_filled(rect, 6.0, nav_hover());
                }
                let color = if on { link() } else { text2() };
                p.text(rect.center() - Vec2::new(0.0, 8.0), egui::Align2::CENTER_CENTER, icon, FontId::proportional(20.0), color);
                p.text(rect.center() + Vec2::new(0.0, 14.0), egui::Align2::CENTER_CENTER, label, FontId::proportional(10.0), color);
                if resp.on_hover_text(label).clicked() {
                    app.module = module;
                }
                ui.add_space(4.0);
            }
            // Settings at the bottom of the rail too.
            let bottom = ui.max_rect().bottom();
            let rect = Rect::from_min_size(Pos2::new(ui.max_rect().left(), bottom - 48.0), Vec2::new(48.0, 44.0));
            let resp = ui.interact(rect, ui.id().with("rail_settings"), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(rect, 6.0, nav_hover());
            }
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "⚙", FontId::proportional(18.0), text2());
            if resp.on_hover_text("Settings").clicked() {
                app.settings_open = true;
            }
        });
}

pub fn toast(app: &mut App, ctx: &egui::Context) {
    let now = ctx.input(|i| i.time);
    let Some((msg, until)) = app.toast.clone() else { return };
    if now > until {
        app.toast = None;
        app.undo = None;
        app.undo_send = None;
        return;
    }
    ctx.request_repaint();
    let mut do_undo = false;
    egui::Area::new(egui::Id::new("toast"))
        .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -24.0))
        .show(ctx, |ui| {
            egui::Frame::default()
                .fill(Color32::from_rgb(0x29, 0x29, 0x29))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(msg).color(Color32::WHITE));
                        if app.undo.is_some() || app.undo_send.is_some() {
                            ui.add_space(12.0);
                            if ui
                                .add(egui::Button::new(egui::RichText::new("Undo").color(Color32::from_rgb(0x47, 0x9E, 0xF5))).frame(false))
                                .clicked()
                            {
                                do_undo = true;
                            }
                        }
                    });
                });
        });
    if do_undo {
        if app.undo_send.is_some() {
            crate::mail::undo_send(app, ctx);
        } else {
            crate::mail::undo(app, ctx);
        }
    }
}
