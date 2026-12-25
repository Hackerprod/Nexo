//! El reparto de tareas para el intérprete: solo números, y el trabajo de cada una mientras no avanza. `rt/nx_task.h` hace lo mismo
//! en C, y lo que decide qué hacer con ellas está en `std/task.n`.
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use crate::interp::V;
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
    work: Option<V>,
    /// Con varios hilos: la hace otro (`sent`), y esto es su resguardo; o es de otro, y se hace aquí.
    away: Option<Arc<Away>>,
    sent: bool,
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
    /// Paradas por otro hilo sin haber acabado: solo falta soltar lo que tienen.
    quits: VecDeque<i64>,
    start: Instant,
    /// Cuál de los hilos es este; 0, el del programa.
    pub(crate) home: i64,
    homes: Arc<Homes>,
    shaker: Option<Arc<UdpSocket>>,
    /// El último fallo con su ruta o mensaje, y cómo pidió salir. Es de este hilo, y viaja con el resultado de cada tarea.
    pub last: (i64, String),
    pub exit: (i64, bool),
    /// Quien puede parar a este hilo mientras espera, y qué sitio tiene (`interp/alive.rs`).
    pub(crate) gate: Option<(Arc<crate::hot::Hot>, usize)>,
}
impl Default for Tasks { fn default() -> Self { Self::on(0, Arc::default(), Instant::now()) } }

// ---- Varios hilos ----
// Cada hilo tiene su reparto entero. Una tarea que se manda a otro se queda allí hasta el final, y aquí queda un resguardo: un sitio
// sin trabajo que recibe el resultado. Entre hilos solo hay recados.

/// Una tarea que hace otro hilo. `id`: el que tiene allí.
struct Away { from: i64, receipt: i64, to: i64, id: AtomicI64 }
enum Post { Wake(i64), Do(Arc<Away>, V), Stop(Arc<Away>), Done(Arc<Away>, Option<V>, i64, (i64, String), (i64, bool)), Leave }
// SAFETY: el trabajo de una tarea solo lo toca el hilo que lo tiene; lo que puede ir a otro lo decide `Lower::can_leave`.
unsafe impl Send for Post {}

const HOMES: usize = 65;
struct Home { posts: VecDeque<Post>, bell: Arc<Condvar>, idle: bool, polling: Option<Arc<UdpSocket>>, leave: bool, load: i64 }
#[derive(Default)]
struct State { homes: Vec<Home>, idle: usize, most: usize, /** Todos esperan y nadie puede seguir. */ stuck: bool, hands: Vec<JoinHandle<()>>, failed: Option<Failure> }
/// Lo que tienen a la vez los hilos de un programa.
#[derive(Default)]
pub struct Homes {
    state: Mutex<State>,
    n: AtomicUsize,
    /// El programa ha fallado en algún hilo: los demás lo dejan.
    halt: AtomicBool,
}
/// Qué falló en un hilo que no es el del programa, y dónde.
pub struct Failure { pub msg: String, pub at: crate::ir::Loc }

impl Homes {
    fn lock(&self) -> MutexGuard<'_, State> { self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner) }
    fn post(&self, home: i64, p: Post) {
        let mut s = self.lock();
        let h = &mut s.homes[home as usize];
        h.posts.push_back(p);
        let was = std::mem::replace(&mut h.idle, false);
        match &h.polling { Some(x) => { let _ = x.send(&[0]); } None => h.bell.notify_all() }
        if was { s.idle -= 1; }
    }
    pub fn halted(&self) -> &AtomicBool { &self.halt }
    /// Un hilo falla: vale el primero. `false` si otro ya lo hizo.
    pub fn fail(&self, f: Failure) -> bool {
        let mut s = self.lock();
        let first = !self.halt.swap(true, SeqCst);
        if first { s.failed = Some(f); }
        for h in &s.homes { if let Some(x) = &h.polling { let _ = x.send(&[0]); } h.bell.notify_all(); }
        first
    }
}

impl Tasks {
    pub fn on(home: i64, homes: Arc<Homes>, start: Instant) -> Self {
        Self { slots: vec![], free: vec![], levels: vec![], quits: VecDeque::new(), start, home, homes, shaker: None, last: (0, String::new()), exit: (1, false), gate: None }
    }
    /// Hace algo que espera, y que no toca nada del reparto.
    fn aside<X>(&self, wait: impl FnOnce() -> X) -> X {
        let Some((hot, seat)) = &self.gate else { return wait() };
        hot.gate.rest(*seat);
        let r = wait();
        hot.gate.back(*seat);
        r
    }
    /// Los trabajos que hay aquí, y los que van de camino a este hilo.
    pub(crate) fn works(&mut self, f: &mut dyn FnMut(*mut V)) {
        for s in &mut self.slots { if let Some(v) = &mut s.work { f(v); } }
        if self.homes.n.load(SeqCst) == 0 { return; }
        for p in &mut self.homes.lock().homes[self.home as usize].posts { if let Post::Do(_, v) | Post::Done(_, Some(v), ..) = p { f(v); } }
    }
    /// El mismo reparto, visto desde el hilo `home`.
    pub fn child(&self, home: i64) -> Self { Self::on(home, self.homes.clone(), self.start) }
    pub fn homes(&self) -> &Arc<Homes> { &self.homes }
    pub fn home(&self) -> i64 { self.home }

    /// Un número de tarea: su edad, de qué hilo es y su sitio.
    fn slot(&mut self, id: i64) -> Option<&mut Slot> {
        if id >> 24 & 0xFF != self.home { return None; }
        let i = (id & 0xFF_FFFF) as usize;
        self.slots.get_mut(i.wrapping_sub(1)).filter(|s| s.state != 0 && i64::from(s.age) == id >> 32)
    }
    fn top(&mut self) -> &mut Level { self.levels.last_mut().expect("reparto abierto") }
    pub fn open(&mut self) { self.levels.push(Level::default()); }
    pub fn close(&mut self) {
        if self.levels.len() == 1 && self.home == 0 { self.retire(); }
        self.levels.pop();
    }
    fn new_in(&mut self, level: usize) -> i64 {
        let i = self.free.pop().unwrap_or_else(|| { self.slots.push(Slot::default()); self.slots.len() - 1 });
        assert!(i < 0xFF_FFFE, "demasiadas tareas a la vez");
        let s = &mut self.slots[i];
        *s = Slot { age: (s.age + 1) & 0x7FFF_FFFF, state: 1, level, ..Slot::default() };
        i64::from(s.age) << 32 | self.home << 24 | (i as i64 + 1)
    }
    pub fn new_task(&mut self) -> i64 { self.new_in(self.levels.len().saturating_sub(1)) }
    pub fn free(&mut self, id: i64) {
        if let Some(s) = self.slot(id) { (s.state, s.away, s.sent) = (0, None, false); self.free.push((id & 0xFF_FFFF) as usize - 1); }
    }
    pub(crate) fn keep(&mut self, id: i64, work: V) { if let Some(s) = self.slot(id) { s.work = Some(work); } }
    pub(crate) fn fetch(&mut self, id: i64) -> Option<V> { self.slot(id)?.work.take() }
    pub fn state(&mut self, id: i64) -> i64 { self.slot(id).map_or(0, |s| s.state) }
    pub fn current(&self) -> i64 { self.levels.last().map_or(0, |v| v.current) }
    pub fn enter(&mut self, id: i64) -> i64 { std::mem::replace(&mut self.top().current, id) }
    pub fn wake(&mut self, id: i64) {
        let home = id >> 24 & 0xFF;
        if id != 0 && home != self.home { self.homes.post(home, Post::Wake(id)); return; }
        if let Some(s) = self.slot(id) && s.state == 1 && !s.sent && !std::mem::replace(&mut s.ready, true) { let level = s.level; self.levels[level].ready.push_back(id); }
    }
    pub fn stop(&mut self, id: i64) {
        let homes = self.homes.clone();
        if let Some(s) = self.slot(id) {
            if s.sent && s.state == 1 && !s.stop && let Some(f) = &s.away { homes.post(f.to, Post::Stop(f.clone())); }
            s.stop = true;
        }
        self.wake(id);
    }
    pub fn stopped(&mut self, id: i64) -> bool { self.slot(id).is_some_and(|s| s.stop) }
    pub fn end(&mut self, id: i64, state: i64) {
        let Some(s) = self.slot(id) else { return };
        s.state = state;
        let watcher = std::mem::take(&mut s.watcher);
        // La hizo para otro hilo: le devuelve el trabajo, con el resultado dentro.
        let back = if s.sent { None } else { s.away.take().map(|f| (f, s.work.take())) };
        self.wake(watcher);
        if let Some((f, work)) = back {
            self.homes.lock().homes[self.home as usize].load -= 1;
            let (from, last, exit) = (f.from, std::mem::take(&mut self.last), self.exit);
            self.homes.post(from, Post::Done(f, work, state, last, exit));
            self.free(id);
        }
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
        let mut wait = match (most, due) { (Some(a), Some(b)) => Some(a.min(b)), (a, b) => a.or(b) };
        if looks.is_empty() && wait.is_none() { return; }
        let mut all: Vec<_> = looks.iter().map(|l| (l.1.0, l.1.1)).collect();
        // Mientras un hilo mira conexiones, un recado de otro lo despierta por una más: un UDP que se escribe a sí mismo.
        let shaker = (self.homes.n.load(SeqCst) > 0).then(|| self.shaker.get_or_insert_with(shaker).clone());
        if let Some(x) = &shaker {
            all.push((raw(x), false));
            let h = &mut self.homes.lock().homes[self.home as usize];
            if h.posts.is_empty() && !self.homes.halt.load(SeqCst) { h.polling = Some(x.clone()); } else { wait = Some(Duration::ZERO); }
        }
        let ready = self.aside(|| crate::net::poll(&all, wait));
        if let Some(x) = &shaker {
            self.homes.lock().homes[self.home as usize].polling = None;
            while x.recv(&mut [0; 64]).is_ok() {}
        }
        let now = Instant::now();
        for (l, ready) in looks.iter().zip(ready) { if ready || l.1.2.is_some_and(|d| d <= now) { self.wake(l.0); } }
    }
    /// La siguiente que puede avanzar; una parada va antes. `flush`: lo escrito se ve antes de esperar.
    pub fn next(&mut self, mut flush: impl FnMut()) -> i64 {
        // Aunque siempre haya alguna lista, los despertadores suenan y la red se mira.
        self.top().turns = self.top().turns.wrapping_add(1);
        if self.top().turns.is_multiple_of(32) { self.ring(); if !self.top().watched.is_empty() { self.doze(Some(Duration::ZERO)); } }
        loop {
            self.read();
            if let Some(id) = self.quit() { return id; }
            while let Some(id) = self.top().ready.pop_front() {
                if let Some(s) = self.slot(id) && s.state == 1 { s.ready = false; s.look = None; return id; }
            }
            let alarm = self.top().alarms.peek().map(|a| a.0.0);
            let net = !self.top().watched.is_empty();
            let wait = alarm.map(|at| Duration::from_millis((at - self.clock()).max(0) as u64));
            if wait != Some(Duration::ZERO) { flush(); }
            if net { if self.homes.halt.load(SeqCst) { return 0; } self.doze(wait); } else if !self.wait(wait) { return 0; }
            self.ring();
        }
    }

    /// Una que otro hilo ha pedido parar, y que está quieta.
    fn quit(&mut self) -> Option<i64> {
        while let Some(id) = self.quits.pop_front() { if self.slot(id).is_some_and(|s| s.state == 1 && s.work.is_some()) { return Some(id); } }
        None
    }
    /// Lo que han mandado a este hilo.
    fn read(&mut self) {
        if self.homes.n.load(SeqCst) == 0 { return; }
        let posts = std::mem::take(&mut self.homes.lock().homes[self.home as usize].posts);
        for p in posts { match p {
            Post::Wake(id) => self.wake(id),
            Post::Do(f, work) => {
                let id = self.new_in(0);
                f.id.store(id, SeqCst);
                if let Some(s) = self.slot(id) { (s.away, s.work) = (Some(f), Some(work)); }
                self.wake(id);
            }
            // Quieta, se suelta en cuanto se pueda; si está en marcha, lo verá al esperar.
            Post::Stop(f) => { let id = f.id.load(SeqCst); if let Some(s) = self.slot(id) && s.state == 1 { s.stop = true; self.quits.push_back(id); } }
            Post::Done(f, work, state, last, exit) => {
                if let Some(s) = self.slot(f.receipt) { s.work = work; } else { std::mem::forget(work); }
                if last.0 != 0 { (self.last, self.exit) = (last, exit); }
                self.end(f.receipt, state);
            }
            Post::Leave => self.homes.lock().homes[self.home as usize].leave = true,
        } }
    }
    /// Espera un recado, ese tiempo como mucho. `false`: no hay más que hacer aquí.
    fn wait(&mut self, most: Option<Duration>) -> bool {
        if self.homes.n.load(SeqCst) == 0 { let Some(w) = most else { return false }; self.aside(|| std::thread::sleep(w)); return true; }
        let me = self.home as usize;
        let mut s = self.homes.lock();
        let bell = s.homes[me].bell.clone();
        let again = |s| bell.wait(s).unwrap_or_else(std::sync::PoisonError::into_inner);
        if s.homes[me].leave || self.homes.halt.load(SeqCst) { return false; }
        if let Some(w) = most {
            if s.homes[me].posts.is_empty() { self.aside(|| drop(bell.wait_timeout(s, w.min(Duration::from_secs(60))))); }
            return true;
        }
        while s.homes[me].posts.is_empty() {
            if self.homes.halt.load(SeqCst) || s.stuck && me == 0 { return false; }
            if !s.homes[me].idle {
                s.homes[me].idle = true;
                s.idle += 1;
                if s.idle == s.homes.len() { s.stuck = true; s.homes[0].bell.notify_all(); continue; }
            }
            // Al despertar, el cerrojo se suelta antes de mirar si hay que esperar: quien cambia los valores lo necesita.
            self.aside(|| drop(again(s)));
            s = self.homes.lock();
        }
        if std::mem::replace(&mut s.homes[me].idle, false) { s.idle -= 1; }
        true
    }

    /// ¿Conviene otro hilo? Sí, si todos los que hay tienen trabajo y quedan procesadores.
    pub fn short(&mut self) -> bool {
        let mut s = self.homes.lock();
        // Con un solo procesador también se mezclan, y así se prueba lo mismo.
        if s.most == 0 { s.most = std::thread::available_parallelism().map_or(1, usize::from).clamp(2, HOMES - 1); }
        if s.homes.is_empty() { s.homes.push(Home::new()); self.homes.n.store(1, SeqCst); }
        s.homes.len() <= s.most && s.homes[1..].iter().all(|h| h.load > 0)
    }
    /// Crea otro hilo. `start` recibe cuál es y lo que tiene que hacer.
    pub(crate) fn hire(&mut self, id: i64, start: impl FnOnce(i64, V) -> std::io::Result<JoinHandle<()>>) {
        let Some(work) = self.fetch(id) else { return };
        self.free(id);
        let mut s = self.homes.lock();
        let n = s.homes.len();
        s.homes.push(Home::new());
        match start(n as i64, work) {
            Ok(hand) => { s.hands.push(hand); self.homes.n.store(n + 1, SeqCst); }
            // El sistema no da más: con los que hay.
            Err(_) => { s.homes.pop(); s.most = n - 1; }
        }
    }
    /// Se la lleva el que menos tiene. Sin ninguno, se hace aquí.
    pub fn send(&mut self, id: i64) {
        let mut s = self.homes.lock();
        let to = (1..s.homes.len()).filter(|i| *i as i64 != self.home).min_by_key(|i| s.homes[*i].load);
        if let Some(to) = to { s.homes[to].load += 1; }
        drop(s);
        let (home, homes) = (self.home, self.homes.clone());
        let Some((to, slot)) = to.zip(self.slot(id)) else { self.wake(id); return };
        let f = Arc::new(Away { from: home, receipt: id, to: to as i64, id: AtomicI64::new(0) });
        (slot.away, slot.sent) = (Some(f.clone()), true);
        let work = slot.work.take().expect("trabajo de la tarea");
        homes.post(to as i64, Post::Do(f, work));
    }
    /// Al salir de la región: una que hace otro hilo no se suelta hasta que él la deja. Si mientras hay que soltar otra parada, da
    /// cuál y se vuelve a llamar: dos hilos se pueden estar esperando el uno al otro. 0: ya está.
    pub fn settle(&mut self, id: i64, flush: impl FnOnce()) -> i64 {
        if !self.slot(id).is_some_and(|s| s.sent && s.state == 1) { return 0; }
        flush();
        loop {
            self.read();
            if !self.slot(id).is_some_and(|s| s.sent && s.state == 1) { return 0; }
            if let Some(other) = self.quit() { return other; }
            if !self.wait(None) { return 0; }
        }
    }
    /// Acaba el último `task.Run` del programa: los hilos ya no tienen nada, y se van.
    fn retire(&mut self) {
        let n = self.homes.n.load(SeqCst);
        if n == 0 { return; }
        for i in 1..n { self.homes.post(i as i64, Post::Leave); }
        let hands = std::mem::take(&mut self.homes.lock().hands);
        for h in hands { let _ = h.join(); }
        self.homes.n.store(0, SeqCst);
        *self.homes.lock() = State::default();
    }
    /// Este hilo lo deja a medias: nada de lo suyo se recorre.
    pub fn leave(&mut self) { for s in &mut self.slots { std::mem::forget(s.work.take()); } }
    /// El programa ha fallado: los demás hilos lo dejan, y no queda ninguna tarea. Da lo que falló en otro, si fue antes.
    pub fn abandon(&mut self) -> Option<Failure> {
        self.homes.halt.store(true, SeqCst);
        for h in &self.homes.lock().homes { if let Some(x) = &h.polling { let _ = x.send(&[0]); } h.bell.notify_all(); }
        let failed = self.homes.lock().failed.take();
        let hands = std::mem::take(&mut self.homes.lock().hands);
        for h in hands { let _ = h.join(); }
        self.homes.n.store(0, SeqCst);
        // Un trabajo a medias puede apuntar a otro: no se recorren.
        std::mem::forget(std::mem::take(&mut *self.homes.lock()));
        for s in &mut self.slots { std::mem::forget(s.work.take()); }
        self.homes.halt.store(false, SeqCst);
        (self.slots, self.free, self.levels, self.quits) = Default::default();
        failed
    }
}
impl Home { fn new() -> Self { Home { posts: VecDeque::new(), bell: Arc::default(), idle: false, polling: None, leave: false, load: 0 } } }

fn shaker() -> Arc<UdpSocket> {
    let x = UdpSocket::bind("127.0.0.1:0").and_then(|x| { x.connect(x.local_addr()?)?; x.set_nonblocking(true)?; Ok(x) });
    Arc::new(x.expect("el sistema no da más conexiones"))
}
#[cfg(unix)]
fn raw(x: &UdpSocket) -> Raw { std::os::fd::AsRawFd::as_raw_fd(x) }
#[cfg(windows)]
fn raw(x: &UdpSocket) -> Raw { std::os::windows::io::AsRawSocket::as_raw_socket(x) }
