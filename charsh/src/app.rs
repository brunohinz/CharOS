//! Estado da interface e o que cada ação faz.

use crate::config::Config;
use crate::fx::{self, KINDS};
use crate::input::Action;
use crate::sys;
use crate::theme::{THEMES, Theme};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

pub const BOOT_LEN: f64 = 3.2;
const TOAST_LEN: f64 = 3.5;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Home,
    Games,
    Apps,
    Terminal,
    Network,
    Sound,
    Visual,
    System,
    Power,
}

pub const MENU: [Item; 9] = [
    Item::Home,
    Item::Games,
    Item::Apps,
    Item::Terminal,
    Item::Network,
    Item::Sound,
    Item::Visual,
    Item::System,
    Item::Power,
];

impl Item {
    pub fn label(self) -> &'static str {
        match self {
            Item::Home => "INÍCIO",
            Item::Games => "JOGOS",
            Item::Apps => "APLICATIVOS",
            Item::Terminal => "TERMINAL",
            Item::Network => "REDE",
            Item::Sound => "SOM",
            Item::Visual => "VISUAL",
            Item::System => "SISTEMA",
            Item::Power => "ENERGIA",
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Item::Home => "~",
            Item::Games => "&",
            Item::Apps => "#",
            Item::Terminal => "$",
            Item::Network => "@",
            Item::Sound => "%",
            Item::Visual => "*",
            Item::System => "=",
            Item::Power => "!",
        }
    }
    fn slug(self) -> &'static str {
        match self {
            Item::Home => "inicio",
            Item::Games => "jogos",
            Item::Apps => "apps",
            Item::Terminal => "terminal",
            Item::Network => "rede",
            Item::Sound => "som",
            Item::Visual => "visual",
            Item::System => "sistema",
            Item::Power => "energia",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Menu,
    Panel,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PowerAct {
    Off,
    Reboot,
    Suspend,
    Logout,
}

pub const POWER: [PowerAct; 4] = [PowerAct::Off, PowerAct::Reboot, PowerAct::Suspend, PowerAct::Logout];

impl PowerAct {
    pub fn label(self) -> &'static str {
        match self {
            PowerAct::Off => "Desligar",
            PowerAct::Reboot => "Reiniciar",
            PowerAct::Suspend => "Suspender",
            PowerAct::Logout => "Sair do CharOS",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            PowerAct::Off => "desliga o computador",
            PowerAct::Reboot => "reinicia o computador",
            PowerAct::Suspend => "dorme e acorda rápido",
            PowerAct::Logout => "volta para a tela de login",
        }
    }
    pub fn question(self) -> &'static str {
        match self {
            PowerAct::Off => "Desligar o computador?",
            PowerAct::Reboot => "Reiniciar o computador?",
            PowerAct::Suspend => "Suspender o computador?",
            PowerAct::Logout => "Sair do CharOS?",
        }
    }
}

pub enum Modal {
    None,
    Password { ssid: String, buf: String },
    Confirm(PowerAct),
    Busy(String),
}

/// Pedido para o laço principal: rodar um comando no próprio terminal, com a interface pausada.
pub enum Request {
    Run { cmd: String, pause: bool },
}

pub const GAME_FIXED: usize = 2; // "Steam (modo TV)" e "Steam (biblioteca)"
pub const SYSTEM_ACTIONS: [(&str, &str); 2] = [
    ("Atualizar o sistema", "ujust update"),
    ("Monitor de recursos", "btop / top"),
];
pub const SOUND_ROWS: usize = 2;

pub struct App {
    pub demo: bool,
    pub t: f64,
    last: Instant,
    pub boot: Option<f64>,
    pub menu: usize,
    pub focus: Focus,
    pub sel: usize,
    pub filter: String,
    pub fx: fx::Fx,
    pub cfg: Config,
    pub status: Arc<Mutex<sys::Status>>,
    pub games: Option<Vec<sys::Entry>>,
    pub apps: Option<Vec<sys::Entry>>,
    pub wifi: Option<Vec<sys::Wifi>>,
    wifi_job: Option<mpsc::Receiver<Result<String, String>>>,
    pub info: Option<Vec<(String, String)>>,
    pub modal: Modal,
    pub toast: Option<(String, f64)>,
    pub request: Option<Request>,
    pub quit: bool,
}

impl App {
    pub fn new(demo: bool) -> App {
        let cfg = Config::load();
        let status = Arc::new(Mutex::new(sys::status()));
        let st = Arc::clone(&status);
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(3));
                let s = sys::status();
                if let Ok(mut g) = st.lock() {
                    *g = s;
                }
            }
        });
        App {
            demo,
            t: 0.0,
            last: Instant::now(),
            boot: cfg.boot.then_some(0.0),
            menu: 0,
            focus: Focus::Menu,
            sel: 0,
            filter: String::new(),
            fx: fx::Fx::new(KINDS[cfg.fx.min(KINDS.len() - 1)]),
            cfg,
            status,
            games: None,
            apps: None,
            wifi: None,
            wifi_job: None,
            info: None,
            modal: Modal::None,
            toast: None,
            request: None,
            quit: false,
        }
    }

    pub fn theme(&self) -> &'static Theme {
        &THEMES[self.cfg.theme % THEMES.len()]
    }

    pub fn item(&self) -> Item {
        MENU[self.menu]
    }

    pub fn status(&self) -> sys::Status {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Escolhe a seção pelo nome (usado pelo --snapshot).
    pub fn select(&mut self, slug: &str) -> bool {
        match MENU.iter().position(|i| i.slug() == slug) {
            Some(i) => {
                self.menu = i;
                self.load();
                true
            }
            None => false,
        }
    }

    pub fn tick(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        self.t += dt as f64;
        self.fx.step(dt);
        if let Some(b) = &mut self.boot {
            *b += dt as f64;
            if *b > BOOT_LEN {
                self.boot = None;
            }
        }
        if let Some(rx) = &self.wifi_job {
            if let Ok(r) = rx.try_recv() {
                self.wifi_job = None;
                self.modal = Modal::None;
                match r {
                    Ok(m) => self.say(m),
                    Err(e) => self.say(format!("Não conectou: {e}")),
                }
                self.wifi = Some(sys::wifi_list());
                let s = sys::status();
                if let Ok(mut g) = self.status.lock() {
                    *g = s;
                }
            }
        }
        if let Some((_, at)) = &self.toast {
            if self.t - at > TOAST_LEN {
                self.toast = None;
            }
        }
    }

    /// Depois de voltar de um comando no terminal.
    pub fn resumed(&mut self) {
        self.last = Instant::now();
    }

    pub fn say(&mut self, m: impl Into<String>) {
        self.toast = Some((m.into(), self.t));
    }

    fn load(&mut self) {
        match self.item() {
            Item::Games if self.games.is_none() => self.games = Some(sys::steam_games()),
            Item::Apps if self.apps.is_none() => self.apps = Some(sys::apps()),
            Item::Network if self.wifi.is_none() => self.wifi = Some(sys::wifi_list()),
            Item::System if self.info.is_none() => self.info = Some(sys::sysinfo()),
            _ => {}
        }
    }

    pub fn filtered_apps(&self) -> Vec<&sys::Entry> {
        let f = self.filter.to_lowercase();
        self.apps.iter().flatten().filter(|a| f.is_empty() || a.name.to_lowercase().contains(&f)).collect()
    }

    pub fn panel_len(&self) -> usize {
        match self.item() {
            Item::Games => GAME_FIXED + self.games.as_ref().map_or(0, Vec::len),
            Item::Apps => self.filtered_apps().len(),
            Item::Network => 1 + self.wifi.as_ref().map_or(0, Vec::len),
            Item::Sound => SOUND_ROWS,
            Item::Visual => KINDS.len() + 2,
            Item::System => SYSTEM_ACTIONS.len(),
            Item::Power => POWER.len(),
            Item::Home | Item::Terminal => 0,
        }
    }

    pub fn on_action(&mut self, a: Action) {
        if self.boot.is_some() {
            self.boot = None;
            return;
        }
        match std::mem::replace(&mut self.modal, Modal::None) {
            Modal::None => {}
            Modal::Busy(m) => {
                self.modal = Modal::Busy(m);
                return;
            }
            Modal::Confirm(p) => {
                match a {
                    Action::Enter | Action::Char('s') | Action::Char('S') => self.do_power(p),
                    Action::Back | Action::Char('n') | Action::Char('N') => {}
                    _ => self.modal = Modal::Confirm(p),
                }
                return;
            }
            Modal::Password { ssid, mut buf } => {
                match a {
                    Action::Enter => self.start_wifi(ssid, buf),
                    Action::Back => {}
                    Action::Char(c) => {
                        buf.push(c);
                        self.modal = Modal::Password { ssid, buf };
                    }
                    Action::Backspace => {
                        buf.pop();
                        self.modal = Modal::Password { ssid, buf };
                    }
                    _ => self.modal = Modal::Password { ssid, buf },
                }
                return;
            }
        }
        if a == Action::Quit {
            self.modal = Modal::Confirm(PowerAct::Logout);
            return;
        }
        match self.focus {
            Focus::Menu => self.on_menu(a),
            Focus::Panel => self.on_panel(a),
        }
    }

    fn move_menu(&mut self, to: usize) {
        if to != self.menu {
            self.menu = to;
            self.sel = 0;
            self.filter.clear();
            self.load();
        }
    }

    fn on_menu(&mut self, a: Action) {
        let n = MENU.len();
        match a {
            Action::Up | Action::Char('k') => self.move_menu((self.menu + n - 1) % n),
            Action::Down | Action::Char('j') => self.move_menu((self.menu + 1) % n),
            Action::PageUp => self.move_menu(0),
            Action::PageDown => self.move_menu(n - 1),
            Action::Char(c @ '1'..='9') => self.move_menu(c as usize - '1' as usize),
            Action::Enter | Action::Right | Action::Char('l') | Action::Char(' ') => self.enter(),
            _ => {}
        }
    }

    fn enter(&mut self) {
        match self.item() {
            Item::Home => {}
            Item::Terminal => {
                self.request = Some(Request::Run {
                    cmd: "clear; printf '\\033[1mCharOS\\033[0m :: terminal  (digite exit para voltar)\\n\\n'; exec \"${SHELL:-/bin/bash}\"".into(),
                    pause: false,
                })
            }
            _ => {
                self.focus = Focus::Panel;
                self.sel = 0;
                self.load();
            }
        }
    }

    fn on_panel(&mut self, a: Action) {
        let len = self.panel_len();
        let typing = self.item() == Item::Apps;
        let last = len.saturating_sub(1);
        match a {
            Action::Back => {
                if typing && !self.filter.is_empty() {
                    self.filter.clear();
                    self.sel = 0;
                } else {
                    self.focus = Focus::Menu;
                }
            }
            Action::Char(c) if typing => {
                self.filter.push(c);
                self.sel = 0;
            }
            Action::Backspace if typing => {
                self.filter.pop();
                self.sel = 0;
            }
            Action::Up | Action::Char('k') => self.sel = self.sel.saturating_sub(1),
            Action::Down | Action::Char('j') => self.sel = (self.sel + 1).min(last),
            Action::PageUp => self.sel = self.sel.saturating_sub(10),
            Action::PageDown => self.sel = (self.sel + 10).min(last),
            Action::Left | Action::Char('h') => {
                if !self.adjust(-1) {
                    self.focus = Focus::Menu;
                }
            }
            Action::Right | Action::Char('l') => {
                self.adjust(1);
            }
            Action::Char('r') if self.item() == Item::Network => self.rescan(),
            Action::Enter | Action::Char(' ') => self.activate(),
            _ => {}
        }
    }

    /// Esquerda/direita em linhas que têm valor (volume, tema, brilho). Devolve se tratou.
    fn adjust(&mut self, d: i32) -> bool {
        let k = KINDS.len();
        match (self.item(), self.sel) {
            (Item::Sound, 0) => {
                sys::set_volume(d > 0);
                self.refresh_volume();
                true
            }
            (Item::Visual, s) if s == k => {
                let n = THEMES.len() as i32;
                self.cfg.theme = ((self.cfg.theme as i32 + d).rem_euclid(n)) as usize;
                self.cfg.save();
                true
            }
            (Item::Visual, s) if s == k + 1 => {
                self.cfg.dim = ((self.cfg.dim + 0.1 * d as f32) * 10.0).round() / 10.0;
                self.cfg.dim = self.cfg.dim.clamp(0.1, 1.0);
                self.cfg.save();
                true
            }
            _ => false,
        }
    }

    fn refresh_volume(&mut self) {
        let v = sys::volume();
        if let Ok(mut g) = self.status.lock() {
            g.vol = v;
        }
    }

    fn rescan(&mut self) {
        self.wifi = Some(sys::wifi_list());
        self.say("Lista de redes atualizada");
    }

    fn launch(&mut self, name: &str, cmd: &str) {
        if self.demo {
            self.say(format!("(demo) abriria {name}"));
        } else {
            sys::spawn(cmd);
            self.say(format!("Abrindo {name}..."));
        }
    }

    fn activate(&mut self) {
        let s = self.sel;
        match self.item() {
            Item::Games => match s {
                0 => self.launch("Steam (modo TV)", "steam -gamepadui"),
                1 => self.launch("Steam", "steam"),
                _ => {
                    if let Some(g) = self.games.as_ref().and_then(|g| g.get(s - GAME_FIXED)).cloned() {
                        self.launch(&g.name, &g.exec);
                    }
                }
            },
            Item::Apps => {
                if let Some(e) = self.filtered_apps().get(s).map(|e| (*e).clone()) {
                    if e.terminal {
                        self.request = Some(Request::Run { cmd: e.exec, pause: true });
                    } else {
                        self.launch(&e.name, &e.exec);
                    }
                }
            }
            Item::Network => {
                if s == 0 {
                    self.rescan();
                } else if let Some(w) = self.wifi.as_ref().and_then(|w| w.get(s - 1)).cloned() {
                    if w.active {
                        self.say(format!("Já conectado a {}", w.ssid));
                    } else if !w.secure {
                        self.start_wifi(w.ssid, String::new());
                    } else {
                        self.modal = Modal::Password { ssid: w.ssid, buf: String::new() };
                    }
                }
            }
            Item::Sound => {
                if s == 1 {
                    sys::toggle_mute();
                    self.refresh_volume();
                }
            }
            Item::Visual => {
                if s < KINDS.len() {
                    self.cfg.fx = s;
                    self.fx.set_kind(KINDS[s]);
                    self.cfg.save();
                } else {
                    self.adjust(1);
                }
            }
            Item::System => {
                let cmd = match s {
                    0 => "ujust update",
                    _ => "if command -v btop >/dev/null; then exec btop; else exec top; fi",
                };
                self.request = Some(Request::Run { cmd: cmd.into(), pause: s == 0 });
            }
            Item::Power => self.modal = Modal::Confirm(POWER[s.min(POWER.len() - 1)]),
            Item::Home | Item::Terminal => {}
        }
    }

    fn start_wifi(&mut self, ssid: String, password: String) {
        self.modal = Modal::Busy(format!("Conectando a {ssid}"));
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(sys::wifi_connect(&ssid, &password));
        });
        self.wifi_job = Some(rx);
    }

    fn do_power(&mut self, p: PowerAct) {
        match p {
            PowerAct::Logout => self.quit = true,
            _ if self.demo => self.say(format!("(demo) {}", p.label().to_lowercase())),
            PowerAct::Off => sys::power("poweroff"),
            PowerAct::Reboot => sys::power("reboot"),
            PowerAct::Suspend => sys::power("suspend"),
        }
    }
}
