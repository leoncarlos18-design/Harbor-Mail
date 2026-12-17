//! The Settings window, laid out like the original's: a search box and sections on the left,
//! the section's pages in the middle and the page's options on the right.
//! Every change applies at once and is saved with the mailbox.

use crate::data::*;
use crate::theme::{self, *};
use crate::App;
use eframe::egui::{self, Color32, RichText, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Accounts,
    DataFiles,
    General,
    Mail,
    Calendar,
    People,
    Subscription,
    Copilot,
}

impl Section {
    const ALL: [Section; 8] = [
        Section::Accounts,
        Section::DataFiles,
        Section::General,
        Section::Mail,
        Section::Calendar,
        Section::People,
        Section::Subscription,
        Section::Copilot,
    ];
    fn label(self) -> &'static str {
        match self {
            Section::Accounts => "👤  Accounts",
            Section::DataFiles => "🗋  Data files",
            Section::General => "⚙  General",
            Section::Mail => "✉  Mail",
            Section::Calendar => "📅  Calendar",
            Section::People => "👥  People",
            Section::Subscription => "★  Subscription",
            Section::Copilot => "✨  Copilot",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    EmailAccounts,
    Signatures,
    Categories,
    AutoReplies,
    Storage,
    DataFiles,
    Language,
    Appearance,
    Notifications,
    Accessibility,
    Startup,
    About,
    MessageList,
    ReadingPane,
    FolderPane,
    Compose,
    Templates,
    QuickParts,
    SmartSuggestions,
    Attachments,
    Rules,
    CondFormatting,
    Sweep,
    Junk,
    QuickSteps,
    SearchFolders,
    CustomizeActions,
    SyncEmail,
    MessageHandling,
    Forwarding,
    Subscriptions,
    Ldap,
    CalendarView,
    Events,
    PeopleView,
    SubscriptionInfo,
    CopilotInfo,
}

impl Page {
    const ALL: [Page; 37] = [
        Page::EmailAccounts,
        Page::Signatures,
        Page::Categories,
        Page::AutoReplies,
        Page::Storage,
        Page::DataFiles,
        Page::Language,
        Page::Appearance,
        Page::Notifications,
        Page::Accessibility,
        Page::Startup,
        Page::About,
        Page::MessageList,
        Page::ReadingPane,
        Page::FolderPane,
        Page::Compose,
        Page::Templates,
        Page::QuickParts,
        Page::SmartSuggestions,
        Page::Attachments,
        Page::Rules,
        Page::CondFormatting,
        Page::Sweep,
        Page::Junk,
        Page::QuickSteps,
        Page::SearchFolders,
        Page::CustomizeActions,
        Page::SyncEmail,
        Page::MessageHandling,
        Page::Forwarding,
        Page::Subscriptions,
        Page::Ldap,
        Page::CalendarView,
        Page::Events,
        Page::PeopleView,
        Page::SubscriptionInfo,
        Page::CopilotInfo,
    ];

    pub fn section(self) -> Section {
        use Page::*;
        match self {
            EmailAccounts | Signatures | Categories | AutoReplies | Storage => Section::Accounts,
            DataFiles => Section::DataFiles,
            Language | Appearance | Notifications | Accessibility | Startup | About => Section::General,
            CalendarView | Events => Section::Calendar,
            PeopleView => Section::People,
            SubscriptionInfo => Section::Subscription,
            CopilotInfo => Section::Copilot,
            _ => Section::Mail,
        }
    }

    pub fn label(self) -> &'static str {
        use Page::*;
        match self {
            EmailAccounts => "Email accounts",
            Signatures => "Signatures",
            Categories => "Categories",
            AutoReplies => "Automatic replies",
            Storage => "Storage",
            DataFiles => "Data files",
            Language => "Language and time",
            Appearance => "Appearance",
            Notifications => "Notifications",
            Accessibility => "Accessibility",
            Startup => "Startup",
            About => "About",
            MessageList => "Message List",
            ReadingPane => "Reading Pane",
            FolderPane => "Folder pane",
            Compose => "Compose",
            Templates => "Templates",
            QuickParts => "Quick Parts",
            SmartSuggestions => "Smart suggestions",
            Attachments => "Attachments",
            Rules => "Rules",
            CondFormatting => "Conditional formatting",
            Sweep => "Sweep",
            Junk => "Junk email",
            QuickSteps => "Quick steps",
            SearchFolders => "Search folders",
            CustomizeActions => "Customize actions",
            SyncEmail => "Sync email",
            MessageHandling => "Message handling",
            Forwarding => "Forwarding",
            Subscriptions => "Subscriptions",
            Ldap => "LDAP",
            CalendarView => "View",
            Events => "Events",
            PeopleView => "People view",
            SubscriptionInfo => "Subscription",
            CopilotInfo => "Copilot",
        }
    }

    /// Extra words the settings search matches.
    fn keywords(self) -> &'static str {
        use Page::*;
        match self {
            EmailAccounts => "name address account type profile",
            Signatures => "signature sign-off",
            Categories => "color colour tag label",
            AutoReplies => "out of office away vacation",
            Storage => "space size empty",
            DataFiles => "export import backup file",
            Language => "date time clock format 24-hour",
            Appearance => "theme dark light mode",
            Notifications => "sound alert desktop",
            Accessibility => "keyboard shortcuts",
            Startup => "open start launch",
            MessageList => "focused other text size spacing density conversation group preview sort",
            ReadingPane => "mark as read position bottom right hide",
            FolderPane => "favorites unread count",
            Compose => "bcc undo send",
            SmartSuggestions => "suggested replies",
            Rules => "filter automatic move",
            CondFormatting => "color colour highlight",
            Sweep => "clean delete sender",
            Junk => "spam block safe senders",
            QuickSteps => "one click actions",
            SearchFolders => "saved search",
            CustomizeActions => "toolbar ribbon buttons",
            MessageHandling => "delete confirm empty exit",
            Forwarding => "forward redirect",
            Subscriptions => "unsubscribe newsletter",
            CalendarView => "week start monday numbers",
            Events => "duration length meeting",
            PeopleView => "contacts sort name",
            _ => "",
        }
    }
}

/// Text typed into the settings forms before it is added.
#[derive(Default)]
pub struct Forms {
    pub search: String,
    new_blocked: String,
    new_safe: String,
    rule_name: String,
    rule_text: String,
    rule_field: Option<RuleField>,
    rule_action: Option<RuleAction>,
    cf_name: String,
    cf_text: String,
    cf_field: Option<RuleField>,
    cf_color: [u8; 3],
    sweep_sender: String,
    sweep_mode: Option<SweepMode>,
    qs_name: String,
    qs_move: Option<Folder>,
    qs_read: bool,
    qs_flag: bool,
    qs_pin: bool,
    snip_name: String,
    snip_text: String,
    sf_name: String,
    sf_query: String,
    sf_unread: bool,
    sf_flagged: bool,
    cat_name: String,
    cat_color: [u8; 3],
    path: String,
    status: String,
}

pub fn window(app: &mut App, ctx: &egui::Context) {
    if !app.settings_open {
        return;
    }
    let before = serde_json::to_string(&app.store.settings).unwrap_or_default();
    let before_account = (app.store.account_name.clone(), app.store.account_addr.clone(), app.store.account_kind.clone());
    let screen = ctx.screen_rect();
    let size = Vec2::new((screen.width() - 60.0).clamp(560.0, 1060.0), (screen.height() - 90.0).clamp(400.0, 660.0));
    let mut open = true;
    egui::Window::new("Settings")
        .id(egui::Id::new("settings_window"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .fixed_size(size)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, 10.0))
        .frame(egui::Frame::window(&ctx.style()).fill(card()).inner_margin(egui::Margin::same(0)))
        .show(ctx, |ui| {
            ui.set_min_size(size);
            egui::SidePanel::left("settings_sections")
                .exact_width(200.0)
                .resizable(false)
                .frame(egui::Frame::default().fill(app_bg()).inner_margin(egui::Margin::symmetric(10, 12)))
                .show_inside(ui, |ui| sections(app, ui));
            egui::SidePanel::left("settings_pages")
                .exact_width(200.0)
                .resizable(false)
                .frame(egui::Frame::default().fill(app_bg()).inner_margin(egui::Margin::symmetric(8, 12)))
                .show_inside(ui, |ui| pages(app, ui));
            egui::CentralPanel::default()
                .frame(egui::Frame::default().fill(card()).inner_margin(egui::Margin::symmetric(20, 14)))
                .show_inside(ui, |ui| {
                    ui.label(RichText::new(app.settings_page.label()).size(20.0).color(text()));
                    ui.add_space(4.0);
                    ui.separator();
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_width(ui.available_width() - 8.0);
                        page(app, ui, ctx);
                    });
                });
        });
    if !open {
        app.settings_open = false;
    }

    let after = serde_json::to_string(&app.store.settings).unwrap_or_default();
    let account_now = (app.store.account_name.clone(), app.store.account_addr.clone(), app.store.account_kind.clone());
    if after != before || account_now != before_account {
        app.apply_look(ctx);
        app.selected = match app.selected {
            Some(id) if app.visible_ids().contains(&id) => Some(id),
            _ => app.visible_ids().first().copied(),
        };
        app.changed();
    }
}

fn sections(app: &mut App, ui: &mut egui::Ui) {
    ui.add(
        egui::TextEdit::singleline(&mut app.forms.search)
            .id(egui::Id::new("settings_search"))
            .hint_text("🔍 Search settings")
            .desired_width(f32::INFINITY),
    );
    ui.add_space(10.0);
    let current = app.settings_page.section();
    ui.spacing_mut().button_padding = Vec2::new(10.0, 7.0);
    ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
    for s in Section::ALL {
        let on = current == s && app.forms.search.trim().is_empty();
        let label = RichText::new(s.label()).color(if on { text() } else { text2() });
        let r = ui.selectable_label(on, if on { label.strong() } else { label });
        if r.clicked() {
            app.forms.search.clear();
            if let Some(p) = Page::ALL.iter().find(|p| p.section() == s) {
                app.settings_page = *p;
            }
        }
    }
    });
}

fn pages(app: &mut App, ui: &mut egui::Ui) {
    let q = app.forms.search.trim().to_lowercase();
    let list: Vec<Page> = if q.is_empty() {
        Page::ALL.iter().copied().filter(|p| p.section() == app.settings_page.section()).collect()
    } else {
        Page::ALL
            .iter()
            .copied()
            .filter(|p| p.label().to_lowercase().contains(&q) || p.keywords().contains(&q))
            .collect()
    };
    if !q.is_empty() {
        ui.label(RichText::new(format!("{} results", list.len())).size(12.0).color(text2()));
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().button_padding = Vec2::new(12.0, 6.0);
        ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
        for p in list {
            let on = app.settings_page == p;
            let text_s = if q.is_empty() { p.label().to_string() } else { format!("{} › {}", p.section().label().split_whitespace().last().unwrap_or(""), p.label()) };
            let label = RichText::new(text_s).color(if on { text() } else { text2() });
            let r = ui.selectable_label(on, if on { label.strong() } else { label });
            if on {
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(r.rect.left_top() + Vec2::new(0.0, 6.0), Vec2::new(3.0, r.rect.height() - 12.0)),
                    1.5,
                    link(),
                );
            }
            if r.clicked() {
                app.settings_page = p;
            }
        }
        });
    });
}

fn heading(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(title).size(15.0).strong().color(text()));
    ui.add_space(2.0);
}

fn note(ui: &mut egui::Ui, text_s: &str) {
    ui.label(RichText::new(text_s).size(12.5).color(text2()));
}

fn divider(ui: &mut egui::Ui) {
    ui.add_space(8.0);
    ui.separator();
}

fn folder_combo(ui: &mut egui::Ui, id: &str, value: &mut Option<Folder>, none_label: &str) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(value.map(|f| f.label()).unwrap_or(none_label))
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, none_label);
            for f in Folder::ALL {
                if f != Folder::Drafts {
                    ui.selectable_value(value, Some(f), f.label());
                }
            }
        });
}

fn field_combo(ui: &mut egui::Ui, id: &str, value: &mut Option<RuleField>) {
    let current = value.unwrap_or(RuleField::From);
    egui::ComboBox::from_id_salt(id).selected_text(current.label()).show_ui(ui, |ui| {
        for f in RuleField::ALL {
            if ui.selectable_label(current == f, f.label()).clicked() {
                *value = Some(f);
            }
        }
    });
}

const SWATCHES: [[u8; 3]; 8] = [
    [0xD1, 0x34, 0x38],
    [0xCA, 0x50, 0x10],
    [0xC1, 0x9C, 0x00],
    [0x10, 0x7C, 0x10],
    [0x03, 0x83, 0x87],
    [0x00, 0x78, 0xD4],
    [0x8A, 0x3F, 0xC7],
    [0xC2, 0x39, 0xB3],
];

fn swatch_picker(ui: &mut egui::Ui, color: &mut [u8; 3]) {
    ui.horizontal(|ui| {
        for c in SWATCHES {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::click());
            ui.painter().circle_filled(r.center(), 9.0, Color32::from_rgb(c[0], c[1], c[2]));
            if *color == c {
                ui.painter().circle_stroke(r.center(), 10.5, egui::Stroke::new(2.0_f32, text()));
            }
            if resp.clicked() {
                *color = c;
            }
        }
    });
}

fn dot(ui: &mut egui::Ui, c: [u8; 3]) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 6.0, Color32::from_rgb(c[0], c[1], c[2]));
}

fn snippet_page(ui: &mut egui::Ui, list: &mut Vec<Snippet>, forms: &mut Forms, what: &str) {
    note(ui, &format!("Saved {what} appear under the {what} button while you write a message."));
    let mut remove = None;
    for (i, s) in list.iter_mut().enumerate() {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(220.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("🗑 Remove").clicked() {
                        remove = Some(i);
                    }
                });
            });
            ui.add(egui::TextEdit::multiline(&mut s.text).desired_rows(2).desired_width(f32::INFINITY));
        });
    }
    if let Some(i) = remove {
        list.remove(i);
    }
    heading(ui, &format!("New {}", what.trim_end_matches('s')));
    ui.add(egui::TextEdit::singleline(&mut forms.snip_name).hint_text("Name").desired_width(260.0));
    ui.add(egui::TextEdit::multiline(&mut forms.snip_text).hint_text("Text").desired_rows(3).desired_width(f32::INFINITY));
    if primary_button(ui, "+ Add").clicked() && !forms.snip_name.trim().is_empty() {
        list.push(Snippet { name: forms.snip_name.trim().into(), text: forms.snip_text.clone() });
        forms.snip_name.clear();
        forms.snip_text.clear();
    }
}

fn page(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    match app.settings_page {
        Page::EmailAccounts => {
            crate::accounts_ui::page(app, ui, ctx);
            divider(ui);
            heading(ui, "Mail kept on this computer");
            egui::Grid::new("acct").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
                ui.label("Display name");
                ui.add(egui::TextEdit::singleline(&mut app.store.account_name).desired_width(280.0));
                ui.end_row();
                ui.label("Email address");
                ui.add(egui::TextEdit::singleline(&mut app.store.account_addr).desired_width(280.0));
                ui.end_row();
                ui.label("Account type");
                egui::ComboBox::from_id_salt("acct_kind")
                    .selected_text(app.store.account_kind.clone())
                    .width(280.0)
                    .show_ui(ui, |ui| {
                        for k in ACCOUNT_KINDS {
                            ui.selectable_value(&mut app.store.account_kind, k.to_string(), k);
                        }
                    });
                ui.end_row();
            });
            note(ui, "This mailbox stays on this computer. Connected accounts above sync with their servers.");
            divider(ui);
            heading(ui, "Start over");
            if outline_button(ui, "↺  Restore the sample mailbox").clicked() {
                let settings = app.store.settings.clone();
                app.store = Store::sample();
                app.store.settings = settings;
                app.selected = None;
                app.compose = None;
                app.notify(ctx, "Sample mailbox restored");
                app.changed();
            }
            note(ui, "Replaces all messages, events and contacts with the starting samples. Settings are kept.");
        }
        Page::Signatures => {
            let s = &mut app.store.settings;
            heading(ui, "Email signature");
            ui.add(egui::TextEdit::multiline(&mut s.signature).desired_rows(6).desired_width(f32::INFINITY).hint_text("Type your signature"));
            heading(ui, "Select default signatures");
            ui.checkbox(&mut s.auto_signature, "Add my signature to new messages, replies and forwards");
        }
        Page::Categories => {
            note(ui, "Categories colour-code messages. Use Categorize on a message to apply them.");
            let mut remove = None;
            let cats = &mut app.store.settings.categories;
            for (i, c) in cats.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    dot(ui, c.color);
                    ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(220.0));
                    if ui.small_button("🗑").on_hover_text("Delete category").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                let name = cats.remove(i).name;
                for m in app.store.messages.iter_mut() {
                    m.categories.retain(|c| *c != name);
                }
            }
            heading(ui, "Create category");
            ui.add(egui::TextEdit::singleline(&mut app.forms.cat_name).hint_text("Name").desired_width(260.0));
            if app.forms.cat_color == [0, 0, 0] {
                app.forms.cat_color = SWATCHES[5];
            }
            swatch_picker(ui, &mut app.forms.cat_color);
            if primary_button(ui, "+ Create").clicked() && !app.forms.cat_name.trim().is_empty() {
                app.store.settings.categories.push(Category { name: app.forms.cat_name.trim().into(), color: app.forms.cat_color });
                app.forms.cat_name.clear();
            }
        }
        Page::AutoReplies => {
            let s = &mut app.store.settings;
            ui.checkbox(&mut s.auto_reply, "Turn on automatic replies");
            note(ui, "While this is on, a banner shows at the top of your mail, and each message that arrives gets this reply.");
            ui.add_enabled(s.auto_reply, egui::TextEdit::multiline(&mut s.auto_reply_text).desired_rows(5).desired_width(f32::INFINITY));
        }
        Page::Storage => {
            let total: u64 = app.store.messages.iter().map(|m| m.size()).sum();
            heading(ui, &format!("Mailbox uses {}", size_text(total)));
            let mut empty = None;
            egui::Grid::new("storage").num_columns(4).spacing([18.0, 8.0]).striped(true).show(ui, |ui| {
                ui.label(RichText::new("Folder").strong());
                ui.label(RichText::new("Messages").strong());
                ui.label(RichText::new("Size").strong());
                ui.label("");
                ui.end_row();
                for f in Folder::ALL {
                    let items: Vec<&Message> = app.store.messages.iter().filter(|m| m.folder == f).collect();
                    ui.label(f.label());
                    ui.label(items.len().to_string());
                    ui.label(size_text(items.iter().map(|m| m.size()).sum()));
                    if matches!(f, Folder::Deleted | Folder::Junk) && !items.is_empty() && ui.small_button("Empty").clicked() {
                        empty = Some(f);
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
            if let Some(f) = empty {
                app.store.messages.retain(|m| m.folder != f);
                app.notify(ctx, format!("{} emptied", f.label()));
                app.changed();
            }
        }
        Page::DataFiles => {
            if app.forms.path.is_empty() {
                app.forms.path = Store::default_export_path().display().to_string();
            }
            heading(ui, "Where your mail is kept");
            note(ui, &Store::path().display().to_string());
            divider(ui);
            heading(ui, "Export or import a data file");
            ui.add(egui::TextEdit::singleline(&mut app.forms.path).desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                if primary_button(ui, "Export").clicked() {
                    app.forms.status = match app.store.export_to(std::path::Path::new(app.forms.path.trim())) {
                        Ok(()) => format!("Saved to {}", app.forms.path.trim()),
                        Err(e) => format!("Couldn't export: {e}"),
                    };
                }
                if outline_button(ui, "Import (replaces everything)").clicked() {
                    match Store::import_from(std::path::Path::new(app.forms.path.trim())) {
                        Ok(s) => {
                            app.store = s;
                            app.selected = None;
                            app.compose = None;
                            app.forms.status = "Imported".into();
                            app.changed();
                        }
                        Err(e) => app.forms.status = format!("Couldn't import: {e}"),
                    }
                }
            });
            if !app.forms.status.is_empty() {
                note(ui, &app.forms.status);
            }
        }
        Page::Language => {
            let s = &mut app.store.settings;
            heading(ui, "Date format");
            for (d, l) in [
                (DateFormat::MonthFirst, "12/31/2026"),
                (DateFormat::DayFirst, "31/12/2026"),
                (DateFormat::YearFirst, "2026-12-31"),
            ] {
                ui.radio_value(&mut s.date_format, d, l);
            }
            heading(ui, "Time format");
            ui.radio_value(&mut s.clock_24h, false, "1:30 PM");
            ui.radio_value(&mut s.clock_24h, true, "13:30");
        }
        Page::Appearance => {
            let s = &mut app.store.settings;
            heading(ui, "Theme");
            ui.horizontal(|ui| {
                ui.radio_value(&mut s.theme, ThemeMode::Light, "☀ Light");
                ui.radio_value(&mut s.theme, ThemeMode::Dark, "🌙 Dark");
            });
            divider(ui);
            heading(ui, "Text size and spacing");
            note(ui, "Fits content on your screen without changing received or sent emails.");
            ui.radio_value(&mut s.text_size, TextSize::Small, "Small");
            ui.radio_value(&mut s.text_size, TextSize::Medium, "Medium");
            ui.radio_value(&mut s.text_size, TextSize::Large, "Large");
        }
        Page::Notifications => {
            let s = &mut app.store.settings;
            ui.checkbox(&mut s.notify_desktop, "Show a notification when new mail arrives");
            ui.checkbox(&mut s.notify_sound, "Play a sound with notifications");
            note(ui, "New mail arrives when you send a message to your own address.");
        }
        Page::Accessibility => {
            heading(ui, "Keyboard shortcuts");
            if outline_button(ui, "⌨  Show keyboard shortcuts").clicked() {
                app.shortcuts_open = true;
            }
            heading(ui, "Text size");
            let s = &mut app.store.settings;
            ui.horizontal(|ui| {
                ui.radio_value(&mut s.text_size, TextSize::Small, "Small");
                ui.radio_value(&mut s.text_size, TextSize::Medium, "Medium");
                ui.radio_value(&mut s.text_size, TextSize::Large, "Large");
            });
        }
        Page::Startup => {
            let s = &mut app.store.settings;
            heading(ui, "Open this when the app starts");
            ui.radio_value(&mut s.start_module, "Mail".into(), "Mail");
            ui.radio_value(&mut s.start_module, "Calendar".into(), "Calendar");
            ui.radio_value(&mut s.start_module, "People".into(), "People");
        }
        Page::About => {
            ui.label(RichText::new("Mail Desk").size(18.0).color(text()));
            ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
            note(ui, "Mail, calendar and people kept on this computer.");
        }
        Page::MessageList => {
            let s = &mut app.store.settings;
            heading(ui, "Focused Inbox");
            note(ui, "Do you want your email sorted to help you focus on what matters most?");
            ui.checkbox(&mut s.focused_inbox, "Sort messages into Focused and Other");
            divider(ui);
            heading(ui, "Text size and spacing");
            note(ui, "Fits content on your screen without affecting received or sent emails.");
            ui.radio_value(&mut s.text_size, TextSize::Small, "Small");
            ui.radio_value(&mut s.text_size, TextSize::Medium, "Medium");
            ui.radio_value(&mut s.text_size, TextSize::Large, "Large");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Spacing");
                for d in [Density::Spacious, Density::Cozy, Density::Compact] {
                    ui.radio_value(&mut s.density, d, d.label());
                }
            });
            divider(ui);
            heading(ui, "Message organization");
            note(ui, "How do you want your Message List organized?");
            ui.radio_value(&mut s.grouping, Grouping::Conversation, "Group messages by conversation");
            ui.radio_value(&mut s.grouping, Grouping::Branches, "Group messages by branches within conversations");
            ui.radio_value(&mut s.grouping, Grouping::None, "Do not group messages");
            let grouped = s.grouping != Grouping::None;
            note(ui, "How do you want your reading pane to be organized?");
            ui.add_enabled_ui(grouped, |ui| {
                ui.radio_value(&mut s.pane_whole_conversation, true, "Show all messages from selected conversation");
                ui.radio_value(&mut s.pane_whole_conversation, false, "Show only selected message");
            });
            note(ui, "Do you want to see deleted items in your conversations?");
            ui.add_enabled(grouped, egui::Checkbox::new(&mut s.show_deleted_in_conversation, "Show deleted items"));
            divider(ui);
            heading(ui, "Message preview and sender image");
            ui.checkbox(&mut s.show_preview, "Show preview text");
            ui.checkbox(&mut s.show_avatars, "Show sender image");
            heading(ui, "Sort by");
            ui.horizontal(|ui| {
                for o in [SortBy::Date, SortBy::From, SortBy::Subject] {
                    ui.radio_value(&mut s.sort, o, o.label());
                }
            });
        }
        Page::ReadingPane => {
            let s = &mut app.store.settings;
            heading(ui, "Reading pane");
            for p in [PanePosition::Right, PanePosition::Bottom, PanePosition::Hidden] {
                ui.radio_value(&mut s.reading_pane, p, p.label());
            }
            divider(ui);
            heading(ui, "Mark as read");
            ui.radio_value(&mut s.mark_read, MarkRead::OnSelect, "Mark items as read when the selection changes");
            ui.horizontal(|ui| {
                ui.radio_value(&mut s.mark_read, MarkRead::AfterDelay, "Mark items as read when viewed in the reading pane for");
                ui.add(egui::DragValue::new(&mut s.mark_read_delay).range(1..=60).suffix(" s"));
            });
            ui.radio_value(&mut s.mark_read, MarkRead::Never, "Don't automatically mark items as read");
        }
        Page::FolderPane => {
            let s = &mut app.store.settings;
            ui.checkbox(&mut s.show_unread_counts, "Show unread message counts");
            ui.checkbox(&mut s.show_favorites, "Show the Favorites section");
            heading(ui, "Favorites");
            for f in Folder::ALL {
                let mut on = s.favorites.contains(&f);
                if ui.checkbox(&mut on, f.label()).changed() {
                    if on {
                        s.favorites.push(f);
                    } else {
                        s.favorites.retain(|x| *x != f);
                    }
                }
            }
        }
        Page::Compose => {
            let s = &mut app.store.settings;
            heading(ui, "Message fields");
            ui.checkbox(&mut s.always_show_bcc, "Always show Bcc");
            divider(ui);
            heading(ui, "Undo send");
            note(ui, "Wait this long before sending, so you can cancel with Undo.");
            ui.add(egui::Slider::new(&mut s.undo_send_secs, 0..=10).suffix(" seconds"));
            divider(ui);
            heading(ui, "Signature");
            ui.checkbox(&mut s.auto_signature, "Add my signature automatically");
            if ui.link("Edit signature").clicked() {
                app.settings_page = Page::Signatures;
            }
        }
        Page::Templates => {
            let list = &mut app.store.settings.templates;
            snippet_page(ui, list, &mut app.forms, "templates");
        }
        Page::QuickParts => {
            let list = &mut app.store.settings.quick_parts;
            snippet_page(ui, list, &mut app.forms, "quick parts");
        }
        Page::SmartSuggestions => {
            let s = &mut app.store.settings;
            ui.checkbox(&mut s.smart_suggestions, "Show suggested replies");
            note(ui, "Offers short replies (Thanks!, Sounds good, Got it) under a message you are reading.");
        }
        Page::Attachments => {
            let s = &mut app.store.settings;
            heading(ui, "When adding files");
            ui.radio_value(&mut s.attach_as_copy, true, "Attach a copy of the file");
            ui.radio_value(&mut s.attach_as_copy, false, "Attach a link to the file on this computer");
            note(ui, "Use 📎 Attach while writing a message to add a file.");
        }
        Page::Rules => {
            note(ui, "Rules run on messages that arrive in your Inbox. You can also run them on the Inbox now.");
            let mut remove = None;
            for (i, r) in app.store.settings.rules.iter_mut().enumerate() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut r.enabled, RichText::new(&r.name).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("🗑").clicked() {
                                remove = Some(i);
                            }
                        });
                    });
                    note(ui, &format!("If {} “{}”, {}", r.field.label().to_lowercase(), r.contains, r.action.label().to_lowercase()));
                });
            }
            if let Some(i) = remove {
                app.store.settings.rules.remove(i);
            }
            if outline_button(ui, "▶  Run rules on the Inbox now").clicked() {
                let ids: Vec<u64> = app.store.messages.iter().filter(|m| m.folder == Folder::Inbox).map(|m| m.id).collect();
                let n = ids.iter().filter(|id| !app.store.apply_rules(**id).is_empty()).count();
                app.notify(ctx, format!("Rules changed {n} messages"));
                app.changed();
            }
            heading(ui, "Add a new rule");
            ui.add(egui::TextEdit::singleline(&mut app.forms.rule_name).hint_text("Name your rule").desired_width(300.0));
            ui.horizontal(|ui| {
                field_combo(ui, "rule_field", &mut app.forms.rule_field);
                ui.add(egui::TextEdit::singleline(&mut app.forms.rule_text).hint_text("text").desired_width(180.0));
            });
            let action = app.forms.rule_action.unwrap_or(RuleAction::MoveTo(Folder::Archive));
            egui::ComboBox::from_id_salt("rule_action").selected_text(action.label()).show_ui(ui, |ui| {
                for a in RuleAction::all() {
                    if ui.selectable_label(a == action, a.label()).clicked() {
                        app.forms.rule_action = Some(a);
                    }
                }
            });
            if primary_button(ui, "Save rule").clicked() && !app.forms.rule_text.trim().is_empty() {
                let name = if app.forms.rule_name.trim().is_empty() { app.forms.rule_text.trim().to_string() } else { app.forms.rule_name.trim().to_string() };
                app.store.settings.rules.push(Rule {
                    name,
                    field: app.forms.rule_field.unwrap_or(RuleField::From),
                    contains: app.forms.rule_text.trim().into(),
                    action,
                    enabled: true,
                });
                app.forms.rule_name.clear();
                app.forms.rule_text.clear();
            }
        }
        Page::CondFormatting => {
            note(ui, "Colour the sender and subject of matching messages in the message list.");
            let mut remove = None;
            for (i, c) in app.store.settings.cond_formats.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut c.enabled, "");
                    dot(ui, c.color);
                    ui.label(RichText::new(&c.name).strong());
                    note(ui, &format!("{} “{}”", c.field.label().to_lowercase(), c.contains));
                    if ui.small_button("🗑").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                app.store.settings.cond_formats.remove(i);
            }
            heading(ui, "Add a rule");
            ui.add(egui::TextEdit::singleline(&mut app.forms.cf_name).hint_text("Name").desired_width(260.0));
            ui.horizontal(|ui| {
                field_combo(ui, "cf_field", &mut app.forms.cf_field);
                ui.add(egui::TextEdit::singleline(&mut app.forms.cf_text).hint_text("text").desired_width(180.0));
            });
            if app.forms.cf_color == [0, 0, 0] {
                app.forms.cf_color = SWATCHES[0];
            }
            swatch_picker(ui, &mut app.forms.cf_color);
            if primary_button(ui, "Save").clicked() && !app.forms.cf_text.trim().is_empty() {
                app.store.settings.cond_formats.push(CondFormat {
                    name: if app.forms.cf_name.trim().is_empty() { app.forms.cf_text.trim().into() } else { app.forms.cf_name.trim().into() },
                    field: app.forms.cf_field.unwrap_or(RuleField::From),
                    contains: app.forms.cf_text.trim().into(),
                    color: app.forms.cf_color,
                    enabled: true,
                });
                app.forms.cf_name.clear();
                app.forms.cf_text.clear();
            }
        }
        Page::Sweep => {
            note(ui, "Sweep rules clean up Inbox messages from a sender each time the app starts, or now. Swept messages go to Deleted Items.");
            let mut remove = None;
            for (i, s) in app.store.settings.sweeps.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&s.sender).strong());
                    note(ui, s.mode.label());
                    if ui.small_button("🗑").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if app.store.settings.sweeps.is_empty() {
                note(ui, "No sweep rules yet. Use Sweep on a message, or add one here.");
            }
            if let Some(i) = remove {
                app.store.settings.sweeps.remove(i);
            }
            heading(ui, "Add a sweep rule");
            ui.add(egui::TextEdit::singleline(&mut app.forms.sweep_sender).hint_text("sender@example.com").desired_width(260.0));
            let mode = app.forms.sweep_mode.unwrap_or(SweepMode::KeepLatest);
            for m in SweepMode::ALL {
                if ui.radio(mode == m, m.label()).clicked() {
                    app.forms.sweep_mode = Some(m);
                }
            }
            ui.horizontal(|ui| {
                if primary_button(ui, "Add").clicked() && app.forms.sweep_sender.contains('@') {
                    app.store.settings.sweeps.push(SweepRule { sender: app.forms.sweep_sender.trim().into(), mode });
                    app.forms.sweep_sender.clear();
                }
                if outline_button(ui, "▶  Run sweep rules now").clicked() {
                    let n = app.store.run_sweeps();
                    app.notify(ctx, format!("Swept {n} messages"));
                    app.changed();
                }
            });
        }
        Page::Junk => {
            let s = &mut app.store.settings;
            ui.checkbox(&mut s.junk_filter, "Send messages from blocked senders to Junk Email");
            for (title, list, input) in [
                ("Blocked senders and domains", &mut s.blocked, &mut app.forms.new_blocked),
                ("Safe senders and domains", &mut s.safe, &mut app.forms.new_safe),
            ] {
                divider(ui);
                heading(ui, title);
                let mut remove = None;
                for (i, a) in list.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(a);
                        if ui.small_button("🗑").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if list.is_empty() {
                    note(ui, "None yet.");
                }
                if let Some(i) = remove {
                    list.remove(i);
                }
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(input).hint_text("someone@example.com or example.com").desired_width(260.0));
                    if ui.button("+ Add").clicked() && !input.trim().is_empty() {
                        list.push(input.trim().to_lowercase());
                        input.clear();
                    }
                });
            }
            if outline_button(ui, "▶  Check the Inbox now").clicked() {
                let st = app.store.settings.clone();
                let mut n = 0;
                for m in app.store.messages.iter_mut().filter(|m| m.folder == Folder::Inbox) {
                    if st.is_blocked(m) {
                        m.folder = Folder::Junk;
                        n += 1;
                    }
                }
                for m in app.store.messages.iter_mut().filter(|m| m.folder == Folder::Junk) {
                    if st.is_safe(m) {
                        m.folder = Folder::Inbox;
                        n += 1;
                    }
                }
                app.notify(ctx, format!("{n} messages moved"));
                app.changed();
            }
        }
        Page::QuickSteps => {
            note(ui, "Quick steps do several things to a message with one click. Find them under Quick steps on the Home tab.");
            let mut remove = None;
            for (i, q) in app.store.settings.quick_steps.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("⚡ {}", q.name)).strong());
                    let mut parts = Vec::new();
                    if let Some(f) = q.move_to {
                        parts.push(format!("move to {}", f.label()));
                    }
                    if q.mark_read {
                        parts.push("mark read".into());
                    }
                    if q.flag {
                        parts.push("flag".into());
                    }
                    if q.pin {
                        parts.push("pin".into());
                    }
                    note(ui, &parts.join(", "));
                    if ui.small_button("🗑").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                app.store.settings.quick_steps.remove(i);
            }
            heading(ui, "New quick step");
            ui.add(egui::TextEdit::singleline(&mut app.forms.qs_name).hint_text("Name").desired_width(260.0));
            ui.horizontal(|ui| {
                ui.label("Move to");
                folder_combo(ui, "qs_move", &mut app.forms.qs_move, "Don't move");
            });
            ui.checkbox(&mut app.forms.qs_read, "Mark as read");
            ui.checkbox(&mut app.forms.qs_flag, "Flag");
            ui.checkbox(&mut app.forms.qs_pin, "Pin");
            if primary_button(ui, "Save").clicked() && !app.forms.qs_name.trim().is_empty() {
                app.store.settings.quick_steps.push(QuickStep {
                    name: app.forms.qs_name.trim().into(),
                    move_to: app.forms.qs_move,
                    mark_read: app.forms.qs_read,
                    flag: app.forms.qs_flag,
                    pin: app.forms.qs_pin,
                });
                app.forms.qs_name.clear();
            }
        }
        Page::SearchFolders => {
            note(ui, "Search folders show up in the folder pane and list matching mail from every folder.");
            let mut remove = None;
            for (i, f) in app.store.settings.search_folders.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("🔍 {}", f.name)).strong());
                    let mut d = Vec::new();
                    if !f.query.is_empty() {
                        d.push(format!("contains “{}”", f.query));
                    }
                    if f.unread_only {
                        d.push("unread".to_string());
                    }
                    if f.flagged_only {
                        d.push("flagged".to_string());
                    }
                    note(ui, &d.join(", "));
                    if ui.small_button("🗑").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                app.store.settings.search_folders.remove(i);
            }
            heading(ui, "New search folder");
            ui.add(egui::TextEdit::singleline(&mut app.forms.sf_name).hint_text("Name").desired_width(260.0));
            ui.add(egui::TextEdit::singleline(&mut app.forms.sf_query).hint_text("Words to look for (optional)").desired_width(260.0));
            ui.checkbox(&mut app.forms.sf_unread, "Only unread");
            ui.checkbox(&mut app.forms.sf_flagged, "Only flagged");
            if primary_button(ui, "Create").clicked() && !app.forms.sf_name.trim().is_empty() {
                app.store.settings.search_folders.push(SearchFolder {
                    name: app.forms.sf_name.trim().into(),
                    query: app.forms.sf_query.trim().into(),
                    unread_only: app.forms.sf_unread,
                    flagged_only: app.forms.sf_flagged,
                });
                app.forms.sf_name.clear();
                app.forms.sf_query.clear();
            }
        }
        Page::CustomizeActions => {
            heading(ui, "Toolbar");
            note(ui, "Choose the actions shown on the Home tab.");
            let s = &mut app.store.settings;
            for a in ACTIONS {
                let mut on = s.action_shown(a);
                if ui.checkbox(&mut on, a).changed() {
                    if on {
                        s.hidden_actions.retain(|h| h != a);
                    } else {
                        s.hidden_actions.push(a.to_string());
                    }
                }
            }
        }
        Page::SyncEmail => {
            heading(ui, "Sync email");
            note(ui, "This version keeps mail on this computer and doesn't connect to a mail server, so there is nothing to sync.");
            let s = &mut app.store.settings;
            ui.horizontal(|ui| {
                ui.label("Check for new mail every");
                ui.add(egui::DragValue::new(&mut s.sync_minutes).range(1..=120).suffix(" min"));
            });
            note(ui, "Saved for when an online account is added.");
        }
        Page::MessageHandling => {
            let s = &mut app.store.settings;
            heading(ui, "When deleting");
            ui.checkbox(&mut s.confirm_permanent_delete, "Ask before permanently deleting");
            ui.checkbox(&mut s.mark_read_on_delete, "Mark items as read when deleted");
            ui.checkbox(&mut s.empty_deleted_on_exit, "Empty Deleted Items when the app closes");
        }
        Page::Forwarding => {
            let s = &mut app.store.settings;
            ui.checkbox(&mut s.forwarding, "Enable forwarding");
            ui.add_enabled(s.forwarding, egui::TextEdit::singleline(&mut s.forward_to).hint_text("Forward my email to").desired_width(300.0));
            ui.add_enabled(s.forwarding, egui::Checkbox::new(&mut s.forward_keep_copy, "Keep a copy of forwarded messages"));
            note(ui, "Each message that arrives is forwarded: a copy goes to Sent Items addressed to this person.");
        }
        Page::Subscriptions => {
            note(ui, "Senders that look like newsletters or offers. Unsubscribing blocks the sender and moves their mail to Deleted Items.");
            let mut senders: Vec<(String, String, usize)> = Vec::new();
            for m in app.store.messages.iter().filter(|m| m.folder == Folder::Inbox) {
                let a = m.from_addr.to_lowercase();
                let looks = !m.focused || ["news", "digest", "deals", "noreply", "no-reply", "offers"].iter().any(|k| a.starts_with(k));
                if !looks {
                    continue;
                }
                match senders.iter_mut().find(|s| s.1 == a) {
                    Some(s) => s.2 += 1,
                    None => senders.push((m.from_name.clone(), a, 1)),
                }
            }
            if senders.is_empty() {
                note(ui, "No subscriptions found.");
            }
            let mut unsub = None;
            for (name, addr, n) in &senders {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(name).strong());
                    note(ui, &format!("{addr} · {n} messages"));
                    if ui.button("Unsubscribe").clicked() {
                        unsub = Some(addr.clone());
                    }
                });
            }
            if let Some(a) = unsub {
                app.store.settings.blocked.push(a.clone());
                for m in app.store.messages.iter_mut().filter(|m| m.from_addr.to_lowercase() == a && m.folder == Folder::Inbox) {
                    m.folder = Folder::Deleted;
                }
                app.notify(ctx, format!("Unsubscribed from {a}"));
                app.changed();
            }
        }
        Page::Ldap => {
            heading(ui, "LDAP directory");
            ui.add(egui::TextEdit::singleline(&mut app.store.settings.ldap_server).hint_text("ldap.example.com").desired_width(300.0));
            note(ui, "Saved, but this version doesn't look up addresses on a directory server; it uses your People list.");
        }
        Page::CalendarView => {
            let s = &mut app.store.settings;
            heading(ui, "First day of the week");
            ui.horizontal(|ui| {
                ui.radio_value(&mut s.week_starts_monday, false, "Sunday");
                ui.radio_value(&mut s.week_starts_monday, true, "Monday");
            });
            ui.checkbox(&mut s.show_week_numbers, "Show week numbers");
            heading(ui, "Time format");
            ui.horizontal(|ui| {
                ui.radio_value(&mut s.clock_24h, false, "1:30 PM");
                ui.radio_value(&mut s.clock_24h, true, "13:30");
            });
        }
        Page::Events => {
            let s = &mut app.store.settings;
            heading(ui, "Default event length");
            for m in [15u32, 30, 60, 90] {
                ui.radio_value(&mut s.default_event_minutes, m, format!("{m} minutes"));
            }
        }
        Page::PeopleView => {
            let s = &mut app.store.settings;
            heading(ui, "Show names as");
            ui.radio_value(&mut s.people_last_first, false, "First Last");
            ui.radio_value(&mut s.people_last_first, true, "Last, First");
            heading(ui, "Sort by");
            ui.radio_value(&mut s.people_sort_last, false, "First name");
            ui.radio_value(&mut s.people_sort_last, true, "Last name");
        }
        Page::SubscriptionInfo => {
            note(ui, "The original manages a paid online subscription here. This version has no subscription; everything is included.");
        }
        Page::CopilotInfo => {
            note(ui, "The original's Copilot is an online assistant from its maker. It isn't part of this version, which works without an internet connection.");
        }
    }
    let _ = theme::is_dark();
}
