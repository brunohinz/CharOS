//! Tudo que fala com o Linux: rede (nmcli), som (wpctl), bateria, jogos da Steam,
//! aplicativos (.desktop), informações do sistema e energia (systemctl).
//! No modo demo (fora do Linux ou com --demo) devolve dados de exemplo.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

pub static DEMO: AtomicBool = AtomicBool::new(false);
static DEMO_VOL: AtomicU8 = AtomicU8::new(45);
static DEMO_MUTE: AtomicBool = AtomicBool::new(false);

fn demo() -> bool {
    DEMO.load(Ordering::Relaxed)
}

#[derive(Clone, Default)]
pub struct Status {
    pub net: Option<String>,
    pub vol: Option<(u8, bool)>,
    pub bat: Option<(u8, bool)>,
}

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub exec: String,
    pub terminal: bool,
}

#[derive(Clone)]
pub struct Wifi {
    pub ssid: String,
    pub signal: u8,
    pub secure: bool,
    pub active: bool,
}

fn out(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

fn quiet(cmd: &str, args: &[&str]) -> bool {
    Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

pub fn user() -> String {
    std::env::var("USER").unwrap_or_else(|_| "jogador".into())
}

// ---------------------------------------------------------------- status

pub fn status() -> Status {
    Status { net: net(), vol: volume(), bat: battery() }
}

/// Divide uma linha do `nmcli -t`, onde ':' separa campos e '\:' é um ':' de verdade.
fn split_nmcli(line: &str) -> Vec<String> {
    let mut v = vec![];
    let mut cur = String::new();
    let mut esc = false;
    for c in line.chars() {
        if esc {
            cur.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == ':' {
            v.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    v.push(cur);
    v
}

fn net() -> Option<String> {
    if demo() {
        return Some("CasaNet 78%".into());
    }
    if let Some(o) = out("nmcli", &["-t", "-f", "ACTIVE,SSID,SIGNAL", "dev", "wifi"]) {
        for l in o.lines() {
            let f = split_nmcli(l);
            if f.len() >= 3 && f[0] == "yes" {
                return Some(format!("{} {}%", f[1], f[2]));
            }
        }
    }
    let o = out("nmcli", &["-t", "-f", "TYPE,STATE", "dev"])?;
    o.lines().any(|l| l.starts_with("ethernet:connected")).then(|| "cabo".to_string())
}

pub fn volume() -> Option<(u8, bool)> {
    if demo() {
        return Some((DEMO_VOL.load(Ordering::Relaxed), DEMO_MUTE.load(Ordering::Relaxed)));
    }
    // "Volume: 0.45" ou "Volume: 0.45 [MUTED]"
    let o = out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"])?;
    let v: f32 = o.split_whitespace().nth(1)?.parse().ok()?;
    Some(((v * 100.0).round().clamp(0.0, 150.0) as u8, o.contains("MUTED")))
}

fn battery() -> Option<(u8, bool)> {
    if demo() {
        return Some((83, false));
    }
    for e in fs::read_dir("/sys/class/power_supply").ok()?.flatten() {
        if !e.file_name().to_string_lossy().starts_with("BAT") {
            continue;
        }
        let p = e.path();
        let cap = fs::read_to_string(p.join("capacity")).ok()?.trim().parse().ok()?;
        let charging = fs::read_to_string(p.join("status")).map(|s| s.trim() == "Charging").unwrap_or(false);
        return Some((cap, charging));
    }
    None
}

// ---------------------------------------------------------------- som

pub fn set_volume(up: bool) {
    if demo() {
        let v = DEMO_VOL.load(Ordering::Relaxed) as i16 + if up { 5 } else { -5 };
        DEMO_VOL.store(v.clamp(0, 100) as u8, Ordering::Relaxed);
        return;
    }
    quiet("wpctl", &["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", if up { "5%+" } else { "5%-" }]);
}

pub fn toggle_mute() {
    if demo() {
        DEMO_MUTE.fetch_xor(true, Ordering::Relaxed);
        return;
    }
    quiet("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]);
}

// ---------------------------------------------------------------- rede

pub fn wifi_list() -> Vec<Wifi> {
    if demo() {
        let w = |s: &str, sig, sec, act| Wifi { ssid: s.into(), signal: sig, secure: sec, active: act };
        return vec![w("CasaNet", 78, true, true), w("CasaNet_5G", 64, true, false), w("Vizinho-2.4", 31, true, false), w("Cafe Livre", 22, false, false)];
    }
    let Some(o) = out("nmcli", &["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "dev", "wifi", "list"]) else { return vec![] };
    let mut by: BTreeMap<String, Wifi> = BTreeMap::new();
    for l in o.lines() {
        let f = split_nmcli(l);
        if f.len() < 4 || f[1].is_empty() {
            continue;
        }
        let w = Wifi {
            ssid: f[1].clone(),
            signal: f[2].parse().unwrap_or(0),
            secure: !f[3].trim().is_empty() && f[3].trim() != "--",
            active: f[0].trim() == "*",
        };
        match by.get(&w.ssid) {
            Some(old) if old.signal >= w.signal && !w.active => {}
            _ => {
                by.insert(w.ssid.clone(), w);
            }
        }
    }
    let mut v: Vec<Wifi> = by.into_values().collect();
    v.sort_by(|a, b| b.active.cmp(&a.active).then(b.signal.cmp(&a.signal)));
    v
}

pub fn wifi_connect(ssid: &str, password: &str) -> Result<String, String> {
    if demo() {
        std::thread::sleep(std::time::Duration::from_millis(1200));
        return Ok(format!("(demo) conectado a {ssid}"));
    }
    let mut c = Command::new("nmcli");
    c.args(["dev", "wifi", "connect", ssid]);
    if !password.is_empty() {
        c.args(["password", password]);
    }
    let o = c.stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(format!("conectado a {ssid}"))
    } else {
        let err = String::from_utf8_lossy(&o.stderr);
        let line = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("erro desconhecido");
        Err(line.trim().trim_start_matches("Error: ").to_string())
    }
}

// ---------------------------------------------------------------- jogos

/// Lê um valor de uma linha de arquivo VDF da Steam: "chave"  "valor".
fn vdf_value(line: &str, key: &str) -> Option<String> {
    let parts: Vec<&str> = line.trim().split('"').collect();
    (parts.len() >= 4 && parts[1] == key).then(|| parts[3].replace("\\\\", "\\"))
}

pub fn steam_games() -> Vec<Entry> {
    if demo() {
        return ["Caverna 64", "Corrida Neon", "Estrela Distante", "Fazenda de Bits", "Masmorra ASCII", "Pixel Rally"]
            .iter()
            .enumerate()
            .map(|(i, n)| Entry { name: n.to_string(), exec: format!("steam -silent steam://rungameid/{}", 1000 + i), terminal: false })
            .collect();
    }
    let h = home();
    let roots = [
        h.join(".local/share/Steam"),
        h.join(".steam/steam"),
        h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ];
    let mut libs: Vec<PathBuf> = vec![];
    for r in &roots {
        let sa = r.join("steamapps");
        if !sa.is_dir() {
            continue;
        }
        libs.push(sa.clone());
        if let Ok(t) = fs::read_to_string(sa.join("libraryfolders.vdf")) {
            libs.extend(t.lines().filter_map(|l| vdf_value(l, "path")).map(|p| PathBuf::from(p).join("steamapps")));
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut games: BTreeMap<String, Entry> = BTreeMap::new();
    for lib in libs {
        let key = fs::canonicalize(&lib).unwrap_or(lib.clone());
        if !seen.insert(key) {
            continue;
        }
        let Ok(rd) = fs::read_dir(&lib) else { continue };
        for e in rd.flatten() {
            let fname = e.file_name().to_string_lossy().into_owned();
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }
            let Ok(t) = fs::read_to_string(e.path()) else { continue };
            let id = t.lines().find_map(|l| vdf_value(l, "appid"));
            let name = t.lines().find_map(|l| vdf_value(l, "name"));
            let (Some(id), Some(name)) = (id, name) else { continue };
            let runtime = ["Proton", "Steam Linux Runtime", "Steamworks Common", "SteamVR"];
            if runtime.iter().any(|r| name.starts_with(r)) {
                continue;
            }
            games.insert(
                id.clone(),
                Entry { name, exec: format!("steam -silent steam://rungameid/{id}"), terminal: false },
            );
        }
    }
    let mut v: Vec<Entry> = games.into_values().collect();
    v.sort_by_key(|e| e.name.to_lowercase());
    v
}

// ---------------------------------------------------------------- aplicativos

fn clean_exec(e: &str) -> String {
    let mut s = String::new();
    let mut it = e.chars();
    while let Some(c) = it.next() {
        if c == '%' {
            if it.next() == Some('%') {
                s.push('%');
            }
        } else {
            s.push(c);
        }
    }
    // o flatpak usa marcadores @@u ... @@ em volta dos argumentos de arquivo
    s.split(' ').filter(|t| !t.starts_with("@@")).collect::<Vec<_>>().join(" ").trim().to_string()
}

fn parse_desktop(path: &Path) -> Option<Entry> {
    let text = fs::read_to_string(path).ok()?;
    let mut in_main = false;
    let (mut name, mut name_pt, mut exec) = (None, None, None);
    let (mut terminal, mut hidden, mut app) = (false, false, false);
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "Name" => name = Some(v.to_string()),
            "Name[pt_BR]" => name_pt = Some(v.to_string()),
            "Name[pt]" if name_pt.is_none() => name_pt = Some(v.to_string()),
            "Exec" => exec = Some(clean_exec(v)),
            "Terminal" => terminal = v == "true",
            "NoDisplay" | "Hidden" if v == "true" => hidden = true,
            "Type" => app = v == "Application",
            _ => {}
        }
    }
    if hidden || !app {
        return None;
    }
    Some(Entry { name: name_pt.or(name)?, exec: exec.filter(|e| !e.is_empty())?, terminal })
}

pub fn apps() -> Vec<Entry> {
    if demo() {
        let e = |n: &str, t| Entry { name: n.into(), exec: n.to_lowercase(), terminal: t };
        return vec![
            e("Discord", false),
            e("Firefox", false),
            e("Gerenciador de arquivos", false),
            e("Heroic Games Launcher", false),
            e("htop", true),
            e("Lutris", false),
            e("OBS Studio", false),
            e("Steam", false),
        ];
    }
    let h = home();
    let dirs = [
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        h.join(".local/share/flatpak/exports/share/applications"),
        h.join(".local/share/applications"),
    ];
    // a mesma id em uma pasta mais "pessoal" substitui a do sistema
    let mut by: BTreeMap<String, Option<Entry>> = BTreeMap::new();
    for d in dirs {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            if id.ends_with(".desktop") {
                by.insert(id, parse_desktop(&e.path()));
            }
        }
    }
    let mut v: Vec<Entry> = by.into_values().flatten().collect();
    v.sort_by_key(|e| e.name.to_lowercase());
    v.dedup_by(|a, b| a.name == b.name);
    v
}

/// Abre um programa gráfico sem prender a interface (sem saída no terminal).
pub fn spawn(cmd: &str) {
    let child = Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    if let Ok(mut c) = child {
        std::thread::spawn(move || {
            let _ = c.wait();
        });
    }
}

// ---------------------------------------------------------------- sistema

pub fn sysinfo() -> Vec<(String, String)> {
    if demo() {
        return vec![
            ("Sistema".into(), "CharOS (base Bazzite, modo demo)".into()),
            ("Kernel".into(), "6.17.7-ba01.fc43.x86_64".into()),
            ("Máquina".into(), "charos".into()),
            ("Processador".into(), "AMD Ryzen 5 5600".into()),
            ("Memória".into(), "5.2 / 15.6 GB em uso".into()),
            ("Ligado há".into(), "1h 24min".into()),
        ];
    }
    let mut v = vec![];
    let os = fs::read_to_string("/etc/os-release").ok().and_then(|t| {
        t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|s| s.trim_matches('"').to_string()))
    });
    v.push(("Sistema".into(), format!("CharOS sobre {}", os.unwrap_or_else(|| "Linux".into()))));
    if let Some(k) = out("uname", &["-r"]) {
        v.push(("Kernel".into(), k.trim().into()));
    }
    if let Ok(hn) = fs::read_to_string("/proc/sys/kernel/hostname") {
        v.push(("Máquina".into(), hn.trim().into()));
    }
    if let Ok(t) = fs::read_to_string("/proc/cpuinfo") {
        if let Some(m) = t.lines().find_map(|l| l.strip_prefix("model name").and_then(|r| r.split_once(':')).map(|(_, m)| m.trim().to_string())) {
            v.push(("Processador".into(), m));
        }
    }
    if let Ok(t) = fs::read_to_string("/proc/meminfo") {
        let kb = |key: &str| {
            t.lines().find_map(|l| l.strip_prefix(key)).and_then(|r| r.split_whitespace().next()).and_then(|n| n.parse::<f64>().ok())
        };
        if let (Some(total), Some(avail)) = (kb("MemTotal:"), kb("MemAvailable:")) {
            let gb = |k: f64| k / 1024.0 / 1024.0;
            v.push(("Memória".into(), format!("{:.1} / {:.1} GB em uso", gb(total - avail), gb(total))));
        }
    }
    if let Ok(t) = fs::read_to_string("/proc/uptime") {
        if let Some(s) = t.split_whitespace().next().and_then(|s| s.parse::<f64>().ok()) {
            let m = (s / 60.0) as u64;
            v.push(("Ligado há".into(), format!("{}h {:02}min", m / 60, m % 60)));
        }
    }
    if let Ok(t) = fs::read_to_string("/usr/share/ublue-os/image-info.json") {
        if let Some(r) = t.split("\"image-ref\"").nth(1).and_then(|r| r.split('"').nth(1)) {
            v.push(("Imagem".into(), r.trim_start_matches("ostree-image-signed:docker://").to_string()));
        }
    }
    v
}

pub fn power(cmd: &str) {
    if !demo() {
        quiet("systemctl", &[cmd]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nmcli_split_handles_escaped_colons() {
        assert_eq!(split_nmcli("yes:Rede\\:Casa:80"), vec!["yes", "Rede:Casa", "80"]);
    }

    #[test]
    fn exec_field_codes_are_removed() {
        assert_eq!(clean_exec("firefox %u"), "firefox");
        assert_eq!(
            clean_exec("/usr/bin/flatpak run --command=x org.App @@u %U @@"),
            "/usr/bin/flatpak run --command=x org.App"
        );
        assert_eq!(clean_exec("echo 100%%"), "echo 100%");
    }

    #[test]
    fn vdf_values() {
        assert_eq!(vdf_value("\t\"name\"\t\t\"Jogo X\"", "name").as_deref(), Some("Jogo X"));
        assert_eq!(vdf_value("\"path\" \"D:\\\\Steam\"", "path").as_deref(), Some("D:\\Steam"));
        assert_eq!(vdf_value("\"appid\" \"10\"", "name"), None);
    }
}
