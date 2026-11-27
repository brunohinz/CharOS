//! charsh: o shell do CharOS. Roda em tela cheia num terminal e é a interface inteira do sistema.

mod app;
mod config;
mod font;
mod fx;
mod input;
mod sys;
mod theme;
mod ui;

use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use ratatui::crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode};
use ratatui::crossterm::{cursor, execute};
use ratatui::style::Color;
use ratatui::{DefaultTerminal, Terminal};
use std::io::{self, Write};
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const HELP: &str = "charsh: a interface do CharOS

uso: charsh [opções]
  --demo        dados de exemplo (padrão fora do Linux)
  --no-boot     pula a animação de abertura
  --snapshot <seção> <LxA> <arquivo.html>
                desenha um quadro e salva como HTML (para pré-visualizar)
                seções: boot inicio jogos apps terminal rede som visual sistema energia
";

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{HELP}");
        return Ok(());
    }
    let demo = args.iter().any(|a| a == "--demo") || !cfg!(target_os = "linux");
    sys::DEMO.store(demo, Ordering::Relaxed);
    theme::detect();

    if let Some(i) = args.iter().position(|a| a == "--snapshot") {
        return snapshot(&args[i + 1..]);
    }

    let mut app = app::App::new(demo);
    if args.iter().any(|a| a == "--no-boot") {
        app.boot = None;
    }
    let (tx, rx) = mpsc::channel();
    input::spawn_gamepad(tx);

    let mut terminal = ratatui::init();
    let r = run(&mut terminal, &mut app, &rx);
    ratatui::restore();
    r
}

fn run(term: &mut DefaultTerminal, app: &mut app::App, pad: &mpsc::Receiver<input::Action>) -> io::Result<()> {
    let frame = Duration::from_millis(33);
    loop {
        let start = Instant::now();
        term.draw(|f| ui::draw(f, app))?;
        loop {
            let left = frame.saturating_sub(start.elapsed());
            if left.is_zero() || !event::poll(left)? {
                break;
            }
            if let Event::Key(k) = event::read()? {
                if k.kind != KeyEventKind::Release {
                    if let Some(a) = input::from_key(k) {
                        app.on_action(a);
                    }
                }
            }
        }
        while let Ok(a) = pad.try_recv() {
            app.on_action(a);
        }
        app.tick();
        if let Some(app::Request::Run { cmd, pause }) = app.request.take() {
            suspend(term, &cmd, pause)?;
            while pad.try_recv().is_ok() {} // descarta o que foi apertado enquanto estava fora
            app.resumed();
        }
        if app.quit {
            return Ok(());
        }
    }
}

/// Sai da tela da interface, roda um comando no terminal e volta.
fn suspend(term: &mut DefaultTerminal, cmd: &str, pause: bool) -> io::Result<()> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen, cursor::Show)?;
    let script = if pause {
        format!("{cmd}\nprintf '\\n[CharOS] aperte enter para voltar '; read _")
    } else {
        cmd.to_string()
    };
    let _ = std::process::Command::new("sh").arg("-c").arg(&script).status();
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen, cursor::Hide)?;
    term.clear()
}

fn hex(c: Color, fallback: &str) -> String {
    match c {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => fallback.to_string(),
    }
}

/// Desenha um quadro sem terminal e salva como HTML colorido.
fn snapshot(a: &[String]) -> io::Result<()> {
    theme::TRUECOLOR.store(true, Ordering::Relaxed);
    let section = a.first().map(String::as_str).unwrap_or("inicio");
    let (w, h) = a
        .get(1)
        .and_then(|s| s.split_once('x'))
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .unwrap_or((160u16, 45u16));
    let out = a.get(2).cloned().unwrap_or_else(|| "charos.html".into());

    let mut app = app::App::new(true);
    app.boot = None;
    if section == "boot" {
        app.boot = Some(1.5);
    } else if !app.select(section) {
        eprintln!("seção desconhecida: {section}");
        std::process::exit(2);
    } else if section != "inicio" && section != "terminal" {
        app.focus = app::Focus::Panel;
        app.sel = 1;
    }
    app.fx.ensure(w, h);
    for _ in 0..90 {
        app.t += 1.0 / 30.0;
        app.fx.step(1.0 / 30.0);
    }

    let mut term = Terminal::new(TestBackend::new(w, h))?;
    term.draw(|f| ui::draw(f, &mut app))?;
    let buf = term.backend().buffer().clone();

    let mut html = String::from(
        "<!doctype html><meta charset=utf-8><title>CharOS</title><style>body{margin:0;background:#000}\
         pre{margin:0;font:15px/1.15 'JetBrains Mono',Menlo,monospace;display:inline-block}</style><pre>",
    );
    for y in 0..h {
        let mut x = 0;
        while x < w {
            let c = &buf[(x, y)];
            let (fgc, bgc) = (hex(c.fg, "#40ff80"), hex(c.bg, "#000000"));
            let bold = c.modifier.contains(ratatui::style::Modifier::BOLD);
            let mut s = String::new();
            while x < w {
                let d = &buf[(x, y)];
                if hex(d.fg, "#40ff80") != fgc || hex(d.bg, "#000000") != bgc {
                    break;
                }
                s.push_str(d.symbol());
                x += 1;
            }
            let s = s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
            let weight = if bold { ";font-weight:700" } else { "" };
            html.push_str(&format!("<span style=\"color:{fgc};background:{bgc}{weight}\">{s}</span>"));
        }
        html.push('\n');
    }
    html.push_str("</pre>");
    std::fs::write(&out, html)?;

    let mut so = io::stdout().lock();
    for y in 0..h {
        let line: String = (0..w).map(|x| buf[(x, y)].symbol().to_string()).collect();
        writeln!(so, "{}", line.trim_end())?;
    }
    Ok(())
}
