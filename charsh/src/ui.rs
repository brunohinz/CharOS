//! Desenho da tela. Bordas, letras grandes e efeitos: tudo caractere.

use crate::app::{App, BOOT_LEN, Focus, GAME_FIXED, Item, MENU, Modal, POWER, SYSTEM_ACTIONS};
use crate::font;
use crate::fx::{GLYPHS, KINDS, hash};
use crate::sys;
use crate::theme::{Rgb, THEMES, Theme, color, fg, mix};
use chrono::{Datelike, Local, Timelike};
use ratatui::prelude::*;
use ratatui::symbols::border;
use ratatui::widgets::{Block, Clear, Paragraph};

pub const ASCII_BORDER: border::Set = border::Set {
    top_left: "+",
    top_right: "+",
    bottom_left: "+",
    bottom_right: "+",
    vertical_left: "|",
    vertical_right: "|",
    horizontal_top: "-",
    horizontal_bottom: "-",
};

fn bg(c: Rgb) -> Style {
    Style::new().bg(color(c))
}

fn inverse(th: &Theme) -> Style {
    Style::new().fg(color(th.bg)).bg(color(th.base)).add_modifier(Modifier::BOLD)
}

/// Caixa com borda ASCII. Devolve a área de dentro.
fn panel(f: &mut Frame, area: Rect, title: &str, focused: bool, th: &Theme) -> Rect {
    f.render_widget(Clear, area);
    let border = if focused { th.base } else { th.dim };
    let title = Span::styled(format!(" {title} "), fg(if focused { th.bright } else { th.base }).add_modifier(Modifier::BOLD));
    let block = Block::bordered()
        .border_set(ASCII_BORDER)
        .border_style(fg(border))
        .style(bg(th.bg).fg(color(th.base)))
        .title(title);
    let inner = block.inner(area);
    f.render_widget(block, area);
    inner
}

fn text(f: &mut Frame, area: Rect, y: u16, s: impl Into<Line<'static>>) {
    if y < area.height {
        f.render_widget(Paragraph::new(s.into()), Rect { y: area.y + y, height: 1, ..area });
    }
}

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h }
}

fn bar(v: f32, width: usize) -> String {
    let n = ((v.clamp(0.0, 1.0) * width as f32).round() as usize).min(width);
    format!("[{}{}]", "#".repeat(n), ".".repeat(width - n))
}

/// Lista com seleção. Cada linha tem um texto à esquerda e um à direita.
fn list(f: &mut Frame, area: Rect, rows: &[(String, String)], sel: usize, active: bool, th: &Theme) {
    let h = area.height as usize;
    if h == 0 || area.width < 4 {
        return;
    }
    let off = if sel >= h { sel + 1 - h } else { 0 };
    for (k, (l, r)) in rows.iter().enumerate().skip(off).take(h) {
        let y = (k - off) as u16;
        let row = Rect { y: area.y + y, height: 1, ..area };
        let chosen = k == sel;
        let style = if chosen && active {
            inverse(th)
        } else if chosen {
            fg(th.bright)
        } else {
            fg(th.base)
        };
        if chosen && active {
            f.render_widget(Paragraph::new("").style(style), row);
        }
        let mark = if chosen { "> " } else { "  " };
        f.render_widget(Paragraph::new(format!("{mark}{l}")).style(style), row);
        if !r.is_empty() {
            let rs = if chosen && active { style } else { fg(th.dim) };
            f.render_widget(Paragraph::new(Span::styled(format!("{r} "), rs)).alignment(Alignment::Right), row);
        }
    }
    if rows.len() > h {
        let x = area.x + area.width - 1;
        let s = fg(th.dim);
        if off > 0 {
            f.buffer_mut().set_string(x, area.y, "^", s);
        }
        if off + h < rows.len() {
            f.buffer_mut().set_string(x, area.y + area.height - 1, "v", s);
        }
    }
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    let th = app.theme();
    f.render_widget(Block::new().style(bg(th.bg).fg(color(th.base))), area);
    app.fx.ensure(area.width, area.height);
    let dim = if app.boot.is_some() { 0.5 } else { app.cfg.dim };
    app.fx.render(f.buffer_mut(), area, app.t, th, dim);

    if let Some(bt) = app.boot {
        boot(f, area, bt, th);
        return;
    }

    let [top, body, bottom] = Layout::vertical([Constraint::Length(1), Constraint::Min(0), Constraint::Length(1)]).areas(area);
    topbar(f, app, top, th);
    hints(f, app, bottom, th);

    let body = body.inner(Margin::new(2, 1));
    let mw = (body.width / 3).clamp(16, 26);
    let [left, right] = Layout::horizontal([Constraint::Length(mw), Constraint::Min(10)]).spacing(2).areas(body);
    menu(f, app, left, th);

    let item = app.item();
    let focused = app.focus == Focus::Panel;
    let inner = panel(f, right, item.label(), focused || item == Item::Home, th);
    let inner = inner.inner(Margin::new(2, 1));
    match item {
        Item::Home => home(f, app, inner, th),
        Item::Games => games(f, app, inner, th),
        Item::Apps => apps(f, app, inner, th),
        Item::Terminal => terminal(f, inner, th),
        Item::Network => network(f, app, inner, th),
        Item::Sound => sound(f, app, inner, th),
        Item::Visual => visual(f, app, inner, th),
        Item::System => system(f, app, inner, th),
        Item::Power => power(f, app, inner, th),
    }

    modal(f, app, area, th);
    toast(f, app, area, th);
}

fn topbar(f: &mut Frame, app: &App, area: Rect, th: &Theme) {
    f.render_widget(Clear, area);
    f.render_widget(Block::new().style(bg(mix(th.bg, th.dim, 0.35))), area);
    let s = app.status();
    let mut right = vec![format!("NET {}", s.net.unwrap_or_else(|| "--".into()))];
    right.push(match s.vol {
        Some((_, true)) => "VOL mudo".into(),
        Some((v, false)) => format!("VOL {v}%"),
        None => "VOL --".into(),
    });
    if let Some((b, ch)) = s.bat {
        right.push(format!("BAT {b}%{}", if ch { "+" } else { "" }));
    }
    right.push(Local::now().format("%H:%M").to_string());
    let left = Line::from(vec![
        Span::styled(" CharOS ", inverse(th)),
        Span::styled(format!("  {}", app.item().label()), fg(th.base)),
    ]);
    f.render_widget(Paragraph::new(left), area);
    f.render_widget(
        Paragraph::new(Span::styled(format!("{}  ", right.join("  |  ")), fg(th.bright))).alignment(Alignment::Right),
        area,
    );
}

fn hints(f: &mut Frame, app: &App, area: Rect, th: &Theme) {
    f.render_widget(Clear, area);
    f.render_widget(Block::new().style(bg(mix(th.bg, th.dim, 0.35))), area);
    let h: &str = match (&app.modal, app.focus, app.item()) {
        (Modal::Password { .. }, ..) => "digite a senha   [enter] conectar   [esc] cancelar",
        (Modal::Confirm(_), ..) => "[enter] sim   [esc] não",
        (Modal::Busy(_), ..) => "aguarde...",
        (_, Focus::Menu, Item::Terminal) => "[setas] navegar   [enter] abrir o terminal   [ctrl+q] sair",
        (_, Focus::Menu, _) => "[setas] navegar   [enter] abrir   [1-9] atalho   [ctrl+q] sair",
        (_, Focus::Panel, Item::Apps) => "digite para buscar   [enter] abrir   [esc] voltar",
        (_, Focus::Panel, Item::Network) => "[enter] conectar   [r] procurar   [esc] voltar",
        (_, Focus::Panel, Item::Sound | Item::Visual) => "[setas] escolher   [<][>] ajustar   [enter] aplicar   [esc] voltar",
        _ => "[setas] escolher   [enter] confirmar   [esc] voltar",
    };
    f.render_widget(Paragraph::new(format!(" {h}")).style(fg(th.base)), area);
    f.render_widget(
        Paragraph::new(Span::styled("controle: A abre  B volta ", fg(th.dim))).alignment(Alignment::Right),
        area,
    );
}

fn menu(f: &mut Frame, app: &App, area: Rect, th: &Theme) {
    let rows = MENU.len() as u16;
    let spaced = area.height >= rows * 2 + 1;
    let h = if spaced { rows * 2 + 1 } else { rows + 2 };
    let area = Rect { height: h.min(area.height), ..area };
    let inner = panel(f, area, "MENU", app.focus == Focus::Menu, th);
    let w = inner.width as usize;
    for (i, it) in MENU.iter().enumerate() {
        let y = if spaced { i as u16 * 2 } else { i as u16 };
        let chosen = i == app.menu;
        let label = format!(" {} {} {}", if chosen { ">" } else { " " }, it.glyph(), it.label());
        let style = match (chosen, app.focus) {
            (true, Focus::Menu) => inverse(th),
            (true, Focus::Panel) => fg(th.bright).add_modifier(Modifier::BOLD),
            _ => fg(th.base),
        };
        let n = label.chars().count();
        let line = if n < w { format!("{label}{}", " ".repeat(w - n)) } else { label };
        text(f, inner, y, Span::styled(line, style));
    }
}

const WEEKDAYS: [&str; 7] = ["domingo", "segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado"];
const MONTHS: [&str; 12] = [
    "janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro",
];

fn home(f: &mut Frame, app: &App, area: Rect, th: &Theme) {
    let now = Local::now();
    let logo = font::logo();
    let show_logo = area.height >= 22 && area.width as usize >= logo[0].len() + 2;
    let clock = font::big(&now.format("%H:%M").to_string(), now.second() % 2 == 0);
    let total = if show_logo { 5 + 2 } else { 0 } + 5 + 2 + 1 + 1 + 2 + 3;
    let mut y = area.height.saturating_sub(total) / 2;
    let cx = |w: usize| area.x + area.width.saturating_sub(w as u16) / 2;
    let buf = f.buffer_mut();

    if show_logo {
        // um brilho passa pelo logo da esquerda para a direita
        let lw = logo[0].len();
        let sweep = (app.t * 22.0) % (lw as f64 + 50.0) - 10.0;
        let x0 = cx(lw);
        for (r, row) in logo.iter().enumerate() {
            for (c, ch) in row.chars().enumerate() {
                if ch == ' ' {
                    continue;
                }
                let d = (c as f64 - sweep).abs();
                let col = if d < 3.0 { mix(th.base, th.bright, (1.0 - d / 3.0) as f32) } else { th.base };
                buf.set_string(x0 + c as u16, area.y + y + r as u16, ch.to_string(), fg(col).add_modifier(Modifier::BOLD));
            }
        }
        y += 7;
    }

    let x0 = cx(clock[0].chars().count());
    for (r, row) in clock.iter().enumerate() {
        buf.set_string(x0, area.y + y + r as u16, row, fg(th.bright).add_modifier(Modifier::BOLD));
    }
    y += 7;

    let date = format!(
        "{}, {} de {} de {}",
        WEEKDAYS[now.weekday().num_days_from_sunday() as usize],
        now.day(),
        MONTHS[now.month0() as usize],
        now.year()
    );
    buf.set_string(cx(date.chars().count()), area.y + y, &date, fg(th.base));
    y += 2;
    let hello = match now.hour() {
        5..=11 => "bom dia",
        12..=17 => "boa tarde",
        _ => "boa noite",
    };
    let greet = format!("{hello}, {}.", sys::user());
    buf.set_string(cx(greet.chars().count()), area.y + y, &greet, fg(th.bright));
    y += 2;

    let s = app.status();
    let stats = format!(
        "rede: {}    som: {}{}",
        s.net.unwrap_or_else(|| "desconectado".into()),
        s.vol.map(|(v, m)| if m { "mudo".to_string() } else { format!("{v}%") }).unwrap_or_else(|| "--".into()),
        s.bat.map(|(b, _)| format!("    bateria: {b}%")).unwrap_or_default(),
    );
    buf.set_string(cx(stats.chars().count()), area.y + y, &stats, fg(th.dim));
    y += 2;
    let tip = "vá em JOGOS e aperte [enter] para jogar";
    if y < area.height {
        buf.set_string(cx(tip.len()), area.y + y, tip, fg(th.dim));
    }
}

fn games(f: &mut Frame, app: &App, area: Rect, th: &Theme) {
    let g = app.games.as_deref().unwrap_or(&[]);
    let head = match g.len() {
        0 => "nenhum jogo instalado encontrado na Steam".to_string(),
        1 => "1 jogo na biblioteca da Steam".to_string(),
        n => format!("{n} jogos na biblioteca da Steam"),
    };
    text(f, area, 0, Span::styled(head, fg(th.dim)));
    let mut rows = vec![
        ("Steam  (modo TV)".to_string(), "tela cheia, para controle".to_string()),
        ("Steam  (biblioteca)".to_string(), "janela normal".to_string()),
    ];
    rows.extend(g.iter().map(|e| (e.name.clone(), "jogar".to_string())));
    let la = Rect { y: area.y + 2, height: area.height.saturating_sub(2), ..area };
    list(f, la, &rows, app.sel, app.focus == Focus::Panel, th);
    if g.is_empty() && la.height > GAME_FIXED as u16 + 2 {
        text(f, la, GAME_FIXED as u16 + 1, Span::styled("  instale jogos pela Steam e eles aparecem aqui", fg(th.dim)));
    }
}

fn apps(f: &mut Frame, app: &App, area: Rect, th: &Theme) {
    let active = app.focus == Focus::Panel;
    let cursor = if active && (app.t * 2.0) as i64 % 2 == 0 { "_" } else { " " };
    let line = Line::from(vec![
        Span::styled("buscar: ", fg(th.dim)),
        Span::styled(format!("{}{cursor}", app.filter), fg(th.bright)),
    ]);
    text(f, area, 0, line);
    let found = app.filtered_apps();
    let rows: Vec<(String, String)> =
        found.iter().map(|e| (e.name.clone(), if e.terminal { "terminal".into() } else { String::new() })).collect();
    let la = Rect { y: area.y + 2, height: area.height.saturating_sub(2), ..area };
    if rows.is_empty() {
        text(f, la, 0, Span::styled("  nada encontrado", fg(th.dim)));
    }
    list(f, la, &rows, app.sel, active, th);
}

fn terminal(f: &mut Frame, area: Rect, th: &Theme) {
    let lines = [
        "Um shell de verdade, no mesmo terminal.",
        "",
        "Aperte [enter] para abrir. Digite exit para voltar.",
        "",
        "dicas:",
        "  ujust            comandos do Bazzite",
        "  flatpak search   procurar apps no Flathub",
        "  rpm-ostree status   versão da imagem",
    ];
    for (i, l) in lines.iter().enumerate() {
        text(f, area, i as u16, Span::styled(*l, fg(if i == 0 { th.bright } else { th.base })));
    }
    let prompt = format!("{}@charos:~$ _", sys::user());
    text(f, area, lines.len() as u16 + 2, Span::styled(prompt, fg(th.dim)));
}

fn network(f: &mut Frame, app: &App, area: Rect, th: &Theme) {
    let s = app.status();
    text(
        f,
        area,
        0,
        Span::styled(format!("conexão atual: {}", s.net.unwrap_or_else(|| "nenhuma".into())), fg(th.dim)),
    );
    let mut rows = vec![("[ procurar redes de novo ]".to_string(), String::new())];
    for w in app.wifi.as_deref().unwrap_or(&[]) {
        let name = if w.active { format!("{} *", w.ssid) } else { w.ssid.clone() };
        let right = format!("{} {:>3}%  {}", bar(w.signal as f32 / 100.0, 8), w.signal, if w.secure { "senha " } else { "aberta" });
        rows.push((name, right));
    }
    let la = Rect { y: area.y + 2, height: area.height.saturating_sub(2), ..area };
    list(f, la, &rows, app.sel, app.focus == Focus::Panel, th);
    if rows.len() == 1 && la.height > 2 {
        text(f, la, 2, Span::styled("  nenhuma rede Wi-Fi encontrada", fg(th.dim)));
    }
}

fn sound(f: &mut Frame, app: &App, area: Rect, th: &Theme) {
    let s = app.status();
    let (v, muted) = s.vol.unwrap_or((0, false));
    let w = (area.width as usize).saturating_sub(30).clamp(10, 40);
    let rows = vec![
        ("Volume".to_string(), format!("<  {} {:>3}%  >", bar(v as f32 / 100.0, w), v)),
        ("Mudo".to_string(), if muted { "sim".into() } else { "não".into() }),
    ];
    list(f, area, &rows, app.sel, app.focus == Focus::Panel, th);
    if s.vol.is_none() {
        text(f, area, 3, Span::styled("  saída de áudio não encontrada", fg(th.alert)));
    }
}

fn visual(f: &mut Frame, app: &App, area: Rect, th: &Theme) {
    let mut rows: Vec<(String, String)> = KINDS
        .iter()
        .enumerate()
        .map(|(i, k)| (format!("{} {}", if app.cfg.fx == i { "(x)" } else { "( )" }, k.name()), String::new()))
        .collect();
    rows.push(("Tema".into(), format!("<  {}  >", THEMES[app.cfg.theme % THEMES.len()].name)));
    rows.push(("Brilho do fundo".into(), format!("<  {} {:>3}%  >", bar(app.cfg.dim, 10), (app.cfg.dim * 100.0).round())));
    text(f, area, 0, Span::styled("efeito de fundo", fg(th.dim)));
    let la = Rect { y: area.y + 2, height: area.height.saturating_sub(2), ..area };
    list(f, la, &rows, app.sel, app.focus == Focus::Panel, th);
    // amostra das cores do tema
    let y = 2 + rows.len() as u16 + 1;
    if y + 1 < area.height {
        let sw = Line::from(
            [th.dim, th.base, th.bright, th.alert]
                .iter()
                .map(|c| Span::styled("######  ", fg(*c)))
                .collect::<Vec<_>>(),
        );
        text(f, area, y, Span::raw(""));
        text(f, area, y + 1, sw);
    }
}

fn system(f: &mut Frame, app: &App, area: Rect, th: &Theme) {
    let info = app.info.as_deref().unwrap_or(&[]);
    let kw = info.iter().map(|(k, _)| k.chars().count()).max().unwrap_or(0) + 2;
    for (i, (k, v)) in info.iter().enumerate() {
        let pad = " ".repeat(kw - k.chars().count());
        text(
            f,
            area,
            i as u16,
            Line::from(vec![Span::styled(format!("{k}{pad}"), fg(th.dim)), Span::styled(v.clone(), fg(th.bright))]),
        );
    }
    let y = info.len() as u16 + 1;
    let rows: Vec<(String, String)> = SYSTEM_ACTIONS.iter().map(|(l, r)| (l.to_string(), r.to_string())).collect();
    let la = Rect { y: area.y + y, height: area.height.saturating_sub(y), ..area };
    list(f, la, &rows, app.sel, app.focus == Focus::Panel, th);
}

fn power(f: &mut Frame, app: &App, area: Rect, th: &Theme) {
    let rows: Vec<(String, String)> = POWER.iter().map(|p| (p.label().to_string(), p.hint().to_string())).collect();
    list(f, area, &rows, app.sel, app.focus == Focus::Panel, th);
}

fn modal(f: &mut Frame, app: &App, area: Rect, th: &Theme) {
    match &app.modal {
        Modal::None => {}
        Modal::Password { ssid, buf } => {
            let r = centered(area, 56, 9);
            let inner = panel(f, r, "SENHA DO WI-FI", true, th).inner(Margin::new(2, 1));
            let cursor = if (app.t * 2.0) as i64 % 2 == 0 { "_" } else { " " };
            text(f, inner, 0, Line::from(vec![Span::styled("rede:  ", fg(th.dim)), Span::styled(ssid.clone(), fg(th.bright))]));
            text(
                f,
                inner,
                2,
                Line::from(vec![
                    Span::styled("senha: ", fg(th.dim)),
                    Span::styled(format!("{}{cursor}", "*".repeat(buf.chars().count())), fg(th.bright)),
                ]),
            );
            text(f, inner, 4, Span::styled("vazio = usar a senha já salva", fg(th.dim)));
        }
        Modal::Confirm(p) => {
            let r = centered(area, 44, 7);
            let inner = panel(f, r, "CONFIRMAR", true, th).inner(Margin::new(2, 1));
            text(f, inner, 0, Span::styled(p.question(), fg(th.bright)));
            text(f, inner, 2, Span::styled("[enter] sim      [esc] não", fg(th.base)));
        }
        Modal::Busy(m) => {
            let spin = ['|', '/', '-', '\\'][(app.t * 10.0) as usize % 4];
            let w = (m.chars().count() as u16 + 12).max(30);
            let r = centered(area, w, 5);
            let inner = panel(f, r, "AGUARDE", true, th).inner(Margin::new(2, 1));
            text(f, inner, 0, Span::styled(format!("{spin}  {m}..."), fg(th.bright)));
        }
    }
}

fn toast(f: &mut Frame, app: &App, area: Rect, th: &Theme) {
    let Some((m, _)) = &app.toast else { return };
    let w = (m.chars().count() as u16 + 6).min(area.width.saturating_sub(4));
    let r = Rect {
        x: area.x + area.width.saturating_sub(w + 3),
        y: area.y + area.height.saturating_sub(5),
        width: w,
        height: 3,
    };
    let inner = panel(f, r, "", true, th).inner(Margin::new(2, 0));
    text(f, inner, 0, Span::styled(m.clone(), fg(th.bright)));
}

fn boot(f: &mut Frame, area: Rect, bt: f64, th: &Theme) {
    let logo = font::logo();
    let lw = logo[0].len() as u16;
    let steps = [
        "lendo o mapa de caracteres",
        "acordando a rede",
        "ligando o som",
        "procurando controles",
        "abrindo a biblioteca de jogos",
        "desenhando a interface",
    ];
    let total = 5 + 3 + 1 + 2 + steps.len() as u16;
    let x0 = area.x + area.width.saturating_sub(lw) / 2;
    let y0 = area.y + area.height.saturating_sub(total) / 2;
    let box_ = Rect {
        x: x0.saturating_sub(4),
        y: y0.saturating_sub(2),
        width: (lw + 8).min(area.width),
        height: (total + 4).min(area.height),
    };
    f.render_widget(Clear, box_);
    f.render_widget(Block::new().style(bg(th.bg)), box_);
    let buf = f.buffer_mut();

    // o logo se "decodifica": cada letra embaralha até a sua hora de aparecer
    for (r, row) in logo.iter().enumerate() {
        for (c, ch) in row.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let reveal = 0.15 + (hash(r as u32, c as u32, 1) % 1000) as f64 / 1000.0 * 1.3;
            let (g, st) = if bt < reveal {
                let g = GLYPHS[hash(r as u32, c as u32, (bt * 18.0) as u32) as usize % GLYPHS.len()] as char;
                (g, fg(th.dim))
            } else if bt < reveal + 0.12 {
                (ch, fg(th.bright).add_modifier(Modifier::BOLD))
            } else {
                (ch, fg(th.base).add_modifier(Modifier::BOLD))
            };
            buf.set_string(x0 + c as u16, y0 + r as u16, g.to_string(), st);
        }
    }

    let sub = "o sistema feito de caracteres";
    buf.set_string(area.x + area.width.saturating_sub(sub.len() as u16) / 2, y0 + 6, sub, fg(th.dim));

    let p = (bt / BOOT_LEN).clamp(0.0, 1.0) as f32;
    let pb = format!("{} {:>3}%", bar(p, lw as usize - 7), (p * 100.0) as u32);
    buf.set_string(x0, y0 + 8, &pb, fg(th.base));

    for (i, s) in steps.iter().enumerate() {
        let at = 0.45 + i as f64 * 0.38;
        if bt < at {
            break;
        }
        let done = bt >= at + 0.38;
        let mark = if done { "ok" } else { ["|", "/", "-", "\\"][(bt * 12.0) as usize % 4] };
        let line = format!("> {s:<34}[{mark:^4}]");
        buf.set_string(x0, y0 + 10 + i as u16, &line, fg(if done { th.dim } else { th.bright }));
    }
}
