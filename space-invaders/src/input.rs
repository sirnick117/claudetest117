use std::io;
use crossterm::event::{self, Event, KeyCode, KeyModifiers};

pub enum Action {
    MoveLeft,
    MoveRight,
    Shoot,
    Quit,
    Restart,
}

pub fn handle_input() -> io::Result<Option<Action>> {
    if let Event::Key(key) = event::read()? {
        let action = match key.code {
            KeyCode::Left | KeyCode::Char('a') | KeyCode::Char('A') => Some(Action::MoveLeft),
            KeyCode::Right | KeyCode::Char('d') | KeyCode::Char('D') => Some(Action::MoveRight),
            KeyCode::Char(' ') => Some(Action::Shoot),
            KeyCode::Char('r') | KeyCode::Char('R') => Some(Action::Restart),
            KeyCode::Char('q') | KeyCode::Char('Q') => Some(Action::Quit),
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => Some(Action::Quit),
            KeyCode::Esc => Some(Action::Quit),
            _ => None,
        };
        return Ok(action);
    }
    Ok(None)
}
