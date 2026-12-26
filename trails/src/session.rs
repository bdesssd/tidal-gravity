use super::*;
use std::collections::VecDeque;
pub struct Session {
    pub e: Engine,
    pub active: bool,
    pub once: bool,
    pub tail: usize,
    pub history: VecDeque<[mp::F; 6]>,
    pub last: [String; 2],
    pub fault: bool,
}
impl Session {
    pub fn new(id: usize, bits: i32, moving: bool) -> Self {
        let mut v = Self {
            e: Engine::new(id, bits, moving),
            active: true,
            once: true,
            tail: 9000,
            history: VecDeque::new(),
            last: ["—".into(), "—".into()],
            fault: false,
        };
        v.push();
        v
    }
    fn push(&mut self) {
        if self.history.len() >= 12000 {
            self.history.pop_front();
        }
        self.history
            .push_back(std::array::from_fn(|k| self.e.state[k].clone()));
    }
    pub fn advance(&mut self) {
        match self.e.step() {
            Ok(done) => {
                if done || self.e.steps % 3 == 0 {
                    self.push()
                }
                if done {
                    self.last = self.e.err();
                    if self.once {
                        self.active = false;
                    }
                }
            }
            Err(()) => {
                self.active = false;
                self.fault = true;
            }
        }
    }
    pub fn save(&self) -> String {
        use std::fmt::Write;
        let mut text = format!(
            "T3MP1 {} {} {}\n{}\n",
            self.once as usize,
            self.tail,
            self.history.len(),
            self.e.snapshot()
        );
        for row in &self.history {
            for v in row {
                writeln!(text, "{}", v.string(16, 0)).unwrap();
            }
        }
        format!("{text}!{:08x}", crc32fast::hash(text.as_bytes()))
    }
    pub fn read(text: &str) -> Option<Self> {
        if text.len() > 12000000 {
            return None;
        }
        let (text, sum) = text.split_once('!')?;
        if sum != format!("{:08x}", crc32fast::hash(text.as_bytes())) {
            return None;
        }
        let (first, all) = text.split_once('\n')?;
        let mut h = first.split_whitespace();
        if h.next()? != "T3MP1" {
            return None;
        }
        let once = match h.next()? {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        let tail = h.next()?.parse().ok()?;
        let n = h.next()?.parse().ok()?;
        if tail > 12000 || n > 12000 || h.next().is_some() {
            return None;
        }
        let index = all.find('#')? + 9;
        let e = Engine::load(all.get(..index)?)?;
        let mut it = all.get(index..)?.split_whitespace();
        let mut history = VecDeque::new();
        for _ in 0..n {
            let row: [mp::F; 6] = std::array::from_fn(|_| mp::F::new(e.bits));
            for x in &row {
                let s = it.next()?;
                if !x.read(s, 16) || x.string(16, 0) != s || x.exp() > 60 {
                    return None;
                }
            }
            history.push_back(row);
        }
        if it.next().is_some() {
            return None;
        }
        let t = mp::F::new(e.bits);
        t.times(&e.period, e.turns as i32);
        let last = if e.turns > 0 && t.cmp(&e.t) == 0 {
            e.err()
        } else {
            ["—".into(), "—".into()]
        };
        Some(Self {
            e,
            active: false,
            once,
            tail,
            history,
            last,
            fault: false,
        })
    }
}
#[test]
fn full_resume() {
    for bits in [256, 512] {
        for id in 1..=50 {
            for moving in [true, false] {
                let mut w = Session::new(id, bits, moving);
                for _ in 0..4 {
                    w.advance()
                }
                let raw = w.save();
                let mut b = Session::read(&raw).unwrap();
                assert!(!b.active && !b.fault);
                assert!(Session::read(&(raw + "a")).is_none());
                for _ in 0..3 {
                    w.advance();
                    b.advance();
                }
                assert_eq!(w.save(), b.save());
            }
        }
    }
}
