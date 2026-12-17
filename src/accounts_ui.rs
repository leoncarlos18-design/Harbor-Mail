//! Settings › Accounts › Email accounts: adding, syncing and removing Microsoft and Gmail accounts.

use crate::accounts;
use crate::data::{Account, AuthKind, Provider};
use crate::theme::*;
use crate::App;
use eframe::egui::{self, RichText};

pub struct Form {
    pub provider: Provider,
    pub email: String,
    pub name: String,
    pub password: String,
    pub client_id: String,
    pub use_code: bool,
    pub imap_host: String,
    pub imap_port: u16,
    pub smtp_host: String,
    pub smtp_port: u16,
    /// Microsoft sign-in in progress: account, code to type, page to type it on.
    pub device: Option<(String, String, String)>,
    pub error: String,
}

impl Default for Form {
    fn default() -> Self {
        Form {
            provider: Provider::Microsoft,
            email: String::new(),
            name: String::new(),
            password: String::new(),
            client_id: String::new(),
            use_code: true,
            imap_host: String::new(),
            imap_port: 993,
            smtp_host: String::new(),
            smtp_port: 465,
            device: None,
            error: String::new(),
        }
    }
}

fn open_in_browser(url: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

pub fn remove_account(app: &mut App, ctx: &egui::Context, email: &str) {
    app.store.accounts.retain(|a| a.email != email);
    app.store.messages.retain(|m| m.account != email);
    accounts::forget_secret(email);
    if app.account == email {
        app.account.clear();
    }
    app.selected = app.visible_ids().first().copied();
    app.notify(ctx, format!("Removed {email}"));
    app.changed();
}

fn note(ui: &mut egui::Ui, s: &str) {
    ui.label(RichText::new(s).size(12.5).color(text2()));
}

pub fn page(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    ui.add_space(10.0);
    ui.label(RichText::new("Connected accounts").size(15.0).strong().color(text()));
    if app.store.accounts.is_empty() {
        note(ui, "None yet. Add a Microsoft or Gmail account below to send and receive real mail.");
    }
    let mut sync = None;
    let mut remove = None;
    let mut resign = None;
    for a in &app.store.accounts {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(&a.email).strong().color(text()));
                ui.label(RichText::new(a.provider.label()).size(12.0).color(text2()));
            });
            let when = a.last_sync.map(|t| format!("Last checked {}", t.format("%Y-%m-%d %H:%M"))).unwrap_or_else(|| "Not checked yet".into());
            note(ui, &format!("{when}. {}", a.status));
            ui.horizontal(|ui| {
                if ui.button("⟳ Sync now").clicked() {
                    sync = Some(a.clone());
                }
                if a.auth == AuthKind::OAuth && ui.button("Sign in again").clicked() {
                    resign = Some(a.clone());
                }
                if ui.button("🗑 Remove").clicked() {
                    remove = Some(a.email.clone());
                }
            });
        });
    }
    if let Some(a) = sync {
        if app_is_offline(app) {
            app.notify(ctx, "Syncing is off while the app is being checked");
        } else {
            app.net.sync(a);
            app.notify(ctx, "Checking for new mail…");
        }
    }
    if let Some(a) = resign {
        app.net.microsoft_sign_in(a.email.clone(), a.client_id.clone());
    }
    if let Some(e) = remove {
        app.confirm = Some(crate::Confirm::RemoveAccount(e));
    }

    if let Some((email, code, url)) = app.acct_form.device.clone() {
        ui.add_space(8.0);
        egui::Frame::group(ui.style()).fill(day_selected()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("Finish signing in {email}")).strong().color(text()));
            note(ui, &format!("Open {url} and type this code:"));
            ui.label(RichText::new(&code).size(26.0).strong().color(link()));
            ui.horizontal(|ui| {
                if primary_button(ui, "Open the sign-in page").clicked() {
                    open_in_browser(&url);
                }
                if ui.button("Copy code").clicked() {
                    ui.ctx().copy_text(code.clone());
                }
            });
            note(ui, "This page updates by itself once you've signed in.");
        });
    }

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);
    ui.label(RichText::new("Add an account").size(15.0).strong().color(text()));
    let f = &mut app.acct_form;
    ui.horizontal(|ui| {
        for p in [Provider::Microsoft, Provider::Gmail, Provider::Other] {
            if ui.selectable_label(f.provider == p, p.label().split(" (").next().unwrap_or("")).clicked() {
                f.provider = p;
                f.error.clear();
            }
        }
    });
    ui.add_space(4.0);
    egui::Grid::new("add_acct").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        ui.label("Email address");
        ui.add(egui::TextEdit::singleline(&mut f.email).hint_text(match f.provider {
            Provider::Gmail => "you@gmail.com",
            Provider::Microsoft => "you@outlook.com",
            Provider::Other => "you@example.com",
        }).desired_width(300.0));
        ui.end_row();
        ui.label("Your name");
        ui.add(egui::TextEdit::singleline(&mut f.name).hint_text("Shown to people you write to").desired_width(300.0));
        ui.end_row();
        if f.provider == Provider::Microsoft {
            ui.label("Sign in with");
            ui.horizontal(|ui| {
                ui.radio_value(&mut f.use_code, true, "a code (recommended)");
                ui.radio_value(&mut f.use_code, false, "an app password");
            });
            ui.end_row();
        }
        let password = f.provider != Provider::Microsoft || !f.use_code;
        if password {
            ui.label(if f.provider == Provider::Other { "Password" } else { "App password" });
            ui.add(egui::TextEdit::singleline(&mut f.password).password(true).desired_width(300.0));
            ui.end_row();
        } else {
            ui.label("App ID");
            ui.add(egui::TextEdit::singleline(&mut f.client_id).hint_text("Application (client) ID").desired_width(300.0));
            ui.end_row();
        }
        if f.provider == Provider::Other {
            ui.label("Incoming (IMAP)");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut f.imap_host).hint_text("imap.example.com").desired_width(220.0));
                ui.add(egui::DragValue::new(&mut f.imap_port));
            });
            ui.end_row();
            ui.label("Outgoing (SMTP)");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut f.smtp_host).hint_text("smtp.example.com").desired_width(220.0));
                ui.add(egui::DragValue::new(&mut f.smtp_port));
            });
            ui.end_row();
        }
    });
    match f.provider {
        Provider::Gmail => note(
            ui,
            "Gmail needs an app password: turn on 2-Step Verification in your Google account, then create one at myaccount.google.com/apppasswords and paste it here.",
        ),
        Provider::Microsoft if f.use_code => note(
            ui,
            "Microsoft only allows mail apps it knows, so a code sign-in needs your own free app ID: in portal.azure.com open App registrations › New registration (any account type), set \"Allow public client flows\" to Yes, add the Office 365 Exchange Online permissions IMAP.AccessAsUser.All and SMTP.Send, then copy the Application (client) ID here.",
        ),
        Provider::Microsoft => note(ui, "Use an app password from account.microsoft.com › Security. Microsoft has turned passwords off for many accounts; if it's refused, use a code."),
        Provider::Other => note(ui, "Uses secure connections. Port 465 for SMTP means a direct secure connection; other ports use STARTTLS."),
    }
    if !f.error.is_empty() {
        ui.label(RichText::new(&f.error).color(FLAG));
    }
    let add = primary_button(ui, "Add account").clicked();
    if add {
        add_account(app, ctx);
    }
}

fn app_is_offline(app: &App) -> bool {
    app.is_offline()
}

fn add_account(app: &mut App, ctx: &egui::Context) {
    let offline = app.is_offline();
    let f = &mut app.acct_form;
    let email = f.email.trim().to_lowercase();
    f.error.clear();
    if !email.contains('@') || !email.contains('.') {
        f.error = "Enter the full email address.".into();
        return;
    }
    if app.store.accounts.iter().any(|a| a.email == email) {
        f.error = "That account is already added.".into();
        return;
    }
    let use_code = f.provider == Provider::Microsoft && f.use_code;
    if use_code && f.client_id.trim().is_empty() {
        f.error = "Paste the app ID first (see the steps below).".into();
        return;
    }
    if !use_code && f.password.is_empty() {
        f.error = "Enter the password.".into();
        return;
    }
    let (ih, ip, sh, sp) = f.provider.servers();
    let (imap_host, imap_port, smtp_host, smtp_port) = if f.provider == Provider::Other {
        if f.imap_host.trim().is_empty() || f.smtp_host.trim().is_empty() {
            f.error = "Enter both server names.".into();
            return;
        }
        (f.imap_host.trim().to_string(), f.imap_port, f.smtp_host.trim().to_string(), f.smtp_port)
    } else {
        (ih.to_string(), ip, sh.to_string(), sp)
    };
    if offline {
        f.error = "Accounts can't be added while the app is being checked.".into();
        return;
    }
    if !use_code {
        if let Err(e) = accounts::save_secret(&email, &f.password) {
            f.error = format!("Couldn't save the password in Windows: {e}");
            return;
        }
    }
    let acct = Account {
        email: email.clone(),
        name: if f.name.trim().is_empty() { email.split('@').next().unwrap_or("").to_string() } else { f.name.trim().to_string() },
        provider: f.provider,
        auth: if use_code { AuthKind::OAuth } else { AuthKind::Password },
        imap_host,
        imap_port,
        smtp_host,
        smtp_port,
        client_id: f.client_id.trim().to_string(),
        last_sync: None,
        status: if use_code { "Waiting for sign-in".into() } else { "Connecting…".into() },
    };
    let client_id = acct.client_id.clone();
    app.store.accounts.push(acct.clone());
    *f = Form { provider: f.provider, ..Form::default() };
    if use_code {
        app.net.microsoft_sign_in(email.clone(), client_id);
    } else {
        app.net.sync(acct);
    }
    app.account = email.clone();
    app.folder = crate::data::Folder::Inbox;
    app.notify(ctx, format!("Added {email}"));
    app.changed();
}
