//! Teclado e controle viram as mesmas ações.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::sync::mpsc::Sender;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Back,
    PageUp,
    PageDown,
    Backspace,
    Char(char),
    Quit,
}

pub fn from_key(k: KeyEvent) -> Option<Action> {
    use Action::*;
    if k.modifiers.contains(KeyModifiers::CONTROL) {
        return match k.code {
            KeyCode::Char('q') | KeyCode::Char('c') => Some(Quit),
            _ => None,
        };
    }
    Some(match k.code {
        KeyCode::Up => Up,
        KeyCode::Down => Down,
        KeyCode::Left => Left,
        KeyCode::Right => Right,
        KeyCode::Enter => Enter,
        KeyCode::Esc => Back,
        KeyCode::PageUp | KeyCode::Home => PageUp,
        KeyCode::PageDown | KeyCode::End => PageDown,
        KeyCode::Backspace => Backspace,
        KeyCode::Tab => Down,
        KeyCode::BackTab => Up,
        KeyCode::Char(c) => Char(c),
        _ => return None,
    })
}

/// Lê o controle numa thread própria. Direcional e analógico esquerdo navegam,
/// A confirma, B volta, LB/RB pulam páginas. Segurar repete o movimento.
#[cfg(feature = "gamepad")]
pub fn spawn_gamepad(tx: Sender<Action>) {
    use gilrs::{Axis, Button, EventType, Gilrs};
    use std::time::{Duration, Instant};

    std::thread::spawn(move || {
        let Ok(mut g) = Gilrs::new() else { return };
        let mut held: Option<(Action, Instant)> = None;
        let mut stick = (0i8, 0i8);
        let first = Duration::from_millis(380);
        let again = Duration::from_millis(85);
        loop {
            while let Some(gilrs::Event { event, .. }) = g.next_event() {
                let press = |a: Action, repeat: bool, held: &mut Option<(Action, Instant)>| {
                    if tx.send(a).is_err() {
                        return false;
                    }
                    if repeat {
                        *held = Some((a, Instant::now() + first));
                    }
                    true
                };
                let ok = match event {
                    EventType::ButtonPressed(b, _) => match b {
                        Button::DPadUp => press(Action::Up, true, &mut held),
                        Button::DPadDown => press(Action::Down, true, &mut held),
                        Button::DPadLeft => press(Action::Left, true, &mut held),
                        Button::DPadRight => press(Action::Right, true, &mut held),
                        Button::South | Button::Start => press(Action::Enter, false, &mut held),
                        Button::East | Button::Select => press(Action::Back, false, &mut held),
                        Button::LeftTrigger => press(Action::PageUp, false, &mut held),
                        Button::RightTrigger => press(Action::PageDown, false, &mut held),
                        _ => true,
                    },
                    EventType::ButtonReleased(..) => {
                        held = None;
                        true
                    }
                    EventType::AxisChanged(axis, v, _) => {
                        let dir = if v > 0.6 { 1 } else if v < -0.6 { -1 } else if v.abs() < 0.3 { 0 } else { 99 };
                        let (slot, plus, minus) = match axis {
                            Axis::LeftStickX => (&mut stick.0, Action::Right, Action::Left),
                            Axis::LeftStickY => (&mut stick.1, Action::Up, Action::Down),
                            _ => continue,
                        };
                        if dir == 99 || dir == *slot {
                            true
                        } else {
                            *slot = dir;
                            match dir {
                                1 => press(plus, true, &mut held),
                                -1 => press(minus, true, &mut held),
                                _ => {
                                    held = None;
                                    true
                                }
                            }
                        }
                    }
                    _ => true,
                };
                if !ok {
                    return;
                }
            }
            if let Some((a, at)) = held {
                if Instant::now() >= at {
                    if tx.send(a).is_err() {
                        return;
                    }
                    held = Some((a, at + again));
                }
            }
            std::thread::sleep(Duration::from_millis(12));
        }
    });
}

#[cfg(not(feature = "gamepad"))]
pub fn spawn_gamepad(_tx: Sender<Action>) {}
