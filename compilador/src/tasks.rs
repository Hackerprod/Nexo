//! El reparto de tareas para el intérprete: solo números. `rt/nx_task.h` hace lo mismo en C, y lo que
//! decide qué hacer con ellas está en `std/task.n`.
use std::collections::{BinaryHeap, VecDeque};
use std::cmp::Reverse;
use std::time::{Duration, Instant};
use crate::net::Raw;

#[derive(Default)]
struct Slot {
    /// Cuántas veces se ha usado este sitio: el número de una tarea que ya no existe no vale.
    age: u32,
    /// 0 libre, 1 sin terminar, 2 terminada, 3 cancelada.
    state: i64,
    stop: bool,
    ready: bool,
    watcher: i64,
    /// El despertador que ya tiene puesto.
    alarm: i64,
    /// La conexión que mira: si es para escribir, y hasta cuándo.
    look: Option<(Raw, bool, Option<Instant>)>,
    level: usize,
}

/// Un `task.Run` en marcha. Si dentro se abre otro, el de fuera se queda parado hasta que acabe.
#[derive(Default)]
struct Level {
    ready: VecDeque<i64>,
    alarms: BinaryHeap<Reverse<(i64, i64)>>,
    watched: Vec<i64>,
    current: i64,
    turns: u32,
}

pub struct Tasks {
    slots: Vec<Slot>,
    free: Vec<usize>,
    levels: Vec<Level>,
    start: Instant,
}
impl Default for Tasks {
    fn default() -> Self { Self { slots: vec![], free: vec![], levels: vec![], start: Instant::now() } }
}

impl Tasks {
    fn slot(&mut self, id: i64) -> Option<&mut Slot> {
        let i = (id & 0xFFFF_FFFF) as usize;
        self.slots.get_mut(i.wrapping_sub(1)).filter(|s| s.state != 0 && i64::from(s.age) == id >> 32)
    }
    fn top(&mut self) -> &mut Level { self.levels.last_mut().expect("reparto abierto") }
    pub fn open(&mut self) { self.levels.push(Level::default()); }
    pub fn close(&mut self) { self.levels.pop(); }
    pub fn new_task(&mut self) -> i64 {
        let level = self.levels.len().saturating_sub(1);
        let i = self.free.pop().unwrap_or_else(|| { self.slots.push(Slot::default()); self.slots.len() - 1 });
        let s = &mut self.slots[i];
        *s = Slot { age: (s.age + 1) & 0x7FFF_FFFF, state: 1, level, ..Slot::default() };
        i64::from(s.age) << 32 | (i as i64 + 1)
    }
    pub fn free(&mut self, id: i64) {
        if let Some(s) = self.slot(id) { s.state = 0; self.free.push((id & 0xFFFF_FFFF) as usize - 1); }
    }
    pub fn state(&mut self, id: i64) -> i64 { self.slot(id).map_or(0, |s| s.state) }
    pub fn current(&self) -> i64 { self.levels.last().map_or(0, |v| v.current) }
    pub fn enter(&mut self, id: i64) -> i64 { std::mem::replace(&mut self.top().current, id) }
    pub fn wake(&mut self, id: i64) {
        if let Some(s) = self.slot(id) && s.state == 1 && !std::mem::replace(&mut s.ready, true) { let level = s.level; self.levels[level].ready.push_back(id); }
    }
    pub fn stop(&mut self, id: i64) { if let Some(s) = self.slot(id) { s.stop = true; } self.wake(id); }
    pub fn stopped(&mut self, id: i64) -> bool { self.slot(id).is_some_and(|s| s.stop) }
    pub fn end(&mut self, id: i64, state: i64) {
        let Some(s) = self.slot(id) else { return };
        s.state = state;
        let watcher = std::mem::take(&mut s.watcher);
        self.wake(watcher);
    }
    pub fn watch(&mut self, id: i64) { let me = self.current(); if let Some(s) = self.slot(id) { s.watcher = me; } }
    pub fn clock(&self) -> i64 { self.start.elapsed().as_millis() as i64 }
    pub fn alarm(&mut self, at: i64) {
        let id = self.current();
        if let Some(s) = self.slot(id) && std::mem::replace(&mut s.alarm, at) != at { self.top().alarms.push(Reverse((at, id))); }
    }
    /// La tarea que avanza ahora sigue cuando se pueda leer, o escribir, en esa conexión.
    pub fn look(&mut self, raw: Raw, write: bool, due: Option<Instant>) {
        let id = self.current();
        if let Some(s) = self.slot(id) { s.look = Some((raw, write, due)); }
        let v = self.top();
        if !v.watched.contains(&id) { v.watched.push(id); }
    }

    fn ring(&mut self) {
        if self.top().alarms.is_empty() { return; }
        let now = self.clock();
        while let Some(Reverse((at, id))) = self.top().alarms.peek().copied() && at <= now {
            self.top().alarms.pop();
            if let Some(s) = self.slot(id) && s.alarm == at { s.alarm = 0; }
            self.wake(id);
        }
    }
    /// Espera a que alguna conexión pueda seguir, ese tiempo como mucho.
    fn doze(&mut self, most: Option<Duration>) {
        let ids = std::mem::take(&mut self.top().watched);
        let looks: Vec<_> = ids.into_iter().filter_map(|id| self.slot(id).and_then(|s| s.look).map(|l| (id, l))).collect();
        self.top().watched = looks.iter().map(|l| l.0).collect();
        let now = Instant::now();
        let due = looks.iter().filter_map(|l| l.1.2).min().map(|d| d.saturating_duration_since(now));
        let wait = match (most, due) { (Some(a), Some(b)) => Some(a.min(b)), (a, b) => a.or(b) };
        if looks.is_empty() && wait.is_none() { return; }
        let ready = crate::net::poll(&looks.iter().map(|l| (l.1.0, l.1.1)).collect::<Vec<_>>(), wait);
        let now = Instant::now();
        for (l, ready) in looks.iter().zip(ready) { if ready || l.1.2.is_some_and(|d| d <= now) { self.wake(l.0); } }
    }
    /// La siguiente que puede avanzar. `flush`: lo escrito se ve antes de esperar.
    pub fn next(&mut self, mut flush: impl FnMut()) -> i64 {
        // Aunque siempre haya alguna lista, los despertadores suenan y la red se mira.
        self.top().turns = self.top().turns.wrapping_add(1);
        if self.top().turns.is_multiple_of(32) { self.ring(); if !self.top().watched.is_empty() { self.doze(Some(Duration::ZERO)); } }
        loop {
            while let Some(id) = self.top().ready.pop_front() {
                if let Some(s) = self.slot(id) && s.state == 1 { s.ready = false; s.look = None; return id; }
            }
            let alarm = self.top().alarms.peek().map(|a| a.0.0);
            let net = !self.top().watched.is_empty();
            if alarm.is_none() && !net { return 0; }
            let wait = alarm.map(|at| Duration::from_millis((at - self.clock()).max(0) as u64));
            if wait != Some(Duration::ZERO) { flush(); }
            if net { self.doze(wait); } else if let Some(w) = wait { std::thread::sleep(w); }
            self.ring();
        }
    }
}
