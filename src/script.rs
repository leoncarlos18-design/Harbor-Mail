//! `--script "click 300 220; key ctrl+N; type Hello; shot shots/a.png"`: plays clicks and keys
//! into the window (without touching the real mouse or keyboard) so features can be tested
//! and pictured automatically. Steps are separated by `;`.

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2};
use std::path::PathBuf;

enum Step {
    Click(Pos2, PointerButton),
    DoubleClick(Pos2),
    Move(Pos2),
    Key(Key, Modifiers),
    Type(String),
    Wait(u32),
    Shot(PathBuf),
}

pub struct Script {
    steps: Vec<Step>,
    next: usize,
    wait: u32,
    release: Option<(Pos2, PointerButton, u8)>,
    shot_request: Option<PathBuf>,
    shot_pending: bool,
}

const START_DELAY: u32 = 20;
const GAP: u32 = 6;

fn parse_mods(spec: &str) -> (Modifiers, &str) {
    let mut mods = Modifiers::NONE;
    let mut rest = spec;
    loop {
        if let Some(r) = rest.strip_prefix("ctrl+") {
            mods.ctrl = true;
            mods.command = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("shift+") {
            mods.shift = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("alt+") {
            mods.alt = true;
            rest = r;
        } else {
            return (mods, rest);
        }
    }
}

impl Script {
    pub fn parse(text: &str) -> Script {
        let mut steps = Vec::new();
        for raw in text.split(';') {
            let raw = raw.trim();
            let (cmd, arg) = raw.split_once(' ').unwrap_or((raw, ""));
            let nums: Vec<f32> = arg.split_whitespace().filter_map(|n| n.parse().ok()).collect();
            let pos = || Pos2::new(*nums.first().unwrap_or(&0.0), *nums.get(1).unwrap_or(&0.0));
            match cmd {
                "click" => steps.push(Step::Click(pos(), PointerButton::Primary)),
                "rclick" => steps.push(Step::Click(pos(), PointerButton::Secondary)),
                "dclick" => steps.push(Step::DoubleClick(pos())),
                "move" => steps.push(Step::Move(pos())),
                "key" => {
                    let (mods, name) = parse_mods(arg.trim());
                    match Key::from_name(name) {
                        Some(k) => steps.push(Step::Key(k, mods)),
                        None => eprintln!("script: unknown key {name}"),
                    }
                }
                "type" => steps.push(Step::Type(arg.to_string())),
                "wait" => steps.push(Step::Wait(arg.trim().parse().unwrap_or(10))),
                "shot" => steps.push(Step::Shot(PathBuf::from(arg.trim()))),
                "" => {}
                other => eprintln!("script: unknown step {other}"),
            }
        }
        Script {
            steps,
            next: 0,
            wait: START_DELAY,
            release: None,
            shot_request: None,
            shot_pending: false,
        }
    }

    pub fn done(&self) -> bool {
        self.next >= self.steps.len() && self.release.is_none() && !self.shot_pending && self.wait == 0
    }

    pub fn take_shot_request(&mut self) -> Option<PathBuf> {
        self.shot_request.take()
    }

    pub fn shot_saved(&mut self) {
        self.shot_pending = false;
    }

    /// Adds this frame's scripted input.
    pub fn feed(&mut self, raw: &mut egui::RawInput) {
        raw.focused = true;
        if let Some((pos, button, left)) = self.release.take() {
            raw.events.push(Event::PointerButton { pos, button, pressed: false, modifiers: Modifiers::NONE });
            if left > 0 {
                // Second click of a double click.
                raw.events.push(Event::PointerButton { pos, button, pressed: true, modifiers: Modifiers::NONE });
                self.release = Some((pos, button, left - 1));
            }
            return;
        }
        if self.shot_pending {
            return;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        let Some(step) = self.steps.get(self.next) else { return };
        self.next += 1;
        self.wait = GAP;
        match step {
            Step::Click(pos, button) => {
                raw.events.push(Event::PointerMoved(*pos));
                raw.events.push(Event::PointerButton { pos: *pos, button: *button, pressed: true, modifiers: Modifiers::NONE });
                self.release = Some((*pos, *button, 0));
            }
            Step::DoubleClick(pos) => {
                raw.events.push(Event::PointerMoved(*pos));
                raw.events.push(Event::PointerButton {
                    pos: *pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                });
                self.release = Some((*pos, PointerButton::Primary, 1));
            }
            Step::Move(pos) => raw.events.push(Event::PointerMoved(*pos)),
            Step::Key(key, mods) => {
                raw.modifiers = *mods;
                raw.events.push(Event::Key { key: *key, physical_key: None, pressed: true, repeat: false, modifiers: *mods });
                raw.events.push(Event::Key { key: *key, physical_key: None, pressed: false, repeat: false, modifiers: *mods });
            }
            Step::Type(text) => raw.events.push(Event::Text(text.clone())),
            Step::Wait(n) => self.wait = *n,
            Step::Shot(path) => {
                self.shot_request = Some(path.clone());
                self.shot_pending = true;
            }
        }
    }
}
