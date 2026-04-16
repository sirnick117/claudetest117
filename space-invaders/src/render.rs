use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Clear, Paragraph},
};
use crate::game::{Game, InvaderKind, FIELD_WIDTH, FIELD_HEIGHT};

// ── Sprite definitions ───────────────────────────────────────────────────────
fn invader_sprite(kind: InvaderKind, frame: u8) -> &'static str {
    match (kind, frame) {
        (InvaderKind::Top, 0)    => "/^\\",
        (InvaderKind::Top, _)    => "\\^/",
        (InvaderKind::Middle, 0) => "oWo",
        (InvaderKind::Middle, _) => "OWO",
        (InvaderKind::Bottom, 0) => "m^m",
        (InvaderKind::Bottom, _) => "M^M",
    }
}

fn invader_color(kind: InvaderKind) -> Color {
    match kind {
        InvaderKind::Top    => Color::Magenta,
        InvaderKind::Middle => Color::Cyan,
        InvaderKind::Bottom => Color::Green,
    }
}

fn shield_char(hp: u8) -> char {
    match hp {
        3 => '#',
        2 => '+',
        1 => '.',
        _ => ' ',
    }
}

fn shield_color(hp: u8) -> Color {
    match hp {
        3 => Color::Green,
        2 => Color::Yellow,
        1 => Color::Red,
        _ => Color::Black,
    }
}

// ── Main draw entry point ────────────────────────────────────────────────────
pub fn draw(frame: &mut Frame, game: &Game) {
    let size = frame.area();

    // Outer layout: HUD top, game field, HUD bottom
    let vchunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // score bar
            Constraint::Min(0),    // game field
            Constraint::Length(1), // controls bar
        ])
        .split(size);

    draw_score_bar(frame, game, vchunks[0]);
    draw_field(frame, game, vchunks[1]);
    draw_controls_bar(frame, vchunks[2]);

    // Overlay on game over / victory
    if game.is_game_over() {
        draw_overlay(frame, "GAME OVER", "Score: ", game.score, "[R] Restart  [Q] Quit", Color::Red, size);
    } else if game.is_victory() {
        draw_overlay(frame, "YOU WIN!", "Score: ", game.score, "[R] Next / Restart  [Q] Quit", Color::Yellow, size);
    }
}

// ── Score bar ────────────────────────────────────────────────────────────────
fn draw_score_bar(frame: &mut Frame, game: &Game, area: Rect) {
    let lives_str: String = "♥ ".repeat(game.lives as usize);
    let text = Line::from(vec![
        Span::styled(" SPACE INVADERS ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        Span::raw("  "),
        Span::styled(format!("SCORE: {:>6}", game.score), Style::default().fg(Color::White)),
        Span::raw("  "),
        Span::styled(format!("HI: {:>6}", game.high_score), Style::default().fg(Color::Yellow)),
        Span::raw("  "),
        Span::styled(format!("LEVEL: {}", game.level), Style::default().fg(Color::Green)),
        Span::raw("  "),
        Span::styled(lives_str, Style::default().fg(Color::Red)),
    ]);
    let para = Paragraph::new(text).style(Style::default().bg(Color::DarkGray));
    frame.render_widget(para, area);
}

// ── Controls bar ─────────────────────────────────────────────────────────────
fn draw_controls_bar(frame: &mut Frame, area: Rect) {
    let text = Line::from(vec![
        Span::styled(" ← → / A D", Style::default().fg(Color::Cyan)),
        Span::raw(" Move  "),
        Span::styled("SPACE", Style::default().fg(Color::Cyan)),
        Span::raw(" Fire  "),
        Span::styled("Q", Style::default().fg(Color::Cyan)),
        Span::raw(" Quit"),
    ]);
    let para = Paragraph::new(text)
        .alignment(Alignment::Center)
        .style(Style::default().bg(Color::DarkGray));
    frame.render_widget(para, area);
}

// ── Game field ────────────────────────────────────────────────────────────────
fn draw_field(frame: &mut Frame, game: &Game, area: Rect) {
    // Centered sub-rect that respects the logical field aspect ratio
    let field_w = FIELD_WIDTH as u16;
    let field_h = FIELD_HEIGHT as u16;

    // Calculate the actual rect to use (clamped to available space)
    let x = area.x + area.width.saturating_sub(field_w + 2) / 2;
    let y = area.y;
    let w = (field_w + 2).min(area.width);
    let h = (field_h + 2).min(area.height);
    let field_rect = Rect { x, y, width: w, height: h };

    // Draw the border block
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));
    frame.render_widget(block, field_rect);

    // Inner area where we place game objects
    let inner = Rect {
        x: field_rect.x + 1,
        y: field_rect.y + 1,
        width: field_rect.width.saturating_sub(2),
        height: field_rect.height.saturating_sub(2),
    };

    // Build a 2D text buffer
    let cols = inner.width as usize;
    let rows = inner.height as usize;

    // We use a styled character grid
    let mut grid: Vec<Vec<(char, Style)>> = vec![
        vec![(' ', Style::default()); cols];
        rows
    ];

    let scale_x = |gx: i32| -> usize {
        ((gx as f32 / FIELD_WIDTH as f32) * cols as f32) as usize
    };
    let scale_y = |gy: i32| -> usize {
        ((gy as f32 / FIELD_HEIGHT as f32) * rows as f32) as usize
    };

    // Helper to set a cell safely
    let mut set = |r: usize, c: usize, ch: char, style: Style| {
        if r < rows && c < cols {
            grid[r][c] = (ch, style);
        }
    };

    // Draw UFO
    if game.ufo.active {
        let ux = scale_x(game.ufo.x);
        let uy = scale_y(1);
        let ufo = "<###>";
        let style = Style::default().fg(Color::Red).add_modifier(Modifier::BOLD);
        for (i, ch) in ufo.chars().enumerate() {
            set(uy, ux.saturating_add(i), ch, style);
        }
    }

    // Draw invaders
    for inv in game.invaders.iter().filter(|i| i.alive) {
        let ix = scale_x(inv.x);
        let iy = scale_y(inv.y);
        let sprite = invader_sprite(inv.kind, inv.frame);
        let color = invader_color(inv.kind);
        let style = Style::default().fg(color).add_modifier(Modifier::BOLD);
        for (k, ch) in sprite.chars().enumerate() {
            let col = ix.saturating_add(k);
            if col > 0 { set(iy, col - 1, ch, style); }
        }
    }

    // Draw shields
    for shield in &game.shields {
        for row in 0..3usize {
            for col in 0..6usize {
                let hp = shield.cells[row][col].hp;
                if hp > 0 {
                    let sx = scale_x(shield.x + col as i32);
                    let sy = scale_y(shield.y + row as i32);
                    let style = Style::default().fg(shield_color(hp));
                    set(sy, sx, shield_char(hp), style);
                }
            }
        }
    }

    // Draw player bullets
    for b in game.bullets.iter().filter(|b| b.active) {
        let bx = scale_x(b.x);
        let by = scale_y(b.y);
        set(by, bx, '|', Style::default().fg(Color::White).add_modifier(Modifier::BOLD));
    }

    // Draw enemy bombs
    for b in game.bombs.iter().filter(|b| b.active) {
        let bx = scale_x(b.x);
        let by = scale_y(b.y);
        set(by, bx, '¡', Style::default().fg(Color::Yellow));
    }

    // Draw player (or explosion)
    let px = scale_x(game.player_x);
    let py = scale_y(crate::game::FIELD_HEIGHT - 3);
    if game.explosion_timer > 0 {
        // Exploding animation
        let style = Style::default().fg(Color::Red).add_modifier(Modifier::BOLD);
        set(py, px.saturating_sub(1), '<', style);
        set(py, px, '*', style);
        set(py, px.saturating_add(1), '>', style);
    } else {
        let style = Style::default().fg(Color::White).add_modifier(Modifier::BOLD);
        set(py, px.saturating_sub(1), '<', style);
        set(py, px, 'A', style);
        set(py, px.saturating_add(1), '>', style);
        // Gun barrel
        if py > 0 {
            set(py - 1, px, '^', style);
        }
    }

    // Draw ground line
    if rows > 0 {
        let ground_y = rows - 1;
        for c in 0..cols {
            set(ground_y, c, '─', Style::default().fg(Color::DarkGray));
        }
    }

    // Render the grid as paragraph lines
    let lines: Vec<Line> = grid
        .into_iter()
        .map(|row| {
            let spans: Vec<Span> = row.into_iter().map(|(ch, style)| Span::styled(ch.to_string(), style)).collect();
            Line::from(spans)
        })
        .collect();

    let para = Paragraph::new(Text::from(lines));
    frame.render_widget(para, inner);
}

// ── Overlay popup ─────────────────────────────────────────────────────────────
fn draw_overlay(frame: &mut Frame, title: &str, label: &str, score: u32, hint: &str, color: Color, area: Rect) {
    let popup_w = 40u16.min(area.width);
    let popup_h = 7u16.min(area.height);
    let popup_x = area.x + (area.width.saturating_sub(popup_w)) / 2;
    let popup_y = area.y + (area.height.saturating_sub(popup_h)) / 2;
    let popup_rect = Rect { x: popup_x, y: popup_y, width: popup_w, height: popup_h };

    frame.render_widget(Clear, popup_rect);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(color))
        .style(Style::default().bg(Color::Black));

    let text = Text::from(vec![
        Line::from(Span::styled(title, Style::default().fg(color).add_modifier(Modifier::BOLD))),
        Line::from(""),
        Line::from(Span::styled(format!("{label}{score}"), Style::default().fg(Color::White))),
        Line::from(""),
        Line::from(Span::styled(hint, Style::default().fg(Color::Gray))),
    ]);

    let para = Paragraph::new(text)
        .block(block)
        .alignment(Alignment::Center);
    frame.render_widget(para, popup_rect);
}
