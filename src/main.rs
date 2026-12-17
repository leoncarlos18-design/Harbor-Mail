//! Mail Desk: a desktop mail, calendar and people app laid out like a modern web-mail client.
//! Behaviour notes and the values it follows are in MECHANICS.md.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod accounts;
mod accounts_ui;
mod calendar;
mod data;
mod mail;
mod people;
mod route;
mod script;
mod settings;
mod theme;

use data::{Account, Attachment, Folder, Grouping, MarkRead, Message, Store, ThemeMode};
use eframe::egui;
use route::Module;
use std::path::PathBuf;

/// Smallest main window, from the original's window setup.
const MIN_W: f32 = 660.0;
const MIN_H: f32 = 648.0;
/// The original lets Windows choose the first size; this is our pick.
const START_W: f32 = 1280.0;
const START_H: f32 = 800.0;
const SHOT_FRAMES: u64 = 120;

#[derive(Clone)]
pub struct Compose {
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    pub draft_id: Option<u64>,
    pub error: Option<String>,
    /// Account to send from; empty means mail kept on this computer.
    pub from: String,
    pub attachments: Vec<Attachment>,
    pub attach_path: String,
    pub attach_open: bool,
    pub show_bcc: bool,
}

impl Compose {
    pub fn blank(from: &str) -> Compose {
        Compose {
            to: String::new(),
            cc: String::new(),
            bcc: String::new(),
            subject: String::new(),
            body: String::new(),
            draft_id: None,
            error: None,
            from: from.to_string(),
            attachments: Vec::new(),
            attach_path: String::new(),
            attach_open: false,
            show_bcc: false,
        }
    }

    pub fn has_content(&self) -> bool {
        !(self.to.trim().is_empty()
            && self.cc.trim().is_empty()
            && self.subject.trim().is_empty()
            && self.body.trim().is_empty()
            && self.attachments.is_empty())
    }
}

pub struct NewEvent {
    pub editing: Option<u64>,
    pub title: String,
    pub date: String,
    pub start: String,
    pub end: String,
    pub location: String,
    pub error: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RibbonTab {
    Home,
    View,
    Help,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ListFilter {
    All,
    Unread,
    Flagged,
    Attachments,
}

/// Something that needs a yes/no before it happens.
#[derive(Clone)]
pub enum Confirm {
    DeleteForever(u64),
    EmptyFolder(Folder),
    RemoveAccount(String),
}

/// A sent message waiting out the undo-send delay.
pub struct Pending {
    pub message: Message,
    pub compose: Compose,
    pub due: f64,
}

pub struct App {
    pub store: Store,
    pub module: Module,
    pub tab: RibbonTab,
    pub folder: Folder,
    /// Which mailbox the folder pane shows: empty for this computer, else an account address.
    pub account: String,
    /// A saved search shown instead of a folder.
    pub search_folder: Option<usize>,
    pub focused_tab: bool,
    pub filter: ListFilter,
    pub selected: Option<u64>,
    /// With the reading pane hidden, the selected message is open full size.
    pub opened: bool,
    pub search: String,
    pub compose: Option<Compose>,
    pub cal_month: chrono::NaiveDate,
    pub cal_day: chrono::NaiveDate,
    pub new_event: Option<NewEvent>,
    pub toast: Option<(String, f64)>,
    /// Messages as they were before the last move or delete.
    pub undo: Option<Vec<Message>>,
    pub undo_send: Option<Compose>,
    pub pending: Vec<Pending>,
    /// Messages being sent by a connected account.
    pub sending: Vec<Message>,
    pub read_timer: Option<(u64, f64)>,
    pub confirm: Option<Confirm>,
    pub settings_open: bool,
    pub settings_page: settings::Page,
    pub forms: settings::Forms,
    pub acct_form: accounts_ui::Form,
    pub net: accounts::Net,
    pub next_auto_sync: f64,
    pub shortcuts_open: bool,
    pub about_open: bool,
    pub people: people::State,
    pub dirty: bool,
    offline: bool,
    shot: Option<PathBuf>,
    script: Option<script::Script>,
    shot_final_requested: bool,
    frame: u64,
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        shot: Option<PathBuf>,
        link: Option<String>,
        script: Option<script::Script>,
    ) -> App {
        // A check run must never touch the person's saved mailbox or the network.
        let offline = shot.is_some() || script.is_some();
        let mut store = if offline { Store::sample() } else { Store::load_or_sample() };
        let swept = if offline { 0 } else { store.run_sweeps() };
        let today = chrono::Local::now().date_naive();
        let module = match store.settings.start_module.as_str() {
            "Calendar" => Module::Calendar,
            "People" => Module::People,
            _ => Module::Mail,
        };
        let mut app = App {
            store,
            module,
            tab: RibbonTab::Home,
            folder: Folder::Inbox,
            account: String::new(),
            search_folder: None,
            focused_tab: true,
            filter: ListFilter::All,
            selected: None,
            opened: false,
            search: String::new(),
            compose: None,
            cal_month: calendar::month_start(today),
            cal_day: today,
            new_event: None,
            toast: None,
            undo: None,
            undo_send: None,
            pending: Vec::new(),
            sending: Vec::new(),
            read_timer: None,
            confirm: None,
            settings_open: false,
            settings_page: settings::Page::MessageList,
            forms: settings::Forms::default(),
            acct_form: accounts_ui::Form::default(),
            net: accounts::Net::default(),
            next_auto_sync: 0.0,
            shortcuts_open: false,
            about_open: false,
            people: people::State::default(),
            dirty: swept > 0,
            offline,
            shot,
            script,
            shot_final_requested: false,
            frame: 0,
        };
        app.apply_look(&cc.egui_ctx);
        app.selected = app.visible_ids().first().copied();
        if let Some(link) = link {
            app.open_link(&link);
        }
        if let Some(id) = app.selected {
            mail::on_selected(&mut app, id, 0.0);
        }
        app
    }

    pub fn is_offline(&self) -> bool {
        self.offline
    }

    /// Theme and text size from the settings.
    pub fn apply_look(&self, ctx: &egui::Context) {
        theme::apply(ctx, self.store.settings.theme == ThemeMode::Dark);
        ctx.set_zoom_factor(self.store.settings.text_size.zoom());
    }

    fn open_link(&mut self, link: &str) {
        let l = route::parse(link);
        if let Some(m) = l.module {
            self.module = m;
        }
        if let Some(f) = l.folder {
            self.folder = f;
        }
        if let Some(f) = l.focused_filter {
            self.focused_tab = f;
        }
        if let Some(id) = l.item_id {
            if let Some(m) = self.store.get(id) {
                self.folder = m.folder;
                self.focused_tab = m.focused;
                self.account = m.account.clone();
                self.selected = Some(id);
                return;
            }
        }
        self.selected = self.visible_ids().first().copied();
    }

    pub fn account_of(&self, email: &str) -> Option<&Account> {
        self.store.accounts.iter().find(|a| a.email == email)
    }

    /// Whether the inbox is split into Focused and Other right now.
    pub fn split_inbox(&self) -> bool {
        self.store.settings.focused_inbox
            && self.folder == Folder::Inbox
            && self.search_folder.is_none()
            && self.search.trim().is_empty()
    }

    fn me(&self, addr: &str) -> bool {
        let a = addr.to_lowercase();
        a == self.store.account_addr.to_lowercase() || self.store.accounts.iter().any(|x| x.email.to_lowercase() == a)
    }

    /// Key that ties a message to its conversation.
    pub fn conversation_key(&self, m: &Message) -> String {
        match self.store.settings.grouping {
            Grouping::None => format!("#{}", m.id),
            Grouping::Conversation => format!("{}|{}", m.account, m.topic()),
            Grouping::Branches => {
                let other = if self.me(&m.from_addr) { m.to.to_lowercase() } else { m.from_addr.to_lowercase() };
                format!("{}|{}|{}", m.account, m.topic(), other)
            }
        }
    }

    /// Every message in the conversation of `id`, newest first.
    pub fn conversation(&self, id: u64) -> Vec<&Message> {
        let Some(m) = self.store.get(id) else { return Vec::new() };
        if self.store.settings.grouping == Grouping::None {
            return vec![m];
        }
        let key = self.conversation_key(m);
        let show_deleted = self.store.settings.show_deleted_in_conversation;
        let mut v: Vec<&Message> = self
            .store
            .messages
            .iter()
            .filter(|x| {
                x.id == id
                    || (self.conversation_key(x) == key
                        && x.folder != Folder::Drafts
                        && x.folder != Folder::Junk
                        && (show_deleted || x.folder != Folder::Deleted || m.folder == Folder::Deleted))
            })
            .collect();
        v.sort_by(|a, b| b.received.cmp(&a.received));
        v
    }

    fn matches_filter(&self, m: &Message) -> bool {
        match self.filter {
            ListFilter::All => true,
            ListFilter::Unread => !m.read,
            ListFilter::Flagged => m.flagged,
            ListFilter::Attachments => !m.attachments.is_empty(),
        }
    }

    /// Ids shown in the message list, pinned first, then in the chosen order.
    /// When grouping, each conversation shows once, as its newest message in view.
    pub fn visible_ids(&self) -> Vec<u64> {
        let q = self.search.trim().to_lowercase();
        let split = self.split_inbox();
        let sf = self.search_folder.and_then(|i| self.store.settings.search_folders.get(i));
        let text_match = |m: &Message, q: &str| {
            m.subject.to_lowercase().contains(q)
                || m.from_name.to_lowercase().contains(q)
                || m.from_addr.to_lowercase().contains(q)
                || m.to.to_lowercase().contains(q)
                || m.body.to_lowercase().contains(q)
        };
        let mut list: Vec<&Message> = self
            .store
            .messages
            .iter()
            .filter(|m| m.account == self.account && self.matches_filter(m))
            .filter(|m| {
                if !q.is_empty() {
                    return text_match(m, &q);
                }
                if let Some(sf) = sf {
                    return m.folder != Folder::Deleted
                        && m.folder != Folder::Junk
                        && (sf.query.is_empty() || text_match(m, &sf.query.to_lowercase()))
                        && (!sf.unread_only || !m.read)
                        && (!sf.flagged_only || m.flagged);
                }
                m.folder == self.folder && (!split || m.focused == self.focused_tab)
            })
            .collect();
        let sort = self.store.settings.sort;
        list.sort_by(|a, b| {
            b.pinned.cmp(&a.pinned).then(match sort {
                data::SortBy::Date => b.received.cmp(&a.received),
                data::SortBy::From => a.from_name.to_lowercase().cmp(&b.from_name.to_lowercase()).then(b.received.cmp(&a.received)),
                data::SortBy::Subject => a.subject.to_lowercase().cmp(&b.subject.to_lowercase()).then(b.received.cmp(&a.received)),
            })
        });
        let grouped = self.store.settings.grouping != Grouping::None
            && q.is_empty()
            && self.folder != Folder::Drafts;
        if grouped {
            let mut seen = std::collections::HashSet::new();
            list.retain(|m| seen.insert(self.conversation_key(m)));
        }
        list.into_iter().map(|m| m.id).collect()
    }

    pub fn notify(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        self.toast = Some((text.into(), ctx.input(|i| i.time) + 4.0));
        self.undo = None;
        self.undo_send = None;
    }

    pub fn changed(&mut self) {
        self.dirty = true;
    }

    pub fn sync_all(&mut self, ctx: &egui::Context) {
        if self.offline {
            self.notify(ctx, "Syncing is off while the app is being checked");
            return;
        }
        let accts = self.store.accounts.clone();
        if accts.is_empty() {
            self.notify(ctx, "No accounts to sync. Add one in Settings › Accounts.");
            return;
        }
        for a in accts {
            self.net.sync(a);
        }
        self.notify(ctx, "Checking for new mail…");
    }

    fn handle_net(&mut self, ctx: &egui::Context) {
        if self.net.busy > 0 {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        let now = ctx.input(|i| i.time);
        if !self.offline && !self.store.accounts.is_empty() && now >= self.next_auto_sync {
            self.next_auto_sync = now + self.store.settings.sync_minutes.max(1) as f64 * 60.0;
            for a in self.store.accounts.clone() {
                self.net.sync(a);
            }
        }
        for reply in self.net.poll() {
            match reply {
                accounts::Reply::Synced { email, result } => match result {
                    Ok(list) => {
                        let added = mail::take_fetched(self, &email, list);
                        if let Some(a) = self.store.accounts.iter_mut().find(|a| a.email == email) {
                            a.last_sync = Some(chrono::Local::now().naive_local());
                            a.status = format!("Up to date · {added} new");
                        }
                        if added > 0 && self.store.settings.notify_desktop {
                            self.notify(ctx, format!("{added} new messages for {email}"));
                        }
                        self.changed();
                    }
                    Err(e) => {
                        if let Some(a) = self.store.accounts.iter_mut().find(|a| a.email == email) {
                            a.status = format!("Couldn't sync: {e}");
                        }
                        self.notify(ctx, format!("{email}: {e}"));
                        self.changed();
                    }
                },
                accounts::Reply::Sent { email, local_id, result } => {
                    let Some(pos) = self.sending.iter().position(|m| m.id == local_id) else { continue };
                    let mut m = self.sending.remove(pos);
                    match result {
                        Ok(()) => {
                            m.folder = Folder::Sent;
                            self.notify(ctx, format!("Sent from {email}"));
                        }
                        Err(e) => {
                            m.folder = Folder::Drafts;
                            self.notify(ctx, format!("Not sent, saved to Drafts: {e}"));
                        }
                    }
                    self.store.messages.push(m);
                    self.changed();
                }
                accounts::Reply::DeviceCode { email, user_code, url } => {
                    self.acct_form.device = Some((email, user_code, url));
                }
                accounts::Reply::SignedIn { email, result } => {
                    self.acct_form.device = None;
                    match result {
                        Ok(()) => {
                            if let Some(a) = self.store.accounts.iter().find(|a| a.email == email).cloned() {
                                self.net.sync(a);
                            }
                            self.notify(ctx, format!("Signed in as {email}"));
                        }
                        Err(e) => {
                            if let Some(a) = self.store.accounts.iter_mut().find(|a| a.email == email) {
                                a.status = format!("Sign-in failed: {e}");
                            }
                            self.notify(ctx, format!("Sign-in failed: {e}"));
                        }
                    }
                    self.changed();
                }
            }
        }
    }

    fn timers(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        // Undo send: hand the message over once its wait is over.
        let due: Vec<usize> = self.pending.iter().enumerate().filter(|(_, p)| p.due <= now).map(|(i, _)| i).collect();
        for i in due.into_iter().rev() {
            let p = self.pending.remove(i);
            mail::dispatch(self, ctx, p.message);
        }
        if !self.pending.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        // Mark as read after being viewed for a while.
        if let Some((id, at)) = self.read_timer {
            if self.selected != Some(id) || self.store.settings.mark_read != MarkRead::AfterDelay {
                self.read_timer = None;
            } else if now >= at {
                mail::mark_conversation_read(self, id);
                self.read_timer = None;
                self.changed();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let typing = ctx.memory(|m| m.focused().is_some());
        let (ctrl, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        let pressed = |k: egui::Key| ctx.input(|i| i.key_pressed(k));

        if ctrl && pressed(egui::Key::Enter) && self.compose.is_some() {
            mail::send(self, ctx);
            return;
        }
        if typing {
            return;
        }
        if ctrl && pressed(egui::Key::Num1) {
            self.module = Module::Mail;
        }
        if ctrl && pressed(egui::Key::Num2) {
            self.module = Module::Calendar;
        }
        if ctrl && pressed(egui::Key::Num3) {
            self.module = Module::People;
        }
        if pressed(egui::Key::Escape) {
            if self.confirm.is_some() {
                self.confirm = None;
            } else if self.new_event.is_some() {
                self.new_event = None;
            } else if self.settings_open {
                self.settings_open = false;
            } else {
                self.opened = false;
            }
        }
        if self.module != Module::Mail || self.settings_open {
            return;
        }
        if ctrl && pressed(egui::Key::Z) {
            if self.undo_send.is_some() {
                mail::undo_send(self, ctx);
            } else if self.undo.is_some() {
                mail::undo(self, ctx);
            }
        }
        if ctrl && pressed(egui::Key::N) {
            mail::new_mail(self);
        }
        if ctrl && shift && pressed(egui::Key::R) {
            mail::reply(self, true);
        } else if ctrl && pressed(egui::Key::R) {
            mail::reply(self, false);
        }
        if ctrl && pressed(egui::Key::F) {
            mail::forward(self);
        }
        if ctrl && pressed(egui::Key::Q) {
            mail::set_read(self, true);
        }
        if ctrl && pressed(egui::Key::U) {
            mail::set_read(self, false);
        }
        if pressed(egui::Key::F9) {
            self.sync_all(ctx);
        }
        if pressed(egui::Key::Delete) {
            mail::delete(self, ctx);
        }
        if pressed(egui::Key::Insert) {
            mail::toggle_flag(self);
        }
        if pressed(egui::Key::Enter) && self.selected.is_some() {
            self.opened = true;
        }
        if pressed(egui::Key::ArrowDown) || pressed(egui::Key::ArrowUp) {
            let ids = self.visible_ids();
            let pos = self.selected.and_then(|s| ids.iter().position(|i| *i == s));
            let next = match (pos, pressed(egui::Key::ArrowDown)) {
                (None, _) => ids.first().copied(),
                (Some(p), true) => ids.get(p + 1).copied().or(Some(ids[p])),
                (Some(p), false) => ids.get(p.saturating_sub(1)).copied(),
            };
            if let Some(id) = next {
                mail::select(self, id, ctx);
            }
        }
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(c) = self.confirm.clone() else { return };
        let (title, text) = match &c {
            Confirm::DeleteForever(_) => ("Delete permanently?", "This message will be deleted for good. You can still undo right after."),
            Confirm::EmptyFolder(_) => ("Empty this folder?", "Everything in it will be deleted for good."),
            Confirm::RemoveAccount(_) => ("Remove this account?", "Its mail is removed from this computer and its saved sign-in is forgotten. Nothing changes on the server."),
        };
        let mut yes = false;
        let mut no = false;
        egui::Window::new(title)
            .id(egui::Id::new("confirm"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(text);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if theme::primary_button(ui, "Yes").clicked() {
                        yes = true;
                    }
                    if ui.button("Cancel").clicked() {
                        no = true;
                    }
                });
            });
        if yes {
            self.confirm = None;
            match c {
                Confirm::DeleteForever(id) => mail::delete_forever(self, ctx, id),
                Confirm::EmptyFolder(f) => mail::empty_folder_now(self, ctx, f),
                Confirm::RemoveAccount(email) => accounts_ui::remove_account(self, ctx, &email),
            }
        } else if no {
            self.confirm = None;
        }
    }

    fn help_windows(&mut self, ctx: &egui::Context) {
        let mut open = self.shortcuts_open;
        egui::Window::new("Keyboard shortcuts")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Grid::new("keys").num_columns(2).spacing([24.0, 6.0]).striped(true).show(ui, |ui| {
                    for (k, what) in [
                        ("Ctrl+N", "New message"),
                        ("Ctrl+Enter", "Send"),
                        ("Ctrl+R", "Reply"),
                        ("Ctrl+Shift+R", "Reply all"),
                        ("Ctrl+F", "Forward"),
                        ("Ctrl+Q / Ctrl+U", "Mark read / unread"),
                        ("Insert", "Flag or unflag"),
                        ("Delete", "Delete"),
                        ("Ctrl+Z", "Undo the last move, delete or send"),
                        ("F9", "Check for new mail"),
                        ("↑ / ↓", "Previous / next message"),
                        ("Enter", "Open the message"),
                        ("Esc", "Close"),
                        ("Ctrl+1 / 2 / 3", "Mail / Calendar / People"),
                    ] {
                        ui.label(egui::RichText::new(k).strong());
                        ui.label(what);
                        ui.end_row();
                    }
                });
            });
        self.shortcuts_open = open;

        let mut open = self.about_open;
        egui::Window::new("About")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Mail Desk").size(20.0));
                ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                ui.label("Mail, calendar and people, with Microsoft and Gmail accounts.");
                ui.label(format!("Saved in {}", Store::path().display()));
            });
        self.about_open = open;
    }

    fn screenshot_step(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        let script_done = self.script.as_ref().map(|s| s.done()).unwrap_or(true);
        if self.shot.is_none() && self.script.is_none() {
            return;
        }
        ctx.request_repaint();

        let script_shot = self.script.as_mut().and_then(|s| s.take_shot_request());
        if let Some(path) = script_shot {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(path)));
        }
        if script_done && self.frame >= SHOT_FRAMES && !self.shot_final_requested {
            self.shot_final_requested = true;
            match self.shot.clone() {
                Some(path) => ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(path))),
                None => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }

        let shots: Vec<(PathBuf, std::sync::Arc<egui::ColorImage>)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Screenshot { image, user_data, .. } => user_data
                        .data
                        .as_ref()
                        .and_then(|d| d.downcast_ref::<PathBuf>())
                        .map(|p| (p.clone(), image.clone())),
                    _ => None,
                })
                .collect()
        });
        for (path, image) in shots {
            save_png(&path, &image);
            if let Some(s) = self.script.as_mut() {
                s.shot_saved();
            }
            if self.shot.as_ref() == Some(&path) && self.shot_final_requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

fn save_png(path: &std::path::Path, image: &egui::ColorImage) {
    let [w, h] = image.size;
    let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
        Some(img) => {
            if let Err(e) = img.save(path) {
                eprintln!("could not save screenshot: {e}");
            }
        }
        None => eprintln!("screenshot had an unexpected size"),
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if let Some(s) = self.script.as_mut() {
            s.feed(raw_input);
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_net(ctx);
        self.timers(ctx);
        self.handle_keys(ctx);

        theme::top_bar(self, ctx);
        theme::app_rail(self, ctx);
        match self.module {
            Module::Mail => mail::show(self, ctx),
            Module::Calendar => calendar::show(self, ctx),
            Module::People => people::show(self, ctx),
        }
        settings::window(self, ctx);
        self.help_windows(ctx);
        self.confirm_dialog(ctx);
        theme::toast(self, ctx);

        if self.dirty {
            self.dirty = false;
            if !self.offline {
                self.store.save();
            }
        }
        self.screenshot_step(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.offline {
            return;
        }
        // Anything still waiting out its undo-send delay goes now.
        for p in std::mem::take(&mut self.pending) {
            if p.message.account.is_empty() {
                let mut m = p.message;
                m.folder = Folder::Sent;
                self.store.messages.push(m);
            } else {
                let mut m = p.message;
                m.folder = Folder::Drafts;
                self.store.messages.push(m);
            }
        }
        if self.store.settings.empty_deleted_on_exit {
            self.store.messages.retain(|m| m.folder != Folder::Deleted);
        }
        self.store.save();
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut shot = None;
    let mut link = None;
    let mut script_text = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--screenshot" if i + 1 < args.len() => {
                shot = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            "--open" if i + 1 < args.len() => {
                link = Some(args[i + 1].clone());
                i += 1;
            }
            "--script" if i + 1 < args.len() => {
                script_text = Some(args[i + 1].clone());
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    let script = script_text.map(|t| script::Script::parse(&t));
    let background = shot.is_some() || script.is_some();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Mail Desk")
        .with_inner_size([START_W, START_H])
        .with_min_inner_size([MIN_W, MIN_H]);
    if background {
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport,
        run_and_return: false,
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    if background {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|b| {
            b.with_activate_ignoring_other_apps(false);
        }));
    }

    eframe::run_native(
        "Mail Desk",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, shot, link, script)))),
    )
}
