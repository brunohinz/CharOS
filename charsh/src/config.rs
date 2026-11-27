//! Preferências salvas em ~/.config/charos/config (formato chave=valor).

use std::{fs, path::PathBuf};

pub struct Config {
    pub fx: usize,
    pub theme: usize,
    pub dim: f32,
    pub boot: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { fx: 0, theme: 0, dim: 0.4, boot: true }
    }
}

fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("charos").join("config"))
}

impl Config {
    pub fn load() -> Config {
        let mut c = Config::default();
        let Some(text) = path().and_then(|p| fs::read_to_string(p).ok()) else { return c };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "fx" => c.fx = v.parse().unwrap_or(c.fx),
                "theme" => c.theme = v.parse().unwrap_or(c.theme),
                "dim" => c.dim = v.parse::<f32>().unwrap_or(c.dim).clamp(0.1, 1.0),
                "boot" => c.boot = v != "0",
                _ => {}
            }
        }
        c
    }

    pub fn save(&self) {
        let Some(p) = path() else { return };
        if let Some(dir) = p.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let text = format!(
            "fx={}\ntheme={}\ndim={:.1}\nboot={}\n",
            self.fx,
            self.theme,
            self.dim,
            if self.boot { 1 } else { 0 }
        );
        let _ = fs::write(p, text);
    }
}
