//! The Mail module: command ribbon, folder pane, message list, reading pane and compose.

use crate::accounts;
use crate::data::{self, Attachment, Density, Folder, MarkRead, Message, PanePosition, SortBy, SweepMode, SweepRule, ThemeMode};
use crate::theme::{self, *};
use crate::{App, Compose, Confirm, ListFilter, Pending, RibbonTab};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, Sense, Vec2};

// ---------- selection and reading ----------

pub fn select(app: &mut App, id: u64, ctx: &egui::Context) {
    app.selected = Some(id);
    let draft = app.store.get(id).filter(|m| m.folder == Folder::Drafts).cloned();
    if let Some(m) = draft {
        let mut c = Compose::blank(&m.account);
        c.to = m.to;
        c.cc = m.cc;
        c.bcc = m.bcc.clone();
        c.show_bcc = !m.bcc.is_empty();
        c.subject = m.subject;
        c.body = m.body;
        c.attachments = m.attachments;
        c.draft_id = Some(id);
        app.compose = Some(c);
        return;
    }
    app.compose = None;
    let now = ctx.input(|i| i.time);
    on_selected(app, id, now);
}

/// Applies the "mark as read" setting to a newly selected message.
pub fn on_selected(app: &mut App, id: u64, now: f64) {
    match app.store.settings.mark_read {
        MarkRead::OnSelect => mark_conversation_read(app, id),
        MarkRead::AfterDelay => app.read_timer = Some((id, now + app.store.settings.mark_read_delay as f64)),
        MarkRead::Never => {}
    }
}

pub fn mark_conversation_read(app: &mut App, id: u64) {
    let ids: Vec<u64> = if app.store.settings.pane_whole_conversation {
        app.conversation(id).iter().map(|m| m.id).collect()
    } else {
        vec![id]
    };
    for i in ids {
        if let Some(m) = app.store.get_mut(i) {
            if !m.read {
                m.read = true;
                app.dirty = true;
            }
        }
    }
}

/// The messages an action works on: the whole conversation in this folder, or just the one.
fn targets(app: &App) -> Vec<u64> {
    let Some(id) = app.selected else { return Vec::new() };
    let Some(sel) = app.store.get(id) else { return Vec::new() };
    if app.store.settings.grouping == data::Grouping::None {
        return vec![id];
    }
    let (folder, account) = (sel.folder, sel.account.clone());
    app.conversation(id)
        .iter()
        .filter(|m| m.folder == folder && m.account == account)
        .map(|m| m.id)
        .collect()
}

fn after_remove(app: &mut App, ctx: &egui::Context, old_ids: &[u64], removed: u64) {
    let pos = old_ids.iter().position(|i| *i == removed).unwrap_or(0);
    let ids = app.visible_ids();
    app.selected = ids.get(pos).or_else(|| ids.last()).copied();
    app.opened = false;
    if let Some(id) = app.selected {
        let now = ctx.input(|i| i.time);
        on_selected(app, id, now);
    }
}

/// Saves the targets as they are now, runs `change` on each, and offers Undo.
fn change_targets(app: &mut App, ctx: &egui::Context, text: String, removes: bool, change: impl Fn(&mut Message)) {
    let ids = targets(app);
    if ids.is_empty() {
        return;
    }
    let before: Vec<Message> = ids.iter().filter_map(|id| app.store.get(*id).cloned()).collect();
    let shown = app.visible_ids();
    let sel = app.selected.unwrap_or(0);
    for id in &ids {
        if let Some(m) = app.store.get_mut(*id) {
            change(m);
        }
    }
    app.notify(ctx, text);
    app.undo = Some(before);
    if removes {
        after_remove(app, ctx, &shown, sel);
    }
    app.changed();
}

pub fn undo(app: &mut App, ctx: &egui::Context) {
    let Some(list) = app.undo.take() else { return };
    let mut first = None;
    for m in list {
        first.get_or_insert((m.id, m.folder, m.focused, m.account.clone()));
        match app.store.get_mut(m.id) {
            Some(slot) => *slot = m,
            None => app.store.messages.push(m),
        }
    }
    if let Some((id, folder, focused, account)) = first {
        if app.search.is_empty() && app.search_folder.is_none() {
            app.folder = folder;
            app.focused_tab = focused;
            app.account = account;
        }
        app.selected = Some(id);
    }
    app.notify(ctx, "Undone");
    app.changed();
}

pub fn move_to(app: &mut App, ctx: &egui::Context, folder: Folder) {
    let read = folder == Folder::Deleted && app.store.settings.mark_read_on_delete;
    change_targets(app, ctx, format!("Moved to {}", folder.label()), true, |m| {
        m.folder = folder;
        m.pinned = false;
        if read {
            m.read = true;
        }
    });
}

pub fn delete(app: &mut App, ctx: &egui::Context) {
    let Some(id) = app.selected else { return };
    let in_deleted = app.store.get(id).map(|m| m.folder == Folder::Deleted).unwrap_or(false);
    if in_deleted {
        if app.store.settings.confirm_permanent_delete {
            app.confirm = Some(Confirm::DeleteForever(id));
        } else {
            delete_forever(app, ctx, id);
        }
    } else {
        move_to(app, ctx, Folder::Deleted);
    }
}

pub fn delete_forever(app: &mut App, ctx: &egui::Context, id: u64) {
    app.selected = Some(id);
    let ids = targets(app);
    let before: Vec<Message> = ids.iter().filter_map(|i| app.store.get(*i).cloned()).collect();
    let shown = app.visible_ids();
    app.store.messages.retain(|m| !ids.contains(&m.id));
    app.notify(ctx, "Permanently deleted");
    app.undo = Some(before);
    after_remove(app, ctx, &shown, id);
    app.changed();
}

pub fn set_read(app: &mut App, read: bool) {
    for id in targets(app) {
        if let Some(m) = app.store.get_mut(id) {
            m.read = read;
        }
    }
    app.read_timer = None;
    app.dirty = true;
}

pub fn toggle_flag(app: &mut App) {
    let on = !app.selected.and_then(|id| app.store.get(id)).map(|m| m.flagged).unwrap_or(false);
    for id in targets(app) {
        if let Some(m) = app.store.get_mut(id) {
            m.flagged = on;
        }
    }
    app.dirty = true;
}

pub fn toggle_pin(app: &mut App) {
    let on = !app.selected.and_then(|id| app.store.get(id)).map(|m| m.pinned).unwrap_or(false);
    for id in targets(app) {
        if let Some(m) = app.store.get_mut(id) {
            m.pinned = on;
        }
    }
    app.dirty = true;
}

fn toggle_category(app: &mut App, name: &str) {
    let has = app.selected.and_then(|id| app.store.get(id)).map(|m| m.categories.iter().any(|c| c == name)).unwrap_or(false);
    for id in targets(app) {
        if let Some(m) = app.store.get_mut(id) {
            m.categories.retain(|c| c != name);
            if !has {
                m.categories.push(name.to_string());
            }
        }
    }
    app.dirty = true;
}

fn switch_focus(app: &mut App, ctx: &egui::Context) {
    let to_focused = !app.focused_tab;
    let label = if to_focused { "Focused" } else { "Other" };
    change_targets(app, ctx, format!("Moved to {label}"), true, |m| m.focused = to_focused);
}

fn run_quick_step(app: &mut App, ctx: &egui::Context, i: usize) {
    let Some(q) = app.store.settings.quick_steps.get(i).cloned() else { return };
    let removes = q.move_to.is_some();
    change_targets(app, ctx, format!("Quick step: {}", q.name), removes, |m| {
        if let Some(f) = q.move_to {
            m.folder = f;
        }
        if q.mark_read {
            m.read = true;
        }
        if q.flag {
            m.flagged = true;
        }
        if q.pin {
            m.pinned = true;
        }
    });
}

fn sender_of_selected(app: &App) -> Option<(String, String)> {
    app.selected
        .and_then(|id| app.store.get(id))
        .map(|m| (m.from_addr.to_lowercase(), m.account.clone()))
}

fn sweep(app: &mut App, ctx: &egui::Context, mode: SweepMode, always: bool) {
    let Some((sender, account)) = sender_of_selected(app) else { return };
    let mut mine: Vec<&Message> = app
        .store
        .messages
        .iter()
        .filter(|m| m.folder == Folder::Inbox && m.account == account && m.from_addr.to_lowercase() == sender)
        .collect();
    mine.sort_by(|a, b| b.received.cmp(&a.received));
    let now = chrono::Local::now().naive_local();
    let doomed: Vec<u64> = match mode {
        SweepMode::DeleteAll => mine.iter().map(|m| m.id).collect(),
        SweepMode::KeepLatest => mine.iter().skip(1).map(|m| m.id).collect(),
        SweepMode::OlderThan10Days => mine.iter().filter(|m| (now - m.received).num_days() > 10).map(|m| m.id).collect(),
    };
    let before: Vec<Message> = doomed.iter().filter_map(|id| app.store.get(*id).cloned()).collect();
    for id in &doomed {
        if let Some(m) = app.store.get_mut(*id) {
            m.folder = Folder::Deleted;
        }
    }
    if always {
        app.store.settings.sweeps.retain(|s| s.sender != sender);
        app.store.settings.sweeps.push(SweepRule { sender: sender.clone(), mode });
    }
    app.notify(ctx, format!("Swept {} messages from {sender}", doomed.len()));
    app.undo = Some(before);
    app.selected = app.visible_ids().first().copied();
    app.changed();
}

fn block_sender(app: &mut App, ctx: &egui::Context) {
    let Some((sender, account)) = sender_of_selected(app) else { return };
    if !app.store.settings.blocked.contains(&sender) {
        app.store.settings.blocked.push(sender.clone());
    }
    app.store.settings.safe.retain(|s| *s != sender);
    let ids: Vec<u64> = app
        .store
        .messages
        .iter()
        .filter(|m| m.folder == Folder::Inbox && m.account == account && m.from_addr.to_lowercase() == sender)
        .map(|m| m.id)
        .collect();
    let before: Vec<Message> = ids.iter().filter_map(|id| app.store.get(*id).cloned()).collect();
    for id in &ids {
        if let Some(m) = app.store.get_mut(*id) {
            m.folder = Folder::Junk;
        }
    }
    app.notify(ctx, format!("Blocked {sender}"));
    app.undo = Some(before);
    app.selected = app.visible_ids().first().copied();
    app.changed();
}

fn not_junk(app: &mut App, ctx: &egui::Context) {
    if let Some((sender, _)) = sender_of_selected(app) {
        app.store.settings.blocked.retain(|b| *b != sender);
        if !app.store.settings.safe.contains(&sender) {
            app.store.settings.safe.push(sender);
        }
    }
    move_to(app, ctx, Folder::Inbox);
}

fn mark_all_read(app: &mut App, ctx: &egui::Context, folder: Folder, account: &str) {
    let mut n = 0;
    for m in app.store.messages.iter_mut().filter(|m| m.folder == folder && m.account == account && !m.read) {
        m.read = true;
        n += 1;
    }
    app.notify(ctx, format!("{n} marked as read"));
    app.changed();
}

pub fn empty_folder(app: &mut App, ctx: &egui::Context, folder: Folder) {
    if app.store.settings.confirm_permanent_delete && matches!(folder, Folder::Deleted | Folder::Junk) {
        app.confirm = Some(Confirm::EmptyFolder(folder));
    } else {
        empty_folder_now(app, ctx, folder);
    }
}

pub fn empty_folder_now(app: &mut App, ctx: &egui::Context, folder: Folder) {
    let account = app.account.clone();
    let removed: Vec<Message> = app.store.messages.iter().filter(|m| m.folder == folder && m.account == account).cloned().collect();
    if removed.is_empty() {
        return;
    }
    app.store.messages.retain(|m| !(m.folder == folder && m.account == account));
    if app.folder == folder {
        app.selected = None;
        app.compose = None;
    }
    app.notify(ctx, format!("{} emptied", folder.label()));
    app.undo = Some(removed);
    app.changed();
}

// ---------- writing ----------

fn signature_block(app: &App) -> String {
    let s = &app.store.settings;
    if s.auto_signature && !s.signature.trim().is_empty() {
        format!("\n\n{}", s.signature.trim_end())
    } else {
        String::new()
    }
}

pub fn new_mail(app: &mut App) {
    let mut c = Compose::blank(&app.account.clone());
    c.body = signature_block(app);
    app.compose = Some(c);
    app.opened = true;
}

fn quote(m: &Message) -> String {
    let mut q = format!(
        "\n\n________________________________\nFrom: {} <{}>\nSent: {}\nTo: {}\n",
        m.from_name,
        m.from_addr,
        m.received.format("%A, %B %-d, %Y %-I:%M %p"),
        m.to
    );
    if !m.cc.is_empty() {
        q.push_str(&format!("Cc: {}\n", m.cc));
    }
    q.push_str(&format!("Subject: {}\n\n{}", m.subject, m.body));
    q
}

fn prefixed(prefix: &str, subject: &str) -> String {
    let lower = subject.to_lowercase();
    if lower.starts_with(&prefix.to_lowercase()) {
        subject.to_string()
    } else {
        format!("{prefix}{subject}")
    }
}

fn reply_to(app: &mut App, id: u64, all: bool, text: &str) {
    let Some(m) = app.store.get(id).cloned() else { return };
    if m.folder == Folder::Drafts {
        return;
    }
    let mine: Vec<String> = std::iter::once(app.store.account_addr.to_lowercase())
        .chain(app.store.accounts.iter().map(|a| a.email.to_lowercase()))
        .collect();
    let from_me = mine.contains(&m.from_addr.to_lowercase());
    let mut to = if from_me { vec![m.to.clone()] } else { vec![m.from_addr.clone()] };
    let mut cc = String::new();
    if all && !from_me {
        to.extend(
            m.to.split([',', ';'])
                .map(str::trim)
                .filter(|a| !a.is_empty() && !mine.contains(&a.to_lowercase()) && *a != m.from_addr)
                .map(String::from),
        );
        cc = m.cc.clone();
    }
    let mut c = Compose::blank(&m.account);
    c.to = to.join("; ");
    c.cc = cc;
    c.subject = prefixed("RE: ", &m.subject);
    c.body = format!("{text}{}{}", signature_block(app), quote(&m));
    app.compose = Some(c);
    app.opened = true;
}

pub fn reply(app: &mut App, all: bool) {
    if let Some(id) = app.selected {
        reply_to(app, id, all, "");
    }
}

fn forward_of(app: &mut App, id: u64) {
    let Some(m) = app.store.get(id).cloned() else { return };
    if m.folder == Folder::Drafts {
        return;
    }
    let mut c = Compose::blank(&m.account);
    c.subject = prefixed("FW: ", &m.subject);
    c.body = format!("{}{}", signature_block(app), quote(&m));
    c.attachments = m.attachments.clone();
    app.compose = Some(c);
    app.opened = true;
}

pub fn forward(app: &mut App) {
    if let Some(id) = app.selected {
        forward_of(app, id);
    }
}

fn valid_addresses(list: &str) -> bool {
    list.split([',', ';'])
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .all(|a| {
            let addr = a.rsplit('<').next().unwrap_or(a).trim_end_matches('>');
            addr.contains('@') && addr.contains('.') && !addr.contains(' ')
        })
}

pub fn send(app: &mut App, ctx: &egui::Context) {
    let Some(c) = app.compose.as_mut() else { return };
    if c.to.trim().is_empty() && c.cc.trim().is_empty() && c.bcc.trim().is_empty() {
        c.error = Some("Add at least one recipient.".into());
        return;
    }
    if !valid_addresses(&c.to) || !valid_addresses(&c.cc) || !valid_addresses(&c.bcc) {
        c.error = Some("One of the addresses doesn't look right.".into());
        return;
    }
    let c = app.compose.take().unwrap();
    if let Some(d) = c.draft_id {
        app.store.messages.retain(|m| m.id != d);
    }
    let mut msg = app.store.outgoing(Folder::Sent);
    if !c.from.is_empty() {
        let name = app.account_of(&c.from).map(|a| a.name.clone()).unwrap_or_default();
        msg.from_name = name;
        msg.from_addr = c.from.clone();
        msg.account = c.from.clone();
    }
    msg.to = c.to.clone();
    msg.cc = c.cc.clone();
    msg.bcc = c.bcc.clone();
    msg.subject = if c.subject.trim().is_empty() { "(No subject)".into() } else { c.subject.clone() };
    msg.body = c.body.clone();
    msg.attachments = c.attachments.clone();
    app.opened = false;
    let wait = app.store.settings.undo_send_secs;
    if wait == 0 {
        dispatch(app, ctx, msg);
    } else {
        let due = ctx.input(|i| i.time) + wait as f64;
        app.pending.push(Pending { message: msg, compose: c.clone(), due });
        app.notify(ctx, "Sending…");
        app.undo_send = Some(c);
        app.toast = Some(("Sending…".into(), due));
    }
    app.changed();
}

pub fn undo_send(app: &mut App, ctx: &egui::Context) {
    if app.undo_send.take().is_none() {
        return;
    }
    if let Some(p) = app.pending.pop() {
        let mut back = p.compose;
        back.draft_id = None;
        app.compose = Some(back);
        app.opened = true;
        app.notify(ctx, "Sending cancelled");
    }
}

/// Actually sends: through the connected account, or onto this computer.
pub fn dispatch(app: &mut App, ctx: &egui::Context, msg: Message) {
    if !msg.account.is_empty() {
        let Some(acct) = app.account_of(&msg.account).cloned() else {
            let mut m = msg;
            m.folder = Folder::Drafts;
            app.store.messages.push(m);
            app.notify(ctx, "That account was removed; the message was saved to Drafts");
            app.changed();
            return;
        };
        if app.is_offline() {
            let mut m = msg;
            m.folder = Folder::Drafts;
            app.store.messages.push(m);
            app.notify(ctx, "Sending is off while the app is being checked");
            return;
        }
        let out = accounts::Outgoing {
            local_id: msg.id,
            from_name: msg.from_name.clone(),
            to: msg.to.clone(),
            cc: msg.cc.clone(),
            bcc: msg.bcc.clone(),
            subject: msg.subject.clone(),
            body: msg.body.clone(),
            attachments: msg.attachments.clone(),
        };
        app.net.send(acct, out);
        app.sending.push(msg);
        app.notify(ctx, "Sending…");
        return;
    }
    let me = app.store.account_addr.to_lowercase();
    let to_me = format!("{};{};{}", msg.to, msg.cc, msg.bcc).to_lowercase().split([',', ';']).any(|a| a.trim() == me);
    let copy = msg.clone();
    app.store.messages.push(msg);
    if app.folder == Folder::Sent || app.folder == Folder::Drafts {
        app.selected = app.visible_ids().first().copied();
    }
    if to_me {
        deliver_local(app, ctx, copy);
    } else {
        app.notify(ctx, "Message sent");
    }
    app.changed();
}

/// A message sent to your own address arrives in the Inbox, through the rules.
fn deliver_local(app: &mut App, ctx: &egui::Context, mut m: Message) {
    m.id = app.store.new_id();
    m.folder = Folder::Inbox;
    m.read = false;
    m.focused = true;
    m.bcc.clear();
    let id = m.id;
    let subject = m.subject.clone();
    app.store.messages.push(m);
    let fired = app.store.apply_rules(id);
    let s = app.store.settings.clone();
    if s.forwarding && s.forward_to.contains('@') {
        if let Some(orig) = app.store.get(id).cloned() {
            let mut fw = app.store.outgoing(Folder::Sent);
            fw.to = s.forward_to.clone();
            fw.subject = prefixed("FW: ", &orig.subject);
            fw.body = quote(&orig);
            app.store.messages.push(fw);
            if !s.forward_keep_copy {
                if let Some(x) = app.store.get_mut(id) {
                    x.folder = Folder::Deleted;
                }
            }
        }
    }
    let mut text = format!("Message sent. New mail: {subject}");
    if !fired.is_empty() {
        text.push_str(&format!(" (rule: {})", fired.join(", ")));
    }
    if s.notify_desktop {
        app.notify(ctx, text);
    } else {
        app.notify(ctx, "Message sent");
    }
}

fn save_draft(app: &mut App, ctx: &egui::Context) {
    let Some(c) = app.compose.take() else { return };
    app.opened = false;
    if !c.has_content() {
        return;
    }
    let id = match c.draft_id {
        Some(d) if app.store.get(d).is_some() => d,
        _ => {
            let m = app.store.outgoing(Folder::Drafts);
            let id = m.id;
            app.store.messages.push(m);
            id
        }
    };
    if let Some(m) = app.store.get_mut(id) {
        m.to = c.to;
        m.cc = c.cc;
        m.bcc = c.bcc;
        m.subject = c.subject;
        m.body = c.body;
        m.attachments = c.attachments;
        m.account = c.from;
        m.received = chrono::Local::now().naive_local();
    }
    app.notify(ctx, "Draft saved");
    app.changed();
}

fn discard(app: &mut App, ctx: &egui::Context) {
    let Some(c) = app.compose.take() else { return };
    app.opened = false;
    if let Some(d) = c.draft_id {
        let ids = app.visible_ids();
        app.store.messages.retain(|m| m.id != d);
        after_remove(app, ctx, &ids, d);
        app.changed();
    }
    app.notify(ctx, "Draft discarded");
}

/// Mail a sync brought in; returns how many were new.
pub fn take_fetched(app: &mut App, email: &str, list: Vec<accounts::Fetched>) -> usize {
    let mut added = 0;
    for f in list {
        let exists = app.store.messages.iter().any(|m| m.account == email && m.remote_id == f.remote_id);
        if exists {
            continue;
        }
        let a = f.from_addr.to_lowercase();
        let bulk = ["news", "digest", "deals", "noreply", "no-reply", "donotreply", "offers", "marketing", "newsletter"]
            .iter()
            .any(|k| a.starts_with(k) || a.contains(&format!(".{k}@")));
        let id = app.store.new_id();
        let folder = if f.sent_folder { Folder::Sent } else { Folder::Inbox };
        app.store.messages.push(Message {
            id,
            folder,
            focused: !bulk,
            from_name: f.from_name,
            from_addr: f.from_addr,
            to: f.to,
            cc: f.cc,
            bcc: String::new(),
            subject: f.subject,
            body: f.body,
            received: f.received,
            read: f.seen || f.sent_folder,
            flagged: false,
            pinned: false,
            categories: Vec::new(),
            attachments: f.attachments,
            account: email.to_string(),
            remote_id: f.remote_id,
        });
        if folder == Folder::Inbox {
            app.store.apply_rules(id);
            if !app.store.get(id).map(|m| m.read).unwrap_or(true) {
                added += 1;
            }
        }
    }
    added
}

// ---------- layout ----------

pub fn show(app: &mut App, ctx: &egui::Context) {
    ribbon(app, ctx);
    if app.store.settings.auto_reply {
        egui::TopBottomPanel::top("auto_reply_banner")
            .show_separator_line(false)
            .frame(egui::Frame::default().fill(app_bg()).inner_margin(egui::Margin { left: 0, right: 8, top: 0, bottom: 6 }))
            .show(ctx, |ui| {
                egui::Frame::default().fill(day_selected()).corner_radius(6.0).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("ℹ  Automatic replies are on.").color(text()));
                        if ui.link("Turn off").clicked() {
                            app.store.settings.auto_reply = false;
                            app.changed();
                        }
                        if ui.link("Settings").clicked() {
                            app.settings_open = true;
                            app.settings_page = crate::settings::Page::AutoReplies;
                        }
                    });
                });
            });
    }
    folder_pane(app, ctx);
    let pane = app.store.settings.reading_pane;
    let margin = egui::Margin { left: 0, right: 8, top: 0, bottom: 8 };
    match pane {
        PanePosition::Right => {
            egui::SidePanel::left("list")
                .show_separator_line(false)
                .default_width(360.0)
                .width_range(280.0..=520.0)
                .resizable(true)
                .frame(egui::Frame::default().fill(app_bg()).inner_margin(egui::Margin { left: 0, right: 6, top: 0, bottom: 8 }))
                .show(ctx, |ui| list_card(app, ui));
            egui::CentralPanel::default()
                .frame(egui::Frame::default().fill(app_bg()).inner_margin(margin))
                .show(ctx, |ui| detail_card(app, ui));
        }
        PanePosition::Bottom => {
            egui::TopBottomPanel::top("list_top")
                .show_separator_line(false)
                .resizable(true)
                .default_height(300.0)
                .height_range(160.0..=520.0)
                .frame(egui::Frame::default().fill(app_bg()).inner_margin(egui::Margin { left: 0, right: 8, top: 0, bottom: 6 }))
                .show(ctx, |ui| list_card(app, ui));
            egui::CentralPanel::default()
                .frame(egui::Frame::default().fill(app_bg()).inner_margin(margin))
                .show(ctx, |ui| detail_card(app, ui));
        }
        PanePosition::Hidden => {
            egui::CentralPanel::default()
                .frame(egui::Frame::default().fill(app_bg()).inner_margin(margin))
                .show(ctx, |ui| {
                    if app.opened && (app.selected.is_some() || app.compose.is_some()) {
                        detail_card(app, ui);
                    } else {
                        list_card(app, ui);
                    }
                });
        }
    }
}

fn detail_card(app: &mut App, ui: &mut egui::Ui) {
    theme::card_frame().show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        if app.store.settings.reading_pane == PanePosition::Hidden {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                if ui.button("←  Back to list").clicked() {
                    app.opened = false;
                    if app.compose.is_some() {
                        save_draft(app, &ui.ctx().clone());
                    }
                }
            });
        }
        if app.compose.is_some() {
            compose_pane(app, ui);
        } else {
            reading_pane(app, ui);
        }
    });
}

fn ribbon(app: &mut App, ctx: &egui::Context) {
    egui::TopBottomPanel::top("mail_ribbon")
        .show_separator_line(false)
        .frame(egui::Frame::default().fill(app_bg()).inner_margin(egui::Margin { left: 0, right: 8, top: 8, bottom: 8 }))
        .show(ctx, |ui| {
            egui::Frame::default()
                .fill(card())
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    theme::ribbon_tabs(app, ui);
                    ui.add_space(2.0);
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.spacing_mut().button_padding.x = 5.0;
                    ui.horizontal_wrapped(|ui| match app.tab {
                        RibbonTab::Home => home_commands(app, ui, ctx),
                        RibbonTab::View => view_commands(app, ui, ctx),
                        RibbonTab::Help => help_commands(app, ui),
                    });
                });
        });
}

fn home_commands(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    if primary_button(ui, "✉  New mail").clicked() {
        new_mail(app);
    }
    ui.separator();
    let has = app.selected.is_some() && app.compose.is_none();
    let hidden = app.store.settings.hidden_actions.clone();
    let shown = |name: &str| !hidden.iter().any(|h| h == name);
    let sel = app.selected.and_then(|id| app.store.get(id)).cloned();
    let folder = sel.as_ref().map(|m| m.folder).unwrap_or(app.folder);
    if shown("Delete") && command(ui, "🗑", "Delete", has) {
        delete(app, ctx);
    }
    if shown("Archive") && command(ui, "🗄", "Archive", has && folder != Folder::Archive) {
        move_to(app, ctx, Folder::Archive);
    }
    if shown("Report") {
        ui.add_enabled_ui(has, |ui| {
            ui.menu_button("⚠  Report", |ui| {
                if folder == Folder::Junk {
                    if ui.button("✔  Not junk").clicked() {
                        not_junk(app, ctx);
                        ui.close_menu();
                    }
                } else if ui.button("⚠  Report junk").clicked() {
                    move_to(app, ctx, Folder::Junk);
                    ui.close_menu();
                }
                if ui.button("⊘  Block sender").clicked() {
                    block_sender(app, ctx);
                    ui.close_menu();
                }
            });
        });
    }
    if shown("Move to") {
        ui.add_enabled_ui(has, |ui| {
            ui.menu_button("📁  Move to", |ui| {
                for f in Folder::ALL {
                    if f != folder && f != Folder::Drafts && ui.button(f.label()).clicked() {
                        move_to(app, ctx, f);
                        ui.close_menu();
                    }
                }
            });
        });
    }
    if shown("Sweep") {
        ui.add_enabled_ui(has && folder == Folder::Inbox, |ui| {
            ui.menu_button("🗑 Sweep", |ui| {
                let who = sel.as_ref().map(|m| m.from_addr.clone()).unwrap_or_default();
                ui.label(RichText::new(format!("Messages from {who} in the Inbox")).size(12.0).color(text2()));
                for m in SweepMode::ALL {
                    if ui.button(m.label()).clicked() {
                        sweep(app, ctx, m, false);
                        ui.close_menu();
                    }
                }
                ui.separator();
                if ui.button("Always keep only the latest message").clicked() {
                    sweep(app, ctx, SweepMode::KeepLatest, true);
                    ui.close_menu();
                }
            });
        });
    }
    ui.separator();
    if shown("Reply") && command(ui, "↩", "Reply", has) {
        reply(app, false);
    }
    if shown("Reply all") && command(ui, "⏪", "Reply all", has) {
        reply(app, true);
    }
    if shown("Forward") && command(ui, "↪", "Forward", has) {
        forward(app);
    }
    ui.separator();
    let read = sel.as_ref().map(|m| m.read).unwrap_or(false);
    if shown("Read / Unread") && command(ui, "✉", if read { "Unread" } else { "Read" }, has) {
        set_read(app, !read);
    }
    let flagged = sel.as_ref().map(|m| m.flagged).unwrap_or(false);
    if shown("Flag") && command(ui, "⚑", if flagged { "Unflag" } else { "Flag" }, has) {
        toggle_flag(app);
    }
    let pinned = sel.as_ref().map(|m| m.pinned).unwrap_or(false);
    if shown("Pin") && command(ui, "📌", if pinned { "Unpin" } else { "Pin" }, has) {
        toggle_pin(app);
    }
    if shown("Categorize") {
        ui.add_enabled_ui(has, |ui| {
            ui.menu_button("🏷 Categorize", |ui| category_menu(app, ui, sel.as_ref()));
        });
    }
    ui.add_enabled_ui(has, |ui| {
        ui.menu_button("⚡ Quick steps", |ui| {
            let steps: Vec<String> = app.store.settings.quick_steps.iter().map(|q| q.name.clone()).collect();
            for (i, name) in steps.iter().enumerate() {
                if ui.button(format!("⚡ {name}")).clicked() {
                    run_quick_step(app, ctx, i);
                    ui.close_menu();
                }
            }
            ui.separator();
            if ui.button("Manage quick steps").clicked() {
                app.settings_open = true;
                app.settings_page = crate::settings::Page::QuickSteps;
                ui.close_menu();
            }
        });
    });
    if app.split_inbox() {
        let label = if app.focused_tab { "To Other" } else { "To Focused" };
        if command(ui, "↔", label, has) {
            switch_focus(app, ctx);
        }
    }
    if matches!(app.folder, Folder::Deleted | Folder::Junk) && command(ui, "🗑", "Empty folder", true) {
        let f = app.folder;
        empty_folder(app, ctx, f);
    }
    if !app.store.accounts.is_empty() {
        let label = if app.net.busy > 0 { "Syncing…" } else { "Sync" };
        if command(ui, "⟳", label, app.net.busy == 0) {
            app.sync_all(ctx);
        }
    }
}

fn category_menu(app: &mut App, ui: &mut egui::Ui, sel: Option<&Message>) {
    let cats = app.store.settings.categories.clone();
    for c in cats {
        let on = sel.map(|m| m.categories.contains(&c.name)).unwrap_or(false);
        let label = format!("{} {}", if on { "☑" } else { "☐" }, c.name);
        let color = Color32::from_rgb(c.color[0], c.color[1], c.color[2]);
        if ui.button(RichText::new(label).color(color)).clicked() {
            toggle_category(app, &c.name);
            ui.close_menu();
        }
    }
    ui.separator();
    if ui.button("Manage categories").clicked() {
        app.settings_open = true;
        app.settings_page = crate::settings::Page::Categories;
        ui.close_menu();
    }
}

fn view_commands(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    let before = serde_json::to_string(&app.store.settings).ok();
    {
        let s = &mut app.store.settings;
        ui.menu_button("Reading pane ⏷", |ui| {
            for p in [PanePosition::Right, PanePosition::Bottom, PanePosition::Hidden] {
                if ui.radio_value(&mut s.reading_pane, p, p.label()).clicked() {
                    ui.close_menu();
                }
            }
        });
        ui.menu_button("Density ⏷", |ui| {
            for d in [Density::Spacious, Density::Cozy, Density::Compact] {
                if ui.radio_value(&mut s.density, d, d.label()).clicked() {
                    ui.close_menu();
                }
            }
        });
        ui.menu_button(format!("Sort: {} ⏷", s.sort.label()), |ui| {
            for o in [SortBy::Date, SortBy::From, SortBy::Subject] {
                if ui.radio_value(&mut s.sort, o, o.label()).clicked() {
                    ui.close_menu();
                }
            }
        });
        let mut conv = s.grouping != data::Grouping::None;
        if toggle(ui, &mut conv, "Conversations") {
            s.grouping = if conv { data::Grouping::Conversation } else { data::Grouping::None };
        }
        ui.separator();
        toggle(ui, &mut s.focused_inbox, "Focused Inbox");
        toggle(ui, &mut s.show_preview, "Preview");
        toggle(ui, &mut s.show_avatars, "Pictures");
        ui.separator();
        let mut dark = s.theme == ThemeMode::Dark;
        if toggle(ui, &mut dark, "Dark mode") {
            s.theme = if dark { ThemeMode::Dark } else { ThemeMode::Light };
        }
    }
    ui.separator();
    if command(ui, "⚙", "All settings", true) {
        app.settings_open = true;
        app.settings_page = crate::settings::Page::MessageList;
    }
    if serde_json::to_string(&app.store.settings).ok() != before {
        app.apply_look(ctx);
        app.opened = false;
        app.selected = app.visible_ids().first().copied();
        app.changed();
    }
}

fn help_commands(app: &mut App, ui: &mut egui::Ui) {
    if command(ui, "⌨", "Keyboard shortcuts", true) {
        app.shortcuts_open = true;
    }
    if command(ui, "ℹ", "About", true) {
        app.about_open = true;
    }
    if command(ui, "⚙", "Settings", true) {
        app.settings_open = true;
    }
}

fn open_folder(app: &mut App, ctx: &egui::Context, account: &str, f: Folder) {
    app.account = account.to_string();
    app.folder = f;
    app.search_folder = None;
    app.search.clear();
    app.compose = None;
    app.opened = false;
    app.selected = app.visible_ids().first().copied();
    if let Some(id) = app.selected {
        if f != Folder::Drafts && app.store.settings.reading_pane != PanePosition::Hidden {
            select(app, id, ctx);
        }
    }
}

/// One folder row; returns (clicked, menu choice).
fn folder_row(app: &App, ui: &mut egui::Ui, account: &str, f: Folder, indent: f32) -> (bool, Option<u8>) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
    let on = app.folder == f && app.account == account && app.search.is_empty() && app.search_folder.is_none();
    let p = ui.painter();
    if on {
        p.rect_filled(rect, 6.0, nav_selected());
    } else if resp.hovered() {
        p.rect_filled(rect, 6.0, nav_hover());
    }
    let count = if f == Folder::Drafts {
        app.store.messages.iter().filter(|m| m.folder == f && m.account == account).count()
    } else {
        app.store.messages.iter().filter(|m| m.folder == f && m.account == account && !m.read).count()
    };
    let count = if app.store.settings.show_unread_counts { count } else { 0 };
    p.text(Pos2::new(rect.left() + indent + 12.0, rect.center().y), egui::Align2::CENTER_CENTER, f.icon(), FontId::proportional(14.0), text2());
    let g = theme::one_line(ui, f.label(), 14.0, text(), rect.width() - indent - 70.0);
    let pos = Pos2::new(rect.left() + indent + 30.0, rect.center().y - g.size().y / 2.0);
    if count > 0 {
        theme::bold_galley(p, pos, g, text());
        p.text(
            Pos2::new(rect.right() - 12.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            count.to_string(),
            FontId::proportional(13.0),
            if f == Folder::Drafts { text2() } else { link() },
        );
    } else {
        p.galley(pos, g, text());
    }
    let mut choice = None;
    resp.context_menu(|ui| {
        if ui.button("✔  Mark all as read").clicked() {
            choice = Some(0);
            ui.close_menu();
        }
        if ui.button("🗑  Empty folder").clicked() {
            choice = Some(1);
            ui.close_menu();
        }
        if ui.button(if app.store.settings.favorites.contains(&f) { "☆  Remove from Favorites" } else { "★  Add to Favorites" }).clicked() {
            choice = Some(2);
            ui.close_menu();
        }
    });
    (resp.clicked(), choice)
}

fn folder_pane(app: &mut App, ctx: &egui::Context) {
    egui::SidePanel::left("folders")
        .show_separator_line(false)
        .default_width(230.0)
        .width_range(170.0..=340.0)
        .resizable(true)
        .frame(egui::Frame::default().fill(app_bg()).inner_margin(egui::Margin { left: 0, right: 6, top: 0, bottom: 8 }))
        .show(ctx, |ui| {
            let mut open: Option<(String, Folder)> = None;
            let mut menu: Option<(String, Folder, u8)> = None;
            let mut open_sf = None;
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let s = app.store.settings.clone();
                let current = app.account.clone();
                if s.show_favorites && !s.favorites.is_empty() {
                    ui.label(RichText::new("⏷ Favorites").color(text2()).strong());
                    for f in Folder::ALL.iter().filter(|f| s.favorites.contains(f)) {
                        let (c, m) = folder_row(app, ui, &current, *f, 8.0);
                        if c {
                            open = Some((current.clone(), *f));
                        }
                        if let Some(m) = m {
                            menu = Some((current.clone(), *f, m));
                        }
                    }
                    ui.add_space(6.0);
                }
                let mut boxes: Vec<(String, String)> = vec![(String::new(), app.store.account_addr.clone())];
                boxes.extend(app.store.accounts.iter().map(|a| (a.email.clone(), a.email.clone())));
                for (key, label) in boxes {
                    let id = ui.id().with(("box_open", &key));
                    let mut is_open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(true);
                    let head = ui.horizontal(|ui| {
                        ui.label(RichText::new(if is_open { "⏷" } else { "⏵" }).color(text2()).size(11.0));
                        ui.label(RichText::new(&label).color(text()).strong());
                        if !key.is_empty() {
                            let busy = app.net.busy > 0;
                            ui.label(RichText::new(if busy { "⟳" } else { "☁" }).color(text3()).size(12.0))
                                .on_hover_text(app.account_of(&key).map(|a| a.status.clone()).unwrap_or_default());
                        }
                    });
                    if ui.interact(head.response.rect, id.with("click"), Sense::click()).clicked() {
                        is_open = !is_open;
                        ui.data_mut(|d| d.insert_temp(id, is_open));
                    }
                    if is_open {
                        for f in Folder::ALL {
                            let (c, m) = folder_row(app, ui, &key, f, 8.0);
                            if c {
                                open = Some((key.clone(), f));
                            }
                            if let Some(m) = m {
                                menu = Some((key.clone(), f, m));
                            }
                        }
                    }
                    ui.add_space(6.0);
                }
                if !s.search_folders.is_empty() {
                    ui.label(RichText::new("⏷ Search folders").color(text2()).strong());
                    for (i, sf) in s.search_folders.iter().enumerate() {
                        let on = app.search_folder == Some(i);
                        let r = ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                            ui.selectable_label(on, format!("   🔍  {}", sf.name))
                        });
                        if r.inner.clicked() {
                            open_sf = Some(i);
                        }
                    }
                }
                ui.add_space(8.0);
                if ui.link("+ Add account").clicked() {
                    app.settings_open = true;
                    app.settings_page = crate::settings::Page::EmailAccounts;
                }
            });
            if let Some((acct, f)) = open {
                open_folder(app, ctx, &acct, f);
            }
            if let Some(i) = open_sf {
                app.search_folder = Some(i);
                app.search.clear();
                app.compose = None;
                app.selected = app.visible_ids().first().copied();
            }
            if let Some((acct, f, what)) = menu {
                match what {
                    0 => mark_all_read(app, ctx, f, &acct),
                    1 => {
                        app.account = acct;
                        empty_folder(app, ctx, f);
                    }
                    _ => {
                        let favs = &mut app.store.settings.favorites;
                        if favs.contains(&f) {
                            favs.retain(|x| *x != f);
                        } else {
                            favs.push(f);
                        }
                        app.changed();
                    }
                }
            }
        });
}

fn list_card(app: &mut App, ui: &mut egui::Ui) {
    theme::card_frame().show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        list_contents(app, ui);
    });
}

/// Something chosen from a message's right-click menu.
#[derive(Clone)]
enum RowAction {
    Reply,
    ReplyAll,
    Forward,
    Delete,
    Archive,
    ToggleRead,
    Flag,
    Pin,
    SwitchFocus,
    Move(Folder),
    Category(String),
    Block,
}

fn run_row_action(app: &mut App, ctx: &egui::Context, id: u64, action: RowAction) {
    app.selected = Some(id);
    match action {
        RowAction::Reply => reply(app, false),
        RowAction::ReplyAll => reply(app, true),
        RowAction::Forward => forward(app),
        RowAction::Delete => delete(app, ctx),
        RowAction::Archive => move_to(app, ctx, Folder::Archive),
        RowAction::ToggleRead => {
            let read = app.store.get(id).map(|m| m.read).unwrap_or(true);
            set_read(app, !read);
        }
        RowAction::Flag => toggle_flag(app),
        RowAction::Pin => toggle_pin(app),
        RowAction::SwitchFocus => switch_focus(app, ctx),
        RowAction::Move(f) => move_to(app, ctx, f),
        RowAction::Category(c) => toggle_category(app, &c),
        RowAction::Block => block_sender(app, ctx),
    }
}

fn list_contents(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let now = chrono::Local::now().naive_local();
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        if !app.search.trim().is_empty() {
            ui.label(RichText::new(format!("Results for “{}”", app.search.trim())).size(15.0).color(text()));
        } else if let Some(sf) = app.search_folder.and_then(|i| app.store.settings.search_folders.get(i)) {
            ui.label(RichText::new(format!("🔍 {}", sf.name)).size(16.0).color(text()).strong());
        } else if app.split_inbox() {
            for (on, label) in [(true, "Focused"), (false, "Other")] {
                let sel = app.focused_tab == on;
                let account = app.account.clone();
                let unread = app
                    .store
                    .messages
                    .iter()
                    .filter(|m| m.folder == Folder::Inbox && m.account == account && m.focused == on && !m.read)
                    .count();
                let text_s = if !sel && unread > 0 { format!("{label} ({unread})") } else { label.to_string() };
                let r = ui.add(
                    egui::Button::new(RichText::new(text_s).color(if sel { text() } else { text2() }).size(14.0)).frame(false),
                );
                if sel {
                    let line = Rect::from_min_max(
                        Pos2::new(r.rect.left() + 4.0, r.rect.bottom() + 1.0),
                        Pos2::new(r.rect.right() - 4.0, r.rect.bottom() + 4.0),
                    );
                    ui.painter().rect_filled(line, 2.0, link());
                }
                if r.clicked() && !sel {
                    app.focused_tab = on;
                    app.compose = None;
                    app.opened = false;
                    app.selected = app.visible_ids().first().copied();
                    if let Some(id) = app.selected {
                        select(app, id, &ctx);
                    }
                }
            }
        } else {
            ui.label(RichText::new(app.folder.label()).size(16.0).color(text()).strong());
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(8.0);
            let label = match app.filter {
                ListFilter::All => "Filter",
                ListFilter::Unread => "Unread",
                ListFilter::Flagged => "Flagged",
                ListFilter::Attachments => "Has files",
            };
            let before = app.filter;
            ui.menu_button(RichText::new(format!("⏷ {label}")).color(text2()), |ui| {
                for (f, name) in [
                    (ListFilter::All, "All"),
                    (ListFilter::Unread, "Unread"),
                    (ListFilter::Flagged, "Flagged"),
                    (ListFilter::Attachments, "Has files"),
                ] {
                    if ui.radio_value(&mut app.filter, f, name).clicked() {
                        ui.close_menu();
                    }
                }
            });
            if app.filter != before {
                app.selected = app.visible_ids().first().copied();
            }
        });
    });
    ui.add_space(6.0);
    let line_y = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), line_y, egui::Stroke::new(1.0_f32, theme::divider()));
    ui.add_space(2.0);

    let ids = app.visible_ids();
    if ids.is_empty() {
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("🗋").size(36.0).color(text3()));
            let msg = if !app.search.trim().is_empty() {
                "No results found"
            } else if app.filter != ListFilter::All {
                "Nothing matches this filter"
            } else if !app.account.is_empty() && app.store.messages.iter().all(|m| m.account != app.account) {
                "Nothing synced yet. Use Sync to check for mail."
            } else {
                "Nothing here yet"
            };
            ui.label(RichText::new(msg).size(15.0).color(text2()));
        });
        return;
    }

    let searching = !app.search.trim().is_empty() || app.search_folder.is_some();
    let by_date = app.store.settings.sort == SortBy::Date;
    let mut clicked = None;
    let mut opened = None;
    let mut action: Option<(u64, RowAction)> = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let mut last_group = "";
        for id in ids {
            let Some(m) = app.store.get(id).cloned() else { continue };
            let group = if m.pinned {
                "Pinned"
            } else if by_date {
                data::group_label(m.received, now)
            } else {
                ""
            };
            if !group.is_empty() && group != last_group {
                last_group = group;
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.label(RichText::new(group).size(12.0).color(text2()).strong());
                });
            }
            let resp = row(app, ui, &m, app.selected == Some(id), now, searching);
            if resp.double_clicked() {
                opened = Some(id);
            } else if resp.clicked() {
                clicked = Some(id);
            }
            let split = app.split_inbox();
            let cats: Vec<String> = app.store.settings.categories.iter().map(|c| c.name.clone()).collect();
            resp.context_menu(|ui| {
                let mut pick = |ui: &mut egui::Ui, label: &str, a: RowAction| {
                    if ui.button(label).clicked() {
                        action = Some((id, a));
                        ui.close_menu();
                    }
                };
                if m.folder != Folder::Drafts {
                    pick(ui, "↩  Reply", RowAction::Reply);
                    pick(ui, "⏪  Reply all", RowAction::ReplyAll);
                    pick(ui, "↪  Forward", RowAction::Forward);
                    ui.separator();
                }
                pick(ui, "🗑  Delete", RowAction::Delete);
                if m.folder != Folder::Archive {
                    pick(ui, "🗄  Archive", RowAction::Archive);
                }
                pick(ui, if m.read { "✉  Mark as unread" } else { "✉  Mark as read" }, RowAction::ToggleRead);
                pick(ui, if m.flagged { "⚑  Clear flag" } else { "⚑  Flag" }, RowAction::Flag);
                pick(ui, if m.pinned { "📌  Unpin" } else { "📌  Pin" }, RowAction::Pin);
                if split {
                    pick(ui, if m.focused { "↔  Move to Other" } else { "↔  Move to Focused" }, RowAction::SwitchFocus);
                }
                if m.folder != Folder::Sent && m.folder != Folder::Drafts {
                    pick(ui, "⊘  Block sender", RowAction::Block);
                }
                ui.separator();
                ui.menu_button("🏷  Categorize", |ui| {
                    for c in &cats {
                        let on = m.categories.contains(c);
                        if ui.button(format!("{} {c}", if on { "☑" } else { "☐" })).clicked() {
                            action = Some((id, RowAction::Category(c.clone())));
                            ui.close_menu();
                        }
                    }
                });
                ui.menu_button("📁  Move to", |ui| {
                    for f in Folder::ALL {
                        if f != m.folder && f != Folder::Drafts && ui.button(f.label()).clicked() {
                            action = Some((id, RowAction::Move(f)));
                            ui.close_menu();
                        }
                    }
                });
            });
        }
    });
    if let Some(id) = clicked {
        select(app, id, &ctx);
        if app.store.settings.reading_pane == PanePosition::Hidden {
            app.opened = true;
        }
    }
    if let Some(id) = opened {
        select(app, id, &ctx);
        app.opened = true;
    }
    if let Some((id, a)) = action {
        run_row_action(app, &ctx, id, a);
    }
}

fn format_color(app: &App, m: &Message) -> Option<Color32> {
    app.store
        .settings
        .cond_formats
        .iter()
        .find(|c| c.enabled && c.field.matches(m, &c.contains))
        .map(|c| Color32::from_rgb(c.color[0], c.color[1], c.color[2]))
}

fn row(app: &App, ui: &mut egui::Ui, m: &Message, is_sel: bool, now: chrono::NaiveDateTime, searching: bool) -> egui::Response {
    let s = &app.store.settings;
    let full_h = s.density.row_height();
    let row_h = if s.show_preview { full_h } else { full_h - 20.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());
    let p = ui.painter().clone();
    let convo = if s.grouping != data::Grouping::None && m.folder != Folder::Drafts { app.conversation(m.id) } else { vec![m] };
    let unread = convo.iter().any(|x| !x.read && x.folder == m.folder);
    let bg = if is_sel {
        selected()
    } else if resp.hovered() {
        hover()
    } else {
        card()
    };
    p.rect_filled(rect.shrink2(Vec2::new(4.0, 1.0)), 4.0, bg);
    if unread {
        p.rect_filled(
            Rect::from_min_size(Pos2::new(rect.left() + 4.0, rect.top() + 2.0), Vec2::new(3.0, row_h - 4.0)),
            1.5,
            ACCENT,
        );
    }
    let mine = m.from_addr.eq_ignore_ascii_case(&app.store.account_addr) || app.account_of(&m.from_addr).is_some();
    let who = if m.folder == Folder::Sent || m.folder == Folder::Drafts || mine {
        if m.to.is_empty() { "(No recipient)".to_string() } else { m.to.clone() }
    } else {
        m.from_name.clone()
    };
    let top = rect.top() + (full_h - 76.0).max(-8.0) / 2.0;
    let x = if s.show_avatars {
        theme::avatar(&p, Pos2::new(rect.left() + 30.0, top + 24.0), 15.0, &who);
        rect.left() + 56.0
    } else {
        rect.left() + 18.0
    };
    let right = rect.right() - 12.0;
    let time = data::list_time(m.received, now, s);
    let tg = theme::one_line(ui, &time, 12.0, if unread { link() } else { text2() }, 120.0);
    let tw = tg.size().x;
    p.galley(Pos2::new(right - tw, top + 28.0), tg, text2());

    let mut icons = String::new();
    if !m.attachments.is_empty() {
        icons.push('📎');
    }
    if m.pinned {
        icons.push('📌');
    }
    if m.flagged {
        icons.push('⚑');
    }
    if !icons.is_empty() {
        p.text(Pos2::new(right, top + 10.0), egui::Align2::RIGHT_TOP, &icons, FontId::proportional(13.0), FLAG);
    }
    let fc = format_color(app, m);
    let count = convo.len();
    let name_text = if count > 1 { format!("{who}  ({count})") } else { who };
    let name = theme::one_line(ui, &name_text, 14.0, fc.unwrap_or(text()), right - x - 56.0);
    let name_pos = Pos2::new(x, top + 9.0);
    if unread {
        theme::bold_galley(&p, name_pos, name, fc.unwrap_or(text()));
    } else {
        p.galley(name_pos, name, fc.unwrap_or(text()));
    }
    let subject = if m.subject.is_empty() { "(No subject)".to_string() } else { m.subject.clone() };
    let subject = if searching { format!("{} · {}", m.folder.label(), subject) } else { subject };
    let sc = fc.unwrap_or(if unread { link() } else { text() });
    // Category chips sit at the end of the subject line.
    let mut chips_w = 0.0;
    for c in m.categories.iter().rev() {
        let col = s.category_color(c);
        let r = Rect::from_min_size(Pos2::new(right - tw - 14.0 - chips_w, top + 33.0), Vec2::new(10.0, 10.0));
        p.rect_filled(r, 2.0, Color32::from_rgb(col[0], col[1], col[2]));
        chips_w += 13.0;
    }
    let sg = theme::one_line(ui, &subject, 13.0, sc, right - x - tw - 12.0 - chips_w);
    let sp = Pos2::new(x, top + 29.0);
    if unread {
        theme::bold_galley(&p, sp, sg, sc);
    } else {
        p.galley(sp, sg, sc);
    }
    if s.show_preview {
        let pg = theme::one_line(ui, &m.preview(), 13.0, text2(), right - x);
        p.galley(Pos2::new(x, top + 49.0), pg, text2());
    }
    resp
}

fn open_attachment(app: &mut App, ctx: &egui::Context, a: &Attachment) {
    if a.path.is_empty() || !std::path::Path::new(&a.path).exists() {
        app.notify(ctx, format!("“{}” isn't saved on this computer", a.name));
        return;
    }
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(&a.path).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(&a.path).spawn();
}

fn attachment_chips(app: &mut App, ui: &mut egui::Ui, list: &[Attachment]) {
    if list.is_empty() {
        return;
    }
    let ctx = ui.ctx().clone();
    ui.horizontal_wrapped(|ui| {
        for a in list {
            let r = ui.add(
                egui::Button::new(RichText::new(format!("📎 {}  ·  {}", a.name, data::size_text(a.size))).color(text()))
                    .stroke(egui::Stroke::new(1.0_f32, theme::divider()))
                    .corner_radius(4.0),
            );
            if r.on_hover_text("Open").clicked() {
                open_attachment(app, &ctx, a);
            }
        }
    });
}

fn message_card(app: &mut App, ui: &mut egui::Ui, m: &Message, expanded: bool, can_collapse: bool) -> bool {
    let ctx = ui.ctx().clone();
    let mut toggle = false;
    let s = app.store.settings.clone();
    let (rect, head) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::click());
    if can_collapse && head.clicked() {
        toggle = true;
    }
    let p = ui.painter().clone();
    theme::avatar(&p, Pos2::new(rect.left() + 20.0, rect.center().y), 20.0, &m.from_name);
    let x = rect.left() + 52.0;
    let ng = theme::one_line(ui, &format!("{} <{}>", m.from_name, m.from_addr), 14.0, text(), rect.width() - 330.0);
    theme::bold_galley(&p, Pos2::new(x, rect.top() + 6.0), ng, text());
    let sub = if expanded {
        let mut to = format!("To: {}", m.to);
        if !m.cc.is_empty() {
            to.push_str(&format!("    Cc: {}", m.cc));
        }
        if !m.bcc.is_empty() {
            to.push_str(&format!("    Bcc: {}", m.bcc));
        }
        to
    } else {
        m.preview()
    };
    let tg = theme::one_line(ui, &sub, 12.0, text2(), rect.width() - 330.0);
    p.galley(Pos2::new(x, rect.top() + 28.0), tg, text2());
    let when = format!("{} {}", s.date(m.received.date()), s.time(m.received.time()));
    p.text(Pos2::new(rect.right(), rect.top() + 30.0), egui::Align2::RIGHT_TOP, when, FontId::proportional(12.0), text2());
    if m.folder != app.folder {
        p.text(Pos2::new(rect.right(), rect.top() + 46.0), egui::Align2::RIGHT_TOP, m.folder.label(), FontId::proportional(11.0), text3());
    }
    let mut btn = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_max(Pos2::new(rect.right() - 280.0, rect.top() - 4.0), Pos2::new(rect.right(), rect.top() + 26.0)))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let id = m.id;
    if btn.button("🗑").on_hover_text("Delete").clicked() {
        app.selected = Some(id);
        delete(app, &ctx);
    }
    if btn.button(if m.flagged { "⚑ Flagged" } else { "⚑" }).on_hover_text("Flag").clicked() {
        app.selected = Some(id);
        toggle_flag(app);
    }
    if btn.button("↪").on_hover_text("Forward").clicked() {
        forward_of(app, id);
    }
    if btn.button("⏪").on_hover_text("Reply all").clicked() {
        reply_to(app, id, true, "");
    }
    if btn.button("↩").on_hover_text("Reply").clicked() {
        reply_to(app, id, false, "");
    }
    if expanded {
        if !m.categories.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for c in &m.categories {
                    let col = s.category_color(c);
                    egui::Frame::default()
                        .fill(Color32::from_rgb(col[0], col[1], col[2]).linear_multiply(0.25))
                        .corner_radius(4.0)
                        .inner_margin(egui::Margin::symmetric(8, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new(c).size(12.0).color(text()));
                        });
                }
            });
        }
        attachment_chips(app, ui, &m.attachments);
        ui.add_space(8.0);
        ui.add(egui::Label::new(RichText::new(&m.body).size(14.0).color(text())).wrap().selectable(true));
    }
    toggle
}

fn reading_pane(app: &mut App, ui: &mut egui::Ui) {
    let Some(sel) = app.selected.and_then(|id| app.store.get(id)).cloned() else {
        ui.add_space(ui.available_height() * 0.35);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("✉").size(48.0).color(text3()));
            ui.label(RichText::new("Select an item to read").size(18.0).color(text()));
            ui.label(RichText::new("Nothing is selected").color(text2()));
        });
        return;
    };
    let whole = app.store.settings.pane_whole_conversation && app.store.settings.grouping != data::Grouping::None;
    let thread: Vec<Message> = if whole { app.conversation(sel.id).into_iter().cloned().collect() } else { vec![sel.clone()] };
    let latest = thread.first().map(|m| m.id).unwrap_or(sel.id);
    egui::Frame::default().inner_margin(egui::Margin::symmetric(24, 18)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(if sel.subject.is_empty() { "(No subject)" } else { &sel.subject }).size(20.0).color(text()));
            if thread.len() > 1 {
                ui.label(RichText::new(format!("{} messages", thread.len())).size(12.0).color(text2()));
            }
        });
        ui.add_space(8.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let open_id = egui::Id::new(("expanded", sel.id));
            let mut expanded: Vec<u64> = ui.data(|d| d.get_temp(open_id)).unwrap_or_else(|| vec![latest]);
            let many = thread.len() > 1;
            for m in &thread {
                let is_open = !many || expanded.contains(&m.id);
                egui::Frame::default()
                    .stroke(if many { egui::Stroke::new(1.0_f32, theme::divider()) } else { egui::Stroke::NONE })
                    .corner_radius(6.0)
                    .inner_margin(if many { egui::Margin::same(10) } else { egui::Margin::same(0) })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if message_card(app, ui, m, is_open, many) {
                            if is_open {
                                expanded.retain(|x| *x != m.id);
                            } else {
                                expanded.push(m.id);
                            }
                        }
                    });
                ui.add_space(6.0);
            }
            ui.data_mut(|d| d.insert_temp(open_id, expanded));
            ui.add_space(14.0);
            if app.store.settings.smart_suggestions && sel.folder != Folder::Sent {
                ui.horizontal_wrapped(|ui| {
                    for s in ["Thanks!", "Sounds good.", "Got it, thank you."] {
                        if ui.add(egui::Button::new(RichText::new(s).color(link())).stroke(egui::Stroke::new(1.0_f32, link())).corner_radius(12.0)).clicked() {
                            reply_to(app, latest, false, s);
                        }
                    }
                });
                ui.add_space(8.0);
            }
            ui.horizontal(|ui| {
                if outline_button(ui, "↩  Reply").clicked() {
                    reply_to(app, latest, false, "");
                }
                if outline_button(ui, "⏪  Reply all").clicked() {
                    reply_to(app, latest, true, "");
                }
                if outline_button(ui, "↪  Forward").clicked() {
                    forward_of(app, latest);
                }
            });
        });
    });
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, id: &str) -> egui::Response {
    let r = ui
        .horizontal(|ui| {
            ui.add_sized([60.0, 28.0], egui::Label::new(RichText::new(label).color(text2())));
            ui.add_sized([ui.available_width(), 28.0], egui::TextEdit::singleline(value).id(egui::Id::new(id)).frame(false).text_color(text()))
        })
        .inner;
    let y = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), y, egui::Stroke::new(1.0_f32, theme::divider()));
    ui.add_space(4.0);
    r
}

/// Contact suggestions for the address being typed at the end of `value`.
fn suggest(app: &App, ui: &mut egui::Ui, value: &mut String) {
    let last = value.rsplit([',', ';']).next().unwrap_or("").trim().to_lowercase();
    if last.is_empty() || (last.contains('@') && last.contains('.')) {
        return;
    }
    let hits: Vec<(String, String)> = app
        .store
        .contacts
        .iter()
        .filter(|c| c.email.to_lowercase().contains(&last) || c.display(false).to_lowercase().contains(&last))
        .take(5)
        .map(|c| (c.display(false), c.email.clone()))
        .collect();
    if hits.is_empty() {
        return;
    }
    egui::Frame::group(ui.style()).show(ui, |ui| {
        for (name, email) in hits {
            if ui.selectable_label(false, format!("👤 {name}  <{email}>")).clicked() {
                let keep = match value.rfind([',', ';']) {
                    Some(i) => format!("{}; ", value[..i].trim_end()),
                    None => String::new(),
                };
                *value = format!("{keep}{email}; ");
            }
        }
    });
}

fn compose_pane(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let mut action = 0;
    let templates = app.store.settings.templates.clone();
    let parts = app.store.settings.quick_parts.clone();
    let accounts: Vec<String> = app.store.accounts.iter().map(|a| a.email.clone()).collect();
    let local_addr = app.store.account_addr.clone();
    let always_bcc = app.store.settings.always_show_bcc;
    let as_copy = app.store.settings.attach_as_copy;
    let mut insert: Option<String> = None;
    egui::Frame::default().inner_margin(egui::Margin::symmetric(20, 16)).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if primary_button(ui, "➤  Send").clicked() {
                action = 1;
            }
            if outline_button(ui, "💾  Save draft").clicked() {
                action = 2;
            }
            if outline_button(ui, "🗑  Discard").clicked() {
                action = 3;
            }
            ui.separator();
            if outline_button(ui, "📎  Attach").clicked() {
                if let Some(c) = app.compose.as_mut() {
                    c.attach_open = !c.attach_open;
                }
            }
            ui.menu_button("📄 Templates", |ui| {
                for t in &templates {
                    if ui.button(&t.name).clicked() {
                        insert = Some(t.text.clone());
                        ui.close_menu();
                    }
                }
                ui.separator();
                if ui.button("Manage templates").clicked() {
                    action = 4;
                    ui.close_menu();
                }
            });
            ui.menu_button("🧩 Quick Parts", |ui| {
                for t in &parts {
                    if ui.button(&t.name).clicked() {
                        insert = Some(t.text.clone());
                        ui.close_menu();
                    }
                }
                ui.separator();
                if ui.button("Manage quick parts").clicked() {
                    action = 5;
                    ui.close_menu();
                }
            });
            if !always_bcc {
                if let Some(c) = app.compose.as_mut() {
                    if ui.selectable_label(c.show_bcc, "Bcc").clicked() {
                        c.show_bcc = !c.show_bcc;
                    }
                }
            }
        });
        ui.add_space(8.0);
        let Some(mut c) = app.compose.take() else { return };
        if let Some(e) = &c.error {
            ui.label(RichText::new(e).color(FLAG));
        }
        if !accounts.is_empty() {
            ui.horizontal(|ui| {
                ui.add_sized([60.0, 28.0], egui::Label::new(RichText::new("From").color(text2())));
                let shown = if c.from.is_empty() { format!("{local_addr} (this computer)") } else { c.from.clone() };
                egui::ComboBox::from_id_salt("compose_from").selected_text(shown).width(320.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut c.from, String::new(), format!("{local_addr} (this computer)"));
                    for a in &accounts {
                        ui.selectable_value(&mut c.from, a.clone(), a);
                    }
                });
            });
        }
        let to = field(ui, "To", &mut c.to, "compose_to");
        if to.has_focus() {
            suggest(app, ui, &mut c.to);
        }
        let cc = field(ui, "Cc", &mut c.cc, "compose_cc");
        if cc.has_focus() {
            suggest(app, ui, &mut c.cc);
        }
        if always_bcc || c.show_bcc {
            let bcc = field(ui, "Bcc", &mut c.bcc, "compose_bcc");
            if bcc.has_focus() {
                suggest(app, ui, &mut c.bcc);
            }
        }
        field(ui, "Subject", &mut c.subject, "compose_subject");
        if c.attach_open {
            ui.horizontal(|ui| {
                ui.label(RichText::new("File").color(text2()));
                ui.add(egui::TextEdit::singleline(&mut c.attach_path).hint_text("Full path, e.g. C:\\Users\\you\\Documents\\report.pdf").desired_width(380.0));
                if ui.button("Add").clicked() {
                    let path = c.attach_path.trim().trim_matches('"').to_string();
                    match std::fs::metadata(&path) {
                        Ok(meta) if meta.is_file() => {
                            let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(path.clone());
                            let note = if as_copy { "" } else { " (link)" };
                            c.attachments.push(Attachment { name: format!("{name}{note}"), size: meta.len(), path });
                            c.attach_path.clear();
                            c.attach_open = false;
                            c.error = None;
                        }
                        _ => c.error = Some("That file wasn't found.".into()),
                    }
                }
            });
        }
        if !c.attachments.is_empty() {
            let mut remove = None;
            ui.horizontal_wrapped(|ui| {
                for (i, a) in c.attachments.iter().enumerate() {
                    if ui
                        .add(egui::Button::new(format!("📎 {} · {}  ✖", a.name, data::size_text(a.size))).stroke(egui::Stroke::new(1.0_f32, theme::divider())))
                        .on_hover_text("Remove")
                        .clicked()
                    {
                        remove = Some(i);
                    }
                }
            });
            if let Some(i) = remove {
                c.attachments.remove(i);
            }
        }
        if let Some(text_in) = insert.take() {
            c.body = format!("{text_in}\n{}", c.body);
        }
        ui.add_space(6.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_sized(
                [ui.available_width(), (ui.available_height() - 8.0).max(200.0)],
                egui::TextEdit::multiline(&mut c.body)
                    .id(egui::Id::new("compose_body"))
                    .hint_text("Type your message here")
                    .frame(false)
                    .text_color(text()),
            );
        });
        app.compose = Some(c);
    });
    match action {
        1 => send(app, &ctx),
        2 => save_draft(app, &ctx),
        3 => discard(app, &ctx),
        4 => {
            app.settings_open = true;
            app.settings_page = crate::settings::Page::Templates;
        }
        5 => {
            app.settings_open = true;
            app.settings_page = crate::settings::Page::QuickParts;
        }
        _ => {}
    }
}
