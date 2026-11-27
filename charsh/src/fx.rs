//! Efeitos de fundo desenhados só com caracteres: chuva, plasma, fogo, estrelas e donut 3D.

use crate::theme::{Theme, color, mix};
use ratatui::{buffer::Buffer, layout::Rect};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Rain,
    Plasma,
    Fire,
    Stars,
    Donut,
    Off,
}

pub const KINDS: [Kind; 6] = [Kind::Rain, Kind::Plasma, Kind::Fire, Kind::Stars, Kind::Donut, Kind::Off];

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Rain => "Chuva de caracteres",
            Kind::Plasma => "Plasma",
            Kind::Fire => "Fogo",
            Kind::Stars => "Hiperespaço",
            Kind::Donut => "Donut 3D",
            Kind::Off => "Nenhum",
        }
    }
}

pub fn hash(a: u32, b: u32, c: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ c.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    h
}

pub struct Rng(pub u32);

impl Rng {
    pub fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    pub fn f(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

pub const GLYPHS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789$+-*/=%#&_(),.;:?!|{}<>[]^~";
const RAMP: &[u8] = b" .:-=+*#%@";
const DONUT: &[u8] = b".,-~:;=!*#$@";

struct Drop {
    y: f32,
    speed: f32,
    len: f32,
}

struct Star {
    x: f32,
    y: f32,
    z: f32,
}

pub struct Fx {
    pub kind: Kind,
    w: u16,
    h: u16,
    rng: Rng,
    drops: Vec<Drop>,
    fire: Vec<u8>,
    fire_acc: f32,
    stars: Vec<Star>,
}

impl Fx {
    pub fn new(kind: Kind) -> Fx {
        Fx { kind, w: 0, h: 0, rng: Rng(0x1234_5678), drops: vec![], fire: vec![], fire_acc: 0.0, stars: vec![] }
    }

    pub fn set_kind(&mut self, kind: Kind) {
        self.kind = kind;
        self.w = 0; // força recriar o estado no próximo quadro
    }

    pub fn ensure(&mut self, w: u16, h: u16) {
        if w == self.w && h == self.h {
            return;
        }
        self.w = w;
        self.h = h;
        let hf = h as f32;
        let rng = &mut self.rng;
        self.drops = (0..w)
            .map(|_| Drop { y: rng.range(-hf, hf), speed: rng.range(6.0, 24.0), len: rng.range(4.0, (hf * 0.6).max(6.0)) })
            .collect();
        self.fire = vec![0; w as usize * h as usize];
        let n = (w as usize * h as usize / 18).clamp(60, 900);
        self.stars = (0..n)
            .map(|_| Star { x: rng.range(-1.0, 1.0), y: rng.range(-1.0, 1.0), z: rng.range(0.05, 1.0) })
            .collect();
    }

    pub fn step(&mut self, dt: f32) {
        let (w, h) = (self.w as usize, self.h as usize);
        if w == 0 || h == 0 {
            return;
        }
        let rng = &mut self.rng;
        match self.kind {
            Kind::Rain => {
                let hf = h as f32;
                for d in self.drops.iter_mut() {
                    d.y += d.speed * dt;
                    if d.y - d.len > hf {
                        d.y = -rng.range(0.0, hf * 0.5);
                        d.speed = rng.range(6.0, 24.0);
                        d.len = rng.range(4.0, (hf * 0.6).max(6.0));
                    }
                }
            }
            Kind::Fire => {
                self.fire_acc += dt;
                // a chama sobe mais ou menos 45% da tela, qualquer que seja a altura
                let extra = (36.0 / (0.45 * h as f32) - 0.5).clamp(0.0, 1.0);
                while self.fire_acc > 1.0 / 30.0 {
                    self.fire_acc -= 1.0 / 30.0;
                    fire_step(&mut self.fire, w, h, rng, extra);
                }
            }
            Kind::Stars => {
                for s in self.stars.iter_mut() {
                    s.z -= dt * 0.22;
                    if s.z <= 0.02 || (s.x / s.z).abs() > 1.05 || (s.y / s.z).abs() > 1.05 {
                        s.x = rng.range(-1.0, 1.0);
                        s.y = rng.range(-1.0, 1.0);
                        s.z = 1.0;
                    }
                }
            }
            _ => {}
        }
    }

    /// Desenha o efeito direto no buffer. `dim` (0..1) controla o quanto ele aparece.
    pub fn render(&self, buf: &mut Buffer, area: Rect, t: f64, th: &Theme, dim: f32) {
        let (w, h) = (self.w as usize, self.h as usize);
        if w == 0 || h == 0 {
            return;
        }
        let mut put = |x: usize, y: usize, ch: char, i: f32, head: bool| {
            if x >= w || y >= h {
                return;
            }
            let c = if head { mix(th.bg, th.bright, (dim * 1.4).min(1.0)) } else { mix(th.bg, th.base, i * dim) };
            if let Some(cell) = buf.cell_mut((area.x + x as u16, area.y + y as u16)) {
                cell.set_char(ch).set_fg(color(c));
            }
        };
        let tf = t as f32;
        match self.kind {
            Kind::Off => {}
            Kind::Rain => {
                for (x, d) in self.drops.iter().enumerate() {
                    let head = d.y.floor() as i32;
                    let len = d.len as i32;
                    for i in 0..len {
                        let y = head - i;
                        if y < 0 || y >= h as i32 {
                            continue;
                        }
                        let (xu, yu) = (x as u32, y as u32);
                        let mut seed = (t * 2.0) as u32;
                        if hash(xu, yu, 7) % 9 == 0 {
                            seed = (t * 14.0) as u32; // alguns caracteres trocam bem rápido
                        }
                        let g = GLYPHS[hash(xu, yu, seed) as usize % GLYPHS.len()] as char;
                        put(x, y as usize, g, (1.0 - i as f32 / len as f32) * 0.9, i == 0);
                    }
                }
            }
            Kind::Plasma => {
                let (cx, cy) = (w as f32 / 2.0, h as f32);
                for y in 0..h {
                    for x in 0..w {
                        let (fx, fy) = (x as f32, y as f32 * 2.0);
                        let v = (fx * 0.06 + tf).sin()
                            + (fy * 0.07 - tf * 1.3).sin()
                            + ((fx + fy) * 0.04 + tf * 0.7).sin()
                            + (((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt() * 0.08 - tf * 1.1).sin();
                        let i = (v + 4.0) / 8.0;
                        let idx = ((i * (RAMP.len() - 1) as f32).round() as usize).min(RAMP.len() - 1);
                        if idx > 0 {
                            put(x, y, RAMP[idx] as char, i, false);
                        }
                    }
                }
            }
            Kind::Fire => {
                for (o, &v) in self.fire.iter().enumerate() {
                    if v == 0 {
                        continue;
                    }
                    let i = v as f32 / 36.0;
                    let idx = ((i * (RAMP.len() - 1) as f32).round() as usize).clamp(1, RAMP.len() - 1);
                    put(o % w, o / w, RAMP[idx] as char, i, false);
                }
            }
            Kind::Stars => {
                let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
                for s in &self.stars {
                    let sx = cx + s.x / s.z * cx;
                    let sy = cy + s.y / s.z * cy;
                    if sx < 0.0 || sy < 0.0 {
                        continue;
                    }
                    let i = 1.0 - s.z;
                    let ch = if i > 0.85 { '@' } else if i > 0.6 { '*' } else if i > 0.35 { '+' } else { '.' };
                    put(sx as usize, sy as usize, ch, 0.3 + i * 0.7, i > 0.92);
                }
            }
            Kind::Donut => {
                let (a, b) = (tf * 0.9, tf * 0.45);
                let (sa, ca, sb, cb) = (a.sin(), a.cos(), b.sin(), b.cos());
                let s = (w as f32 / 80.0).min(h as f32 / 24.0).max(0.3);
                let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
                let mut z = vec![0f32; w * h];
                let mut lum = vec![-1i32; w * h];
                let (dt, dp) = (0.07 / s.max(1.0), 0.02 / s.max(1.0));
                let mut th_ = 0f32;
                while th_ < std::f32::consts::TAU {
                    let (st, ct) = th_.sin_cos();
                    let mut ph = 0f32;
                    while ph < std::f32::consts::TAU {
                        let (sp, cp) = ph.sin_cos();
                        let hh = ct + 2.0;
                        let d = 1.0 / (sp * hh * sa + st * ca + 5.0);
                        let tt = sp * hh * ca - st * sa;
                        let x = (cx + 30.0 * s * d * (cp * hh * cb - tt * sb)) as i32;
                        let y = (cy + 15.0 * s * d * (cp * hh * sb + tt * cb)) as i32;
                        let n = (8.0 * ((st * sa - sp * ct * ca) * cb - sp * ct * sa - st * ca - cp * ct * sb)) as i32;
                        if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                            let o = y as usize * w + x as usize;
                            if d > z[o] {
                                z[o] = d;
                                lum[o] = n.max(0);
                            }
                        }
                        ph += dp;
                    }
                    th_ += dt;
                }
                for (o, &l) in lum.iter().enumerate() {
                    if l >= 0 {
                        let li = (l as usize).min(DONUT.len() - 1);
                        put(o % w, o / w, DONUT[li] as char, 0.3 + li as f32 / 11.0 * 0.7, false);
                    }
                }
            }
        }
    }
}

/// Um passo do fogo clássico: cada célula puxa o calor da de baixo, com um pouco de vento e perda.
fn fire_step(f: &mut [u8], w: usize, h: usize, rng: &mut Rng, extra: f32) {
    for x in 0..w {
        f[(h - 1) * w + x] = 36;
    }
    for y in 1..h {
        for x in 0..w {
            let p = f[y * w + x];
            if p == 0 {
                f[(y - 1) * w + x] = 0;
                continue;
            }
            let r = (rng.next() % 4) as isize;
            let dx = (x as isize - r + 1).clamp(0, w as isize - 1) as usize;
            let decay = (r & 1) as u8 + if rng.f() < extra { 1 } else { 0 };
            f[(y - 1) * w + dx] = p.saturating_sub(decay);
        }
    }
}
