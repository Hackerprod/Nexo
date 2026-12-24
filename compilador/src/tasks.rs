//! El reparto de tareas para el intérprete: solo números. `rt/nx_task.h` hace lo mismo en C, y lo que
//! decide qué hacer con ellas está en `std/task.n`.
use std::collections::{BinaryHeap, VecDeque};
use std::cmp::Reverse;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Slot {
    /// Cuántas veces se ha usado este sitio: el número de una tarea que ya no existe no vale.
    age: u32,
    /// 0 libre, 1 sin terminar, 2 terminada, 3 cancelada.
    state: i64,
    stop: bool,
    ready: bool,
    watcher: i64,
}

pub struct Tasks {
    slots: Vec<Slot>,
    free: Vec<usize>,
    ready: VecDeque<i64>,
    alarms: BinaryHeap<Reverse<(i64, i64)>>,
    current: i64,
    open: bool,
    turns: u32,
    start: Instant,
}
impl Default for Tasks {
    fn default() -> Self { Self { slots: vec![], free: vec![], ready: VecDeque::new(), alarms: BinaryHeap::new(), current: 0, open: false, turns: 0, start: Instant::now() } }
}

impl Tasks {
    fn slot(&mut self, id: i64) -> Option<&mut Slot> {
        let i = (id & 0xFFFF_FFFF) as usize;
        self.slots.get_mut(i.wrapping_sub(1)).filter(|s| s.state != 0 && i64::from(s.age) == id >> 32)
    }
    pub fn open(&mut self) -> bool { !std::mem::replace(&mut self.open, true) }
    pub fn close(&mut self) { self.open = false; self.ready.clear(); self.alarms.clear(); }
    pub fn new_task(&mut self) -> i64 {
        let i = self.free.pop().unwrap_or_else(|| { self.slots.push(Slot::default()); self.slots.len() - 1 });
        let s = &mut self.slots[i];
        *s = Slot { age: (s.age + 1) & 0x7FFF_FFFF, state: 1, ..Slot::default() };
        i64::from(s.age) << 32 | (i as i64 + 1)
    }
    pub fn free(&mut self, id: i64) {
        if let Some(s) = self.slot(id) { s.state = 0; self.free.push((id & 0xFFFF_FFFF) as usize - 1); }
    }
    pub fn state(&mut self, id: i64) -> i64 { self.slot(id).map_or(0, |s| s.state) }
    pub fn current(&self) -> i64 { self.current }
    pub fn enter(&mut self, id: i64) -> i64 { std::mem::replace(&mut self.current, id) }
    pub fn wake(&mut self, id: i64) {
        if let Some(s) = self.slot(id) && s.state == 1 && !std::mem::replace(&mut s.ready, true) { self.ready.push_back(id); }
    }
    pub fn stop(&mut self, id: i64) { if let Some(s) = self.slot(id) { s.stop = true; } self.wake(id); }
    pub fn stopped(&mut self, id: i64) -> bool { self.slot(id).is_some_and(|s| s.stop) }
    pub fn end(&mut self, id: i64, state: i64) {
        let Some(s) = self.slot(id) else { return };
        s.state = state;
        let watcher = std::mem::take(&mut s.watcher);
        self.wake(watcher);
    }
    pub fn watch(&mut self, id: i64) { let me = self.current; if let Some(s) = self.slot(id) { s.watcher = me; } }
    pub fn clock(&self) -> i64 { self.start.elapsed().as_millis() as i64 }
    pub fn alarm(&mut self, at: i64) { self.alarms.push(Reverse((at, self.current))); }

    fn ring(&mut self) {
        if self.alarms.is_empty() { return; }
        let now = self.clock();
        while let Some(Reverse((at, id))) = self.alarms.peek().copied() && at <= now { self.alarms.pop(); self.wake(id); }
    }
    pub fn next(&mut self) -> i64 {
        // Aunque siempre haya alguna lista, los despertadores suenan.
        self.turns = self.turns.wrapping_add(1);
        if self.turns.is_multiple_of(32) { self.ring(); }
        loop {
            while let Some(id) = self.ready.pop_front() {
                if let Some(s) = self.slot(id) && s.state == 1 { s.ready = false; return id; }
            }
            let Some(Reverse((at, _))) = self.alarms.peek().copied() else { return 0 };
            let wait = at - self.clock();
            if wait > 0 { std::thread::sleep(Duration::from_millis(wait as u64)); }
            self.ring();
        }
    }
}
