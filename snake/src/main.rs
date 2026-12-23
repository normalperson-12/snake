use std::collections::VecDeque;
use std::io::{self, Write};
use std::time::{Duration, Instant};

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind},
    execute, queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal,
};
use rand::Rng;

const W: i32 = 30;
const H: i32 = 18;

type Point = (i32, i32);

#[derive(Clone, Copy, PartialEq)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

struct Game {
    snake: VecDeque<Point>, // front = head
    dir: Dir,
    food: Point,
    score: u32,
}

impl Game {
    fn new() -> Self {
        let snake: VecDeque<Point> = [(10, 9), (9, 9), (8, 9)].into();
        let food = random_free(&snake).expect("board has free cells");
        Game { snake, dir: Dir::Right, food, score: 0 }
    }

    /// Change direction, ignoring 180-degree turns.
    fn turn(&mut self, new: Dir) -> bool {
        use Dir::*;
        match (self.dir, new) {
            (Up, Down) | (Down, Up) | (Left, Right) | (Right, Left) => false,
            (a, b) if a == b => false,
            _ => {
                self.dir = new;
                true
            }
        }
    }

    /// Advance one tick. Returns false when the game is over.
    fn step(&mut self) -> bool {
        let (x, y) = self.snake[0];
        let head = match self.dir {
            Dir::Up => (x, y - 1),
            Dir::Down => (x, y + 1),
            Dir::Left => (x - 1, y),
            Dir::Right => (x + 1, y),
        };
        let eating = head == self.food;
        // The tail moves away first, unless we're growing.
        if !eating {
            self.snake.pop_back();
        }
        let hit_wall = head.0 < 0 || head.0 >= W || head.1 < 0 || head.1 >= H;
        if hit_wall || self.snake.contains(&head) {
            return false;
        }
        self.snake.push_front(head);
        if eating {
            self.score += 1;
            match random_free(&self.snake) {
                Some(p) => self.food = p,
                None => return false, // board full: you win
            }
        }
        true
    }

    fn draw(&self, out: &mut impl Write) -> io::Result<()> {
        queue!(out, cursor::MoveTo(0, 0), ResetColor)?;
        let border = "─".repeat((W * 2) as usize);
        queue!(out, Print(format!("┌{border}┐\r\n")))?;
        for y in 0..H {
            queue!(out, Print("│"))?;
            for x in 0..W {
                let p = (x, y);
                if p == self.food {
                    queue!(out, SetForegroundColor(Color::Red), Print("● "))?;
                } else if self.snake.contains(&p) {
                    queue!(out, SetForegroundColor(Color::Green), Print("██"))?;
                } else {
                    queue!(out, Print("  "))?;
                }
            }
            queue!(out, ResetColor, Print("│\r\n"))?;
        }
        queue!(out, Print(format!("└{border}┘\r\n")))?;
        queue!(out, Print(format!("Score: {}   (arrows/WASD, q quits)\r\n", self.score)))?;
        out.flush()
    }
}

fn random_free(snake: &VecDeque<Point>) -> Option<Point> {
    let free: Vec<Point> = (0..H)
        .flat_map(|y| (0..W).map(move |x| (x, y)))
        .filter(|p| !snake.contains(p))
        .collect();
    if free.is_empty() {
        return None;
    }
    Some(free[rand::thread_rng().gen_range(0..free.len())])
}

/// Play one round. Returns the score and whether the player quit.
fn play(out: &mut impl Write) -> io::Result<(u32, bool)> {
    let mut game = Game::new();
    loop {
        game.draw(out)?;
        let tick = Duration::from_millis(140u64.saturating_sub(game.score as u64 * 3).max(60));
        let start = Instant::now();
        let mut turned = false; // one turn per tick
        while let Some(left) = tick.checked_sub(start.elapsed()) {
            if !event::poll(left)? {
                break;
            }
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                let dir = match key.code {
                    KeyCode::Up | KeyCode::Char('w') => Dir::Up,
                    KeyCode::Down | KeyCode::Char('s') => Dir::Down,
                    KeyCode::Left | KeyCode::Char('a') => Dir::Left,
                    KeyCode::Right | KeyCode::Char('d') => Dir::Right,
                    KeyCode::Char('q') | KeyCode::Esc => return Ok((game.score, true)),
                    _ => continue,
                };
                if !turned {
                    turned = game.turn(dir);
                }
            }
        }
        if !game.step() {
            return Ok((game.score, false));
        }
    }
}

/// Keep playing rounds until the player quits. Returns the last score.
fn run(out: &mut impl Write) -> io::Result<u32> {
    loop {
        let (score, quit) = play(out)?;
        if quit || !play_again(out)? {
            return Ok(score);
        }
    }
}

/// Wait on the game over screen: Enter retries, q or Esc quits.
fn play_again(out: &mut impl Write) -> io::Result<bool> {
    // Throw away keys pressed during the round.
    while event::poll(Duration::ZERO)? {
        event::read()?;
    }
    queue!(out, Print("GAME OVER! Press Enter to try again, or q to quit.\r\n"))?;
    out.flush()?;
    loop {
        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Enter => {
                    execute!(out, terminal::Clear(terminal::ClearType::All))?;
                    return Ok(true);
                }
                KeyCode::Char('q') | KeyCode::Esc => return Ok(false),
                _ => {}
            }
        }
    }
}

fn main() -> io::Result<()> {
    let mut out = io::stdout();
    terminal::enable_raw_mode()?;
    execute!(out, terminal::EnterAlternateScreen, cursor::Hide, terminal::Clear(terminal::ClearType::All))?;
    let result = run(&mut out);
    // Restore the terminal even if the game returned an error.
    execute!(out, ResetColor, cursor::Show, terminal::LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;
    println!("Game over! Score: {}", result?);
    Ok(())
}
