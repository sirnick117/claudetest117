use rand::Rng;

// ── Dimensions ─────────────────────────────────────────────────────────────
pub const FIELD_WIDTH: i32 = 80;
pub const FIELD_HEIGHT: i32 = 40;

// Invader grid
const INVADER_COLS: usize = 11;
const INVADER_ROWS: usize = 5;
const INVADER_H_SPACING: i32 = 6;
const INVADER_V_SPACING: i32 = 3;
const INVADER_START_X: i32 = 4;
const INVADER_START_Y: i32 = 3;

// Speed: ticks between invader moves
const BASE_INVADER_SPEED: u32 = 20;
const MIN_INVADER_SPEED: u32 = 4;

// Shields
const SHIELD_COUNT: usize = 4;
const SHIELD_WIDTH: usize = 6;
const SHIELD_HEIGHT: usize = 3;
const SHIELD_Y: i32 = FIELD_HEIGHT - 8;

// Player
const PLAYER_Y: i32 = FIELD_HEIGHT - 3;
const PLAYER_SPEED: i32 = 2;
const PLAYER_BULLET_SPEED: i32 = 2;
const ENEMY_BOMB_SPEED: i32 = 1;
const MAX_PLAYER_BULLETS: usize = 2;
const BOMB_CHANCE_PER_TICK: f64 = 0.03; // per living invader per tick

// ── Types ───────────────────────────────────────────────────────────────────
#[derive(Clone)]
pub struct Invader {
    pub x: i32,
    pub y: i32,
    pub alive: bool,
    pub kind: InvaderKind, // affects sprite & score
    pub frame: u8,         // animation frame (0 or 1)
}

#[derive(Clone, Copy, PartialEq)]
pub enum InvaderKind {
    Top,    // 30 pts
    Middle, // 20 pts
    Bottom, // 10 pts
}

impl InvaderKind {
    pub fn score(&self) -> u32 {
        match self {
            InvaderKind::Top => 30,
            InvaderKind::Middle => 20,
            InvaderKind::Bottom => 10,
        }
    }
}

#[derive(Clone)]
pub struct Bullet {
    pub x: i32,
    pub y: i32,
    pub active: bool,
}

#[derive(Clone)]
pub struct Bomb {
    pub x: i32,
    pub y: i32,
    pub active: bool,
}

/// A shield block – each cell can take 3 hits before being destroyed.
#[derive(Clone, Copy)]
pub struct ShieldCell {
    pub hp: u8, // 3 = full, 0 = gone
}

pub struct Shield {
    pub x: i32, // top-left col
    pub y: i32, // top-left row
    pub cells: [[ShieldCell; SHIELD_WIDTH]; SHIELD_HEIGHT],
}

pub struct UFO {
    pub x: i32,
    pub active: bool,
    pub direction: i32, // 1 = right, -1 = left
}

#[derive(PartialEq, Clone, Copy)]
pub enum GameState {
    Playing,
    GameOver,
    Victory,
}

pub struct Game {
    pub state: GameState,
    pub score: u32,
    pub high_score: u32,
    pub lives: u8,
    pub level: u32,
    pub player_x: i32,
    pub invaders: Vec<Invader>,
    pub invader_dir: i32,         // 1 = right, -1 = left
    pub invader_move_timer: u32,
    pub invader_drop_pending: bool,
    pub bullets: Vec<Bullet>,
    pub bombs: Vec<Bomb>,
    pub shields: Vec<Shield>,
    pub ufo: UFO,
    pub ufo_timer: u32,
    pub tick: u64,
    pub explosion_timer: u32,     // flash effect when player dies
    pub invader_anim_frame: u8,
}

// ── Construction ────────────────────────────────────────────────────────────
impl Game {
    pub fn new() -> Self {
        Self::new_level(1, 0, 0, 3)
    }

    fn new_level(level: u32, score: u32, high_score: u32, lives: u8) -> Self {
        let invaders = build_invaders();
        let shields = build_shields();
        let _speed = BASE_INVADER_SPEED.saturating_sub((level - 1) * 3).max(MIN_INVADER_SPEED);

        Game {
            state: GameState::Playing,
            score,
            high_score,
            lives,
            level,
            player_x: FIELD_WIDTH / 2,
            invaders,
            invader_dir: 1,
            invader_move_timer: 0,
            invader_drop_pending: false,
            bullets: Vec::new(),
            bombs: Vec::new(),
            shields,
            ufo: UFO { x: -10, active: false, direction: 1 },
            ufo_timer: 0,
            tick: 0,
            explosion_timer: 0,
            invader_anim_frame: 0,
        }
    }

    // ── Public queries ───────────────────────────────────────────────────────
    pub fn is_game_over(&self) -> bool { self.state == GameState::GameOver }
    pub fn is_victory(&self) -> bool { self.state == GameState::Victory }

    // ── Player movement ──────────────────────────────────────────────────────
    pub fn move_player_left(&mut self) {
        if self.state != GameState::Playing { return; }
        self.player_x = (self.player_x - PLAYER_SPEED).max(1);
    }

    pub fn move_player_right(&mut self) {
        if self.state != GameState::Playing { return; }
        self.player_x = (self.player_x + PLAYER_SPEED).min(FIELD_WIDTH - 2);
    }

    pub fn player_shoot(&mut self) {
        if self.state != GameState::Playing { return; }
        let active = self.bullets.iter().filter(|b| b.active).count();
        if active < MAX_PLAYER_BULLETS {
            self.bullets.push(Bullet { x: self.player_x, y: PLAYER_Y - 1, active: true });
        }
    }

    // ── Main tick ────────────────────────────────────────────────────────────
    pub fn tick(&mut self) {
        if self.state != GameState::Playing { return; }
        self.tick += 1;

        if self.explosion_timer > 0 {
            self.explosion_timer -= 1;
            return; // freeze game briefly after player hit
        }

        self.move_bullets();
        self.move_bombs();
        self.move_invaders();
        self.maybe_drop_bomb();
        self.tick_ufo();
        self.check_collisions();
        self.check_win_lose();
    }

    // ── Bullet movement ──────────────────────────────────────────────────────
    fn move_bullets(&mut self) {
        for b in &mut self.bullets {
            if b.active {
                b.y -= PLAYER_BULLET_SPEED;
                if b.y < 0 { b.active = false; }
            }
        }
        self.bullets.retain(|b| b.active);
    }

    fn move_bombs(&mut self) {
        for b in &mut self.bombs {
            if b.active {
                b.y += ENEMY_BOMB_SPEED;
                if b.y >= FIELD_HEIGHT { b.active = false; }
            }
        }
        self.bombs.retain(|b| b.active);
    }

    // ── Invader movement ─────────────────────────────────────────────────────
    fn move_invaders(&mut self) {
        let living = self.invaders.iter().filter(|i| i.alive).count();
        // Speed scales with fewer invaders remaining
        let speed = (BASE_INVADER_SPEED as usize * living / (INVADER_COLS * INVADER_ROWS))
            .max(MIN_INVADER_SPEED as usize) as u32;
        let speed = speed.max(MIN_INVADER_SPEED);

        self.invader_move_timer += 1;
        if self.invader_move_timer < speed { return; }
        self.invader_move_timer = 0;

        // Animate
        self.invader_anim_frame ^= 1;
        for inv in &mut self.invaders { inv.frame = self.invader_anim_frame; }

        if self.invader_drop_pending {
            for inv in self.invaders.iter_mut().filter(|i| i.alive) {
                inv.y += 1;
            }
            self.invader_drop_pending = false;
        } else {
            // Move horizontal
            for inv in self.invaders.iter_mut().filter(|i| i.alive) {
                inv.x += self.invader_dir;
            }

            // Check wall
            let hit_right = self.invaders.iter().filter(|i| i.alive).any(|i| i.x >= FIELD_WIDTH - 2);
            let hit_left  = self.invaders.iter().filter(|i| i.alive).any(|i| i.x <= 1);

            if hit_right || hit_left {
                self.invader_dir = -self.invader_dir;
                self.invader_drop_pending = true;
            }
        }
    }

    // ── Enemy bombs ──────────────────────────────────────────────────────────
    fn maybe_drop_bomb(&mut self) {
        let mut rng = rand::thread_rng();
        let living: Vec<(i32, i32)> = self.invaders.iter()
            .filter(|i| i.alive)
            .map(|i| (i.x, i.y))
            .collect();

        for (x, y) in living {
            if rng.gen::<f64>() < BOMB_CHANCE_PER_TICK / (self.invaders.iter().filter(|i| i.alive).count() as f64).max(1.0) {
                self.bombs.push(Bomb { x, y: y + 1, active: true });
                break; // one bomb per tick max
            }
        }
    }

    // ── UFO ──────────────────────────────────────────────────────────────────
    fn tick_ufo(&mut self) {
        if self.ufo.active {
            self.ufo.x += self.ufo.direction;
            if self.ufo.x > FIELD_WIDTH || self.ufo.x < -4 {
                self.ufo.active = false;
            }
        } else {
            self.ufo_timer += 1;
            if self.ufo_timer >= 600 {
                self.ufo_timer = 0;
                let mut rng = rand::thread_rng();
                self.ufo.direction = if rng.gen_bool(0.5) { 1 } else { -1 };
                self.ufo.x = if self.ufo.direction == 1 { -4 } else { FIELD_WIDTH + 4 };
                self.ufo.active = true;
            }
        }
    }

    // ── Collision detection ──────────────────────────────────────────────────
    fn check_collisions(&mut self) {
        // Player bullets vs invaders
        for bullet in self.bullets.iter_mut().filter(|b| b.active) {
            for inv in self.invaders.iter_mut().filter(|i| i.alive) {
                if bullet.x == inv.x && bullet.y == inv.y {
                    bullet.active = false;
                    inv.alive = false;
                    self.score += inv.kind.score();
                    if self.score > self.high_score { self.high_score = self.score; }
                }
            }
        }

        // Player bullets vs UFO
        if self.ufo.active {
            for bullet in self.bullets.iter_mut().filter(|b| b.active) {
                if bullet.y == 1 && (bullet.x - self.ufo.x).abs() <= 2 {
                    bullet.active = false;
                    self.ufo.active = false;
                    let bonus = [50u32, 100, 150, 300][rand::thread_rng().gen_range(0..4)];
                    self.score += bonus;
                    if self.score > self.high_score { self.high_score = self.score; }
                }
            }
        }

        // Player bullets vs shields
        'bullet_shield: for bullet in self.bullets.iter_mut().filter(|b| b.active) {
            for shield in &mut self.shields {
                let sx = shield.x;
                let sy = shield.y;
                let col = (bullet.x - sx) as usize;
                let row = (bullet.y - sy) as usize;
                if col < SHIELD_WIDTH && row < SHIELD_HEIGHT {
                    let cell = &mut shield.cells[row][col];
                    if cell.hp > 0 {
                        cell.hp -= 1;
                        bullet.active = false;
                        continue 'bullet_shield;
                    }
                }
            }
        }

        // Enemy bombs vs shields
        'bomb_shield: for bomb in self.bombs.iter_mut().filter(|b| b.active) {
            for shield in &mut self.shields {
                let sx = shield.x;
                let sy = shield.y;
                let col = (bomb.x - sx) as usize;
                let row = (bomb.y - sy) as usize;
                if col < SHIELD_WIDTH && row < SHIELD_HEIGHT {
                    let cell = &mut shield.cells[row][col];
                    if cell.hp > 0 {
                        cell.hp -= 1;
                        bomb.active = false;
                        continue 'bomb_shield;
                    }
                }
            }
        }

        // Enemy bombs vs player
        for bomb in self.bombs.iter_mut().filter(|b| b.active) {
            if bomb.y >= PLAYER_Y && (bomb.x - self.player_x).abs() <= 1 {
                bomb.active = false;
                if self.lives > 0 { self.lives -= 1; }
                self.explosion_timer = 20;
                self.player_x = FIELD_WIDTH / 2;
            }
        }

        // Invaders reach player row
        if self.invaders.iter().filter(|i| i.alive).any(|i| i.y >= PLAYER_Y) {
            self.state = GameState::GameOver;
        }

        self.bullets.retain(|b| b.active);
        self.bombs.retain(|b| b.active);
    }

    // ── Win / lose ───────────────────────────────────────────────────────────
    fn check_win_lose(&mut self) {
        if self.lives == 0 {
            self.state = GameState::GameOver;
            return;
        }
        if self.invaders.iter().all(|i| !i.alive) {
            // Advance to next level
            let next_level = self.level + 1;
            let lives = self.lives.min(3);
            *self = Game::new_level(next_level, self.score, self.high_score, lives);
        }
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn build_invaders() -> Vec<Invader> {
    let mut invaders = Vec::new();
    for row in 0..INVADER_ROWS {
        let kind = match row {
            0 => InvaderKind::Top,
            1 | 2 => InvaderKind::Middle,
            _ => InvaderKind::Bottom,
        };
        for col in 0..INVADER_COLS {
            invaders.push(Invader {
                x: INVADER_START_X + col as i32 * INVADER_H_SPACING,
                y: INVADER_START_Y + row as i32 * INVADER_V_SPACING,
                alive: true,
                kind,
                frame: 0,
            });
        }
    }
    invaders
}

fn build_shields() -> Vec<Shield> {
    let spacing = FIELD_WIDTH / (SHIELD_COUNT as i32 + 1);
    (0..SHIELD_COUNT)
        .map(|i| {
            let x = spacing * (i as i32 + 1) - SHIELD_WIDTH as i32 / 2;
            Shield {
                x,
                y: SHIELD_Y,
                cells: [[ShieldCell { hp: 3 }; SHIELD_WIDTH]; SHIELD_HEIGHT],
            }
        })
        .collect()
}
