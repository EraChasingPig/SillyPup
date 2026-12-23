use crate::clips::timing;
use std::time::Instant;
const IDLE: &str = "idle_breath";
pub struct Pet {
    pub x: i32,
    pub y: i32,
    pub n: i32,
    pub clip: &'static str,
    pub right: bool,
    start: Instant,
    last: Instant,
    apple: Option<Instant>,
    jump: i32,
    manual: bool,
    action: usize,
    prev: usize,
    walk: f64,
    focus: Option<u8>, // remaining homework loops before dozing
    finishing: bool,
}
impl Pet {
    pub fn new(n: i32, x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            n,
            clip: IDLE,
            right: false,
            start: Instant::now(),
            last: Instant::now(),
            apple: None,
            jump: 0,
            manual: false,
            action: 0,
            prev: 0,
            walk: 0.,
            focus: None,
            finishing: false,
        }
    }
    pub fn play(&mut self, c: &'static str) {
        self.clip = c;
        self.start = Instant::now();
        self.prev = 0;
        self.walk = 0.;
    }
    pub fn input(&mut self) {
        self.last = Instant::now()
    }
    fn daily(&mut self) {
        let pool = [
            "action_wag",
            "action_stretch",
            "action_look",
            "action_yawn",
            "action_taunt",
            "sit_enter",
            "homework_enter",
            "point_peek",
            "walk_start",
            "jump_prepare",
        ];
        let len = if self.last.elapsed().as_secs() < 2 {
            5
        } else {
            pool.len()
        };
        self.action =
            (self.action + 1 + self.start.elapsed().subsec_nanos() as usize % (len - 1)) % len;
        self.manual = false;
        self.jump = if self.y > 200 { -1 } else { 1 };
        self.play(pool[self.action])
    }
    pub fn focus_start(&mut self) {
        self.command(10);
        self.focus = Some(self.loops());
    }
    fn loops(&self) -> u8 {
        4 + (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_millis()
            % 3) as u8
    }
    pub fn focus_stop(&mut self, expired: bool) {
        self.input();
        self.focus = None;
        if matches!(
            self.clip,
            "homework_enter" | "homework_loop" | "homework_doze"
        ) {
            if expired {
                self.play("homework_done");
            } else {
                self.finishing = true;
            }
        }
    }
    pub fn command(&mut self, id: usize) {
        self.input();
        if id == 0 {
            match self.clip {
                "sleep_enter" | "sleep_loop" => self.play("sleep_wake"),
                IDLE => self.daily(),
                "sit_idle" => self.play("sit_angry"),
                _ => (),
            }
            return;
        }
        self.finishing = false;
        self.manual = matches!(id, 1 | 2);
        self.apple = None;
        match id {
            1 | 2 => {
                self.right = id == 2;
                self.play("walk_start")
            }
            4 | 5 => {
                self.jump = if id == 4 { -1 } else { 1 };
                self.play("jump_prepare")
            }
            6 => {
                self.apple = Some(Instant::now());
                self.play(IDLE)
            }
            7 => self.play("grab_startle"),
            8 => self.play("drop_land"),
            9 => self.play("sleep_enter"),
            10 => self.play("homework_enter"),
            11 => self.play("sit_enter"),
            _ => self.play(if self.clip.starts_with("walk") {
                "walk_stop"
            } else {
                IDLE
            }),
        }
    }
    pub fn pin(&self) -> bool {
        self.apple.is_some() && self.clip.starts_with("sit")
    }
    pub fn apple(&self, mx: i32, my: i32) -> Option<(i32, i32)> {
        self.apple.map(|_| {
            if self.pin() {
                (self.x + self.n / 2 - 20, self.y + self.n / 10 - 40)
            } else {
                (mx - 20, my - 40)
            }
        })
    }
    pub fn tick(&mut self, mx: i32, my: i32, dt: f64) -> usize {
        if self.apple.is_some_and(|t| t.elapsed().as_secs() >= 120) && !self.pin() {
            self.command(3)
        }
        if self.apple.is_some() && !self.pin() {
            let dx = mx - self.x - self.n / 2;
            let dy = my - self.y - self.n / 10;
            if dx.abs() > 32 {
                if !self.clip.starts_with("walk") || self.right != (dx > 0) {
                    self.right = dx > 0;
                    self.play("walk_start")
                }
            } else if dy.abs() > 40 {
                self.jump = dy.signum();
                if !self.clip.starts_with("jump") {
                    self.play("jump_prepare")
                }
            } else {
                self.play("sit_enter")
            }
        }
        let (count, fps) = timing(self.clip);
        let frame = (self.start.elapsed().as_secs_f64() * fps) as usize;
        if self.clip == "walk_loop" {
            self.walk += dt.min(0.1) * 65.;
            let d = self.walk.trunc() as i32;
            self.walk -= d as f64;
            self.x += if self.right { d } else { -d };
        }
        if self.clip == "jump_loop" {
            let step: i32 = if self.jump < 0 { -60 } else { 40 };
            let phase = |i: usize| {
                ((i.min(count) * 3 * step.unsigned_abs() as usize / count) as i32) * self.jump
            };
            self.y += phase(frame) - phase(self.prev);
        }
        self.prev = frame;
        if self.clip == IDLE && self.focus.is_some() && self.apple.is_none() {
            self.play("homework_enter");
            return 0;
        }
        if self.focus.is_none() && self.clip == IDLE && self.last.elapsed().as_secs() >= 300 {
            self.play("sleep_enter");
            return 0;
        }
        if frame < count {
            return frame;
        }
        let next = match self.clip {
            IDLE if self.start.elapsed().as_secs() < 18 => return frame % count,
            IDLE => {
                self.daily();
                return 0;
            }
            "grab_startle" | "grab_hold" => "grab_hold",
            "walk_start" => "walk_loop",
            "walk_loop"
                if self.apple.is_some() || self.manual || self.start.elapsed().as_secs() < 4 =>
            {
                return frame % count;
            }
            "walk_loop" => "walk_stop",
            "jump_prepare" => "jump_loop",
            "jump_loop" if self.apple.is_some() => "jump_loop",
            "jump_loop" => "jump_land",
            "sleep_enter" => "sleep_loop",
            "sleep_loop" if self.start.elapsed().as_secs() < 300 => return frame % count,
            "sleep_loop" => {
                self.input();
                "sleep_wake"
            }
            "homework_enter" | "homework_loop" | "homework_doze" if self.finishing => {
                self.finishing = false;
                self.input();
                "homework_done"
            }
            "homework_enter" => "homework_loop",
            "homework_loop" if self.focus.is_some() => {
                let left = self.focus.unwrap() - 1;
                self.focus = Some(if left == 0 { self.loops() } else { left });
                if left == 0 {
                    "homework_doze"
                } else {
                    "homework_loop"
                }
            }
            "homework_doze" if self.focus.is_some() => "homework_loop",
            "homework_loop" => "homework_doze",
            "homework_doze" => "homework_done",
            "point_peek" => "point_show",
            "sit_enter" if self.apple.is_some() => "sit_eat_happy",
            "sit_enter" => "sit_idle",
            "sit_eat_happy" => {
                self.apple = None;
                IDLE
            }
            _ => IDLE,
        };
        self.play(next);
        0
    }
}
#[test]
fn focus_animation() {
    fn advance(p: &mut Pet) {
        p.start -= std::time::Duration::from_secs(30);
        p.tick(0, 0, 0.);
    }
    let mut p = Pet::new(300, 0, 0);
    p.command(6);
    p.focus_start();
    assert!(p.apple.is_none());
    advance(&mut p);
    let cycles = p.focus.unwrap();
    assert!((4..=6).contains(&cycles));
    for _ in 0..cycles {
        assert_eq!(p.clip, "homework_loop");
        advance(&mut p);
    }
    assert_eq!(p.clip, "homework_doze");
    advance(&mut p);
    p.command(7);
    p.command(8);
    advance(&mut p);
    p.tick(0, 0, 0.);
    assert_eq!(p.clip, "homework_enter");
    advance(&mut p);
    p.focus_stop(false);
    assert_eq!(p.clip, "homework_loop");
    advance(&mut p);
    assert_eq!(p.clip, "homework_done");
    p.focus_start();
    p.focus_stop(true);
    assert_eq!(p.clip, "homework_done");
    advance(&mut p);
    assert_eq!(p.clip, IDLE);
}
