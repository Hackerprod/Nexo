//! Conexiones TCP para el intérprete. `rt/nx_net.h` hace lo mismo en C.
use crate::rt::code;
use crate::tls::{self, Tls};
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

#[cfg(unix)]
pub type Raw = std::os::fd::RawFd;
#[cfg(windows)]
pub type Raw = std::os::windows::io::RawSocket;

/// Cuáles pueden seguir: a leer o, con `true`, a escribir. Espera hasta que haya alguna, ese tiempo como mucho.
pub fn poll(all: &[(Raw, bool)], most: Option<Duration>) -> Vec<bool> {
    #[repr(C)]
    struct Entry { fd: Raw, events: i16, got: i16 }
    #[cfg(windows)]
    const IN_OUT: (i16, i16) = (0x0300, 0x0010);
    #[cfg(not(windows))]
    const IN_OUT: (i16, i16) = (0x0001, 0x0004);
    #[cfg(windows)]
    #[link(name = "ws2_32")]
    unsafe extern "system" { fn WSAPoll(list: *mut Entry, n: u32, ms: i32) -> i32; }
    #[cfg(all(unix, not(target_os = "macos")))]
    unsafe extern "C" { #[link_name = "poll"] fn wait(list: *mut Entry, n: std::ffi::c_ulong, ms: i32) -> i32; }
    #[cfg(target_os = "macos")]
    unsafe extern "C" { #[link_name = "poll"] fn wait(list: *mut Entry, n: u32, ms: i32) -> i32; }
    let mut list: Vec<_> = all.iter().map(|(fd, write)| Entry { fd: *fd, events: if *write { IN_OUT.1 } else { IN_OUT.0 }, got: 0 }).collect();
    // Hacia arriba: despertar un poco antes sería dar vueltas en balde.
    let ms = most.map_or(-1, |d| d.as_micros().div_ceil(1000).min(60_000) as i32);
    if list.is_empty() { std::thread::sleep(Duration::from_millis(ms.max(0) as u64)); return vec![]; }
    // SAFETY: `list` vive durante la llamada, y el sistema solo cambia `got`.
    let n = unsafe {
        #[cfg(windows)] { WSAPoll(list.as_mut_ptr(), list.len() as u32, ms) }
        #[cfg(unix)] { wait(list.as_mut_ptr(), list.len() as _, ms) }
    };
    list.iter().map(|e| n > 0 && e.got != 0).collect()
}

pub enum Socket { Listener(TcpListener, Vec<(TcpStream, String, Instant)>, Option<tls::Keys>), Stream(Box<Stream>) }

pub struct Stream {
    tcp: TcpStream,
    /// Bytes recibidos y sin entregar: `buffer[at..]`.
    buffer: Vec<u8>,
    at: usize,
    /// Lo que va juntando `take`, hasta que `taken` lo entrega.
    body: Vec<u8>,
    /// Máximo de cada operación, en milisegundos; 0 = sin máximo.
    timeout: u64,
    /// Momento en que tiene que haber acabado todo.
    limit: Option<Instant>,
    /// Para tareas: en vez de esperar, contesta `LATER`, y se vuelve a llamar igual cuando se pueda.
    later: bool,
    /// De la operación que quedó a medias: cuándo acaba su tiempo y lo que lleva hecho.
    due: Option<Instant>,
    mid: usize,
    /// Si va cifrada.
    tls: Option<Tls>,
}

/// Tope para no aceptar esperas que se salen del reloj: unos 30 años.
const MAX_WAIT: i64 = 1 << 40;
const CHUNK: usize = 16384;

fn failure(e: &std::io::Error) -> i64 {
    match e.kind() {
        ErrorKind::ConnectionRefused => code::REFUSED,
        ErrorKind::TimedOut | ErrorKind::WouldBlock => code::TIMEOUT,
        ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted | ErrorKind::BrokenPipe | ErrorKind::NotConnected => code::CUT,
        ErrorKind::AddrInUse => code::PORT_IN_USE,
        ErrorKind::PermissionDenied => code::PORT_DENIED,
        ErrorKind::AddrNotAvailable => code::NOT_LOCAL,
        ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable => code::UNREACHABLE,
        _ => code::OTHER_NET,
    }
}

fn resolve(host: &str, port: i64) -> Result<Vec<SocketAddr>, i64> {
    let port = u16::try_from(port).map_err(|_| code::BAD_ADDRESS)?;
    let all: Vec<_> = (host, port).to_socket_addrs().map_err(|_| code::NO_HOST)?.collect();
    if all.is_empty() { Err(code::NO_HOST) } else { Ok(all) }
}

pub fn listen(host: &str, port: i64) -> Result<Socket, i64> {
    let all = resolve(host, port)?;
    let l = TcpListener::bind(&all[..]).map_err(|e| failure(&e))?;
    // `std` deja esperando a 128, y a los que llegan de golpe después se les hace esperar un segundo.
    #[cfg(unix)]
    {
        unsafe extern "C" { #[link_name = "listen"] fn again(socket: i32, waiting: i32) -> i32; }
        // SAFETY: es el descriptor de `l`, que sigue abierto; repetir `listen` solo cambia cuántos esperan.
        unsafe { again(std::os::fd::AsRawFd::as_raw_fd(&l), 4096); }
    }
    Ok(Socket::Listener(l, vec![], None))
}

/// Con `keys`, el certificado del puerto al que ha llegado, si habla cifrado.
fn stream(tcp: TcpStream, timeout: i64, keys: &Option<tls::Keys>) -> Socket {
    let _ = tcp.set_nodelay(true);
    let timeout = timeout.clamp(0, MAX_WAIT) as u64;
    Socket::Stream(Box::new(Stream { tcp, buffer: vec![], at: 0, body: vec![], timeout, limit: None, later: false, due: None, mid: 0, tls: keys.as_ref().map(Tls::called) }))
}

pub fn connect(host: &str, port: i64, timeout: i64) -> Result<Socket, i64> {
    let end = (timeout > 0).then(|| Instant::now() + Duration::from_millis(timeout.min(MAX_WAIT) as u64));
    let mut failed = code::OTHER_NET;
    for address in resolve(host, port)? {
        let made = match end {
            None => TcpStream::connect(address),
            Some(end) => match left(end) { None => return Err(code::TIMEOUT), Some(t) => TcpStream::connect_timeout(&address, t) },
        };
        match made { Ok(tcp) => return Ok(stream(tcp, timeout, &None)), Err(e) => failed = failure(&e) }
    }
    Err(failed)
}

fn left(end: Instant) -> Option<Duration> {
    end.checked_duration_since(Instant::now()).filter(|d| *d >= Duration::from_millis(1))
}

impl Socket {
    pub fn port(&self) -> i64 {
        let address = match self { Socket::Listener(l, ..) => l.local_addr(), Socket::Stream(s) => s.tcp.local_addr() };
        address.map_or(0, |a| i64::from(a.port()))
    }

    /// La conexión nueva y desde dónde llega.
    pub fn accept(&self, timeout: i64) -> Result<(Socket, String), i64> {
        let Socket::Listener(l, _, keys) = self else { return Err(code::OTHER_NET) };
        l.set_nonblocking(false).map_err(|e| failure(&e))?;
        loop {
            match l.accept() {
                Ok((tcp, from)) => return Ok((stream(tcp, timeout, keys), from.ip().to_string())),
                Err(e) if matches!(e.kind(), ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset | ErrorKind::Interrupted) => {}
                Err(e) => return Err(failure(&e)),
            }
        }
    }

    /// Como `accept`, pero espera a que la conexión ya haya enviado algo. Mantiene hasta `most`
    /// conexiones calladas y cierra las que pasan de `idle` ms: una sola no para a las demás.
    pub fn next(&mut self, timeout: i64, most: i64, idle: i64) -> Result<(Socket, String), i64> {
        let Socket::Listener(l, quiet, keys) = self else { return Err(code::OTHER_NET) };
        l.set_nonblocking(true).map_err(|e| failure(&e))?;
        let mut nap = 0;
        loop {
            while (quiet.len() as i64) < most.max(1) {
                match l.accept() {
                    Ok((tcp, from)) => {
                        if tcp.set_nonblocking(true).is_ok() { quiet.push((tcp, from.ip().to_string(), Instant::now())); }
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e) if matches!(e.kind(), ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset | ErrorKind::Interrupted) => {}
                    Err(e) => return Err(failure(&e)),
                }
            }
            if let Some(i) = quiet.iter().position(|(tcp, ..)| !matches!(tcp.peek(&mut [0]), Err(e) if e.kind() == ErrorKind::WouldBlock)) {
                let (tcp, from, _) = quiet.remove(i);
                tcp.set_nonblocking(false).map_err(|e| failure(&e))?;
                return Ok((stream(tcp, timeout, keys), from));
            }
            if idle > 0 { quiet.retain(|x| x.2.elapsed().as_millis() < idle as u128); }
            nap = (nap + 1).min(10);
            std::thread::sleep(Duration::from_millis(nap));
        }
    }

    /// Una conexión que ya ha llegado, o `LATER`. Es para tareas.
    pub fn admit(&self, timeout: i64) -> Result<(Socket, String), i64> {
        let Socket::Listener(l, _, keys) = self else { return Err(code::OTHER_NET) };
        l.set_nonblocking(true).map_err(|e| failure(&e))?;
        loop {
            match l.accept() {
                Ok((tcp, from)) => return Ok((stream(tcp, timeout, keys).calm()?, from.ip().to_string())),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Err(code::LATER),
                Err(e) if matches!(e.kind(), ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset | ErrorKind::Interrupted) => {}
                Err(e) => return Err(failure(&e)),
            }
        }
    }
    pub fn calm(mut self) -> Result<Socket, i64> { if let Some(s) = self.stream() { s.calm()?; } Ok(self) }
    pub fn identify(&mut self, certificates: &[u8], key: &[u8]) -> Result<(), i64> {
        let Socket::Listener(.., keys) = self else { return Err(code::OTHER_NET) };
        *keys = Some(tls::Keys::new(certificates, key)?);
        Ok(())
    }
    /// Lo que una tarea mira para saber cuándo seguir: leer o, si `write`, escribir. Para leer algo cifrado puede hacer
    /// falta enviar, y al revés.
    pub fn raw(&self, write: bool) -> (Raw, bool, Option<Instant>) {
        #[cfg(unix)]
        use std::os::fd::AsRawFd as _;
        #[cfg(windows)]
        use std::os::windows::io::AsRawSocket as _;
        #[cfg(unix)]
        macro_rules! raw { ($x:expr) => { $x.as_raw_fd() } }
        #[cfg(windows)]
        macro_rules! raw { ($x:expr) => { $x.as_raw_socket() } }
        match self {
            Socket::Listener(l, ..) => (raw!(l), write, None),
            Socket::Stream(s) => (raw!(s.tcp), s.tls.as_ref().filter(|t| !t.bye).map_or(write, |t| t.writing), s.due),
        }
    }

    pub fn stream(&mut self) -> Option<&mut Stream> {
        match self { Socket::Stream(s) => Some(s), Socket::Listener(..) => None }
    }
}

impl Stream {
    /// `timeout`: para cada operación. `limit`: para todas las que vengan, juntas. 0 = sin máximo.
    pub fn set_times(&mut self, timeout: i64, limit: i64) {
        self.timeout = timeout.clamp(0, MAX_WAIT) as u64;
        self.limit = (limit > 0).then(|| Instant::now() + Duration::from_millis(limit.min(MAX_WAIT) as u64));
    }

    /// Desde ahora es de una tarea: nada espera aquí.
    pub fn calm(&mut self) -> Result<(), i64> { self.later = true; self.tcp.set_nonblocking(true).map_err(|e| failure(&e)) }
    /// Tras cada operación: si no ha quedado a medias, no hay nada que recordar.
    fn settle<T>(&mut self, r: Result<T, i64>) -> Result<T, i64> {
        if !matches!(r, Err(code::LATER)) { self.due = None; self.mid = 0; }
        r
    }
    fn end(&self) -> Option<Instant> {
        if self.due.is_some() { return self.due; }
        let own = (self.timeout > 0).then(|| Instant::now() + Duration::from_millis(self.timeout));
        match (own, self.limit) { (Some(a), Some(b)) => Some(a.min(b)), (a, b) => a.or(b) }
    }

    /// Recibe más. `false` si el otro lado ya terminó.
    fn more(&mut self, end: Option<Instant>) -> Result<bool, i64> {
        if self.at == self.buffer.len() { self.buffer.clear(); self.at = 0; }
        let mut chunk = [0; CHUNK];
        // Tras despedirse solo se descarta lo que llegue.
        let n = if self.tls.as_ref().is_some_and(|t| !t.bye) { self.open(&mut chunk, end)? } else { self.fetch(&mut chunk, end)? };
        self.buffer.extend_from_slice(&chunk[..n]);
        Ok(n > 0)
    }
    /// Lo que llegue; 0 si el otro lado ya terminó.
    fn fetch(&mut self, chunk: &mut [u8; CHUNK], end: Option<Instant>) -> Result<usize, i64> {
        loop {
            if !self.later {
                let wait = match end { None => None, Some(end) => Some(left(end).ok_or(code::TIMEOUT)?) };
                self.tcp.set_read_timeout(wait).map_err(|e| failure(&e))?;
            }
            match self.tcp.read(chunk) {
                Ok(n) => return Ok(n),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if self.later && e.kind() == ErrorKind::WouldBlock => return Err(self.wait(end)),
                Err(e) => return Err(failure(&e)),
            }
        }
    }

    fn wait(&mut self, end: Option<Instant>) -> i64 {
        if end.is_some_and(|end| Instant::now() >= end) { return code::TIMEOUT; }
        self.due = end;
        code::LATER
    }
    /// ¿Hay algo que leer ya? `false` si el otro lado terminó.
    pub fn peek(&mut self) -> Result<bool, i64> {
        if self.at < self.buffer.len() { return self.settle(Ok(true)); }
        let end = self.end();
        let r = self.more(end);
        self.settle(r)
    }
    /// Descarta lo que haya llegado. `false` si el otro lado terminó.
    pub fn drain(&mut self) -> Result<bool, i64> {
        self.at = self.buffer.len();
        let r = self.peek();
        self.at = self.buffer.len();
        r
    }
    pub fn shut_write(&mut self) -> Result<(), i64> { self.part(); self.tcp.shutdown(Shutdown::Write).map_err(|_| code::CUT) }

    /// Una línea sin su salto (LF o CRLF), de `max` bytes como mucho. `None` si ya no hay más.
    pub fn read_line(&mut self, max: i64) -> Result<Option<String>, i64> { let r = self.line(max); self.settle(r) }
    fn line(&mut self, max: i64) -> Result<Option<String>, i64> {
        let max = usize::try_from(max).unwrap_or(0);
        let end = self.end();
        // `mid`: lo ya mirado, sin salto.
        let mut seen = self.mid;
        let (line, next) = loop {
            let have = &self.buffer[self.at..];
            if let Some(n) = have[seen..].iter().position(|b| *b == b'\n') { break (seen + n, seen + n + 1); }
            seen = have.len();
            // Con un byte de margen para el CR.
            if seen > max.saturating_add(1) { return Err(code::TOO_LONG); }
            self.mid = seen;
            if !self.more(end)? {
                if seen == 0 { return Ok(None); }
                break (seen, seen);
            }
        };
        let mut text = &self.buffer[self.at..self.at + line];
        if next > line { text = text.strip_suffix(b"\r").unwrap_or(text); }
        if text.len() > max { return Err(code::TOO_LONG); }
        let text = String::from_utf8(text.to_vec()).map_err(|_| code::NOT_UTF8);
        self.at += next;
        text.map(Some)
    }

    /// Junta `n` bytes justos o, con `n` negativo, todos hasta el final. El total no pasa de `max`.
    pub fn take(&mut self, n: i64, max: i64) -> Result<(), i64> { let r = self.gather(n, max); self.settle(r) }
    fn gather(&mut self, n: i64, max: i64) -> Result<(), i64> {
        let room = usize::try_from(max).unwrap_or(0).saturating_sub(self.body.len());
        // `mid`: lo ya juntado de estos bytes.
        let mut want = usize::try_from(n).ok().map(|n| n - self.mid);
        if want.is_some_and(|n| n > room) { return Err(code::TOO_LONG); }
        let end = self.end();
        let mut room = room;
        loop {
            let have = self.buffer.len() - self.at;
            let now = want.map_or(have, |n| n.min(have));
            if now > room { return Err(code::TOO_LONG); }
            self.body.extend_from_slice(&self.buffer[self.at..self.at + now]);
            self.at += now;
            self.mid += now;
            room -= now;
            if let Some(n) = &mut want { *n -= now; if *n == 0 { return Ok(()); } }
            if !self.more(end)? { return if want.is_none() { Ok(()) } else { Err(code::CUT) }; }
        }
    }

    pub fn taken(&mut self) -> Result<String, i64> {
        String::from_utf8(std::mem::take(&mut self.body)).map_err(|_| code::NOT_UTF8)
    }

    /// Lo que haya llegado, como mucho `max` bytes; espera si no hay nada. `None` si el otro lado terminó.
    pub fn some(&mut self, max: i64) -> Result<Option<Vec<u8>>, i64> {
        if !self.peek()? { return Ok(None); }
        let n = usize::try_from(max).unwrap_or(0).clamp(1, self.buffer.len() - self.at);
        self.at += n;
        Ok(Some(self.buffer[self.at - n..self.at].to_vec()))
    }

    pub fn write(&mut self, bytes: &[u8]) -> Result<(), i64> { let r = self.push(bytes); self.settle(r) }
    fn push(&mut self, text: &[u8]) -> Result<(), i64> {
        let end = self.end();
        if self.tls.is_none() {
            let mut at = self.mid;
            let r = self.send(text, &mut at, end);
            self.mid = at;
            return r;
        }
        // `mid`: lo ya cifrado.
        loop {
            self.shake(end)?;
            self.flush(end)?;
            if self.mid >= text.len() { return Ok(()); }
            let part = &text[self.mid..text.len().min(self.mid + tls::MOST)];
            self.tls.as_mut().expect("cifrada").seal(part)?;
            self.mid += part.len();
        }
    }
    /// Envía `text[*at..]`.
    fn send(&mut self, text: &[u8], at: &mut usize, end: Option<Instant>) -> Result<(), i64> {
        while *at < text.len() {
            if !self.later {
                let wait = match end { None => None, Some(end) => Some(left(end).ok_or(code::TIMEOUT)?) };
                self.tcp.set_write_timeout(wait).map_err(|e| failure(&e))?;
            }
            match self.tcp.write(&text[*at..]) {
                Ok(0) => return Err(code::CUT),
                Ok(n) => *at += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if self.later && e.kind() == ErrorKind::WouldBlock => return Err(self.wait(end)),
                Err(e) => return Err(failure(&e)),
            }
        }
        Ok(())
    }

    /// Cifra la conexión que se ha abierto: nadie más que `host` puede contestar.
    pub fn secure(&mut self, host: &str, roots: Option<&[u8]>) -> Result<(), i64> {
        // Lo que ya hubiera llegado sin cifrar no puede pasar por cifrado.
        if self.tls.is_some() || self.at < self.buffer.len() { return Err(code::TLS_REFUSED); }
        self.tls = Some(Tls::calling(host, roots)?);
        Ok(())
    }
    pub fn agree(&mut self) -> Result<(), i64> {
        if self.tls.is_none() { return Err(code::TLS_REFUSED); }
        let end = self.end();
        let r = self.shake(end);
        self.settle(r)
    }
    fn flush(&mut self, end: Option<Instant>) -> Result<(), i64> {
        let mut out = std::mem::take(&mut self.tls.as_mut().expect("cifrada").out);
        let mut at = 0;
        let r = self.send(&out, &mut at, end);
        out.drain(..at);
        let t = self.tls.as_mut().expect("cifrada");
        (t.writing, t.out) = (r == Err(code::LATER), out);
        r
    }
    /// Trae algo cifrado. Que corten sin despedirse no es un final: puede faltar algo.
    fn pull(&mut self, end: Option<Instant>) -> Result<(), i64> {
        let mut chunk = [0; CHUNK];
        let n = self.fetch(&mut chunk, end)?;
        if n == 0 { return Err(code::CUT); }
        self.tls.as_mut().expect("cifrada").feed(&chunk[..n]);
        Ok(())
    }
    /// Se ponen de acuerdo en el cifrado, si aún no lo están.
    fn shake(&mut self, end: Option<Instant>) -> Result<(), i64> {
        loop {
            let t = self.tls.as_mut().expect("cifrada");
            if let Some(e) = t.failed { return Err(e); }
            if t.ready { return Ok(()); }
            let done = t.shake();
            let sent = self.flush(end);
            let done = done?;
            sent?;
            if !done { self.pull(end)?; }
        }
    }
    /// Descifra algo: cuántos bytes, 0 si el otro lado acabó.
    fn open(&mut self, to: &mut [u8; CHUNK], end: Option<Instant>) -> Result<usize, i64> {
        loop {
            self.shake(end)?;
            let t = self.tls.as_mut().expect("cifrada");
            let n = t.open(to)?;
            if n > 0 || t.closed { return Ok(n); }
            if t.ready { self.flush(end)?; self.pull(end)?; }
        }
    }
    /// Se despide, sin esperar. No si algo quedó a medio enviar: el otro lado tiene que notar que falta.
    fn part(&mut self) {
        let Some(t) = &mut self.tls else { return };
        if t.bye { return; }
        let whole = t.out.is_empty() && self.mid == 0;
        if whole { t.say_goodbye(); }
        t.bye = true;
        let out = std::mem::take(&mut t.out);
        if !out.is_empty() && (whole || t.failed.is_some()) && self.tcp.set_nonblocking(true).is_ok() {
            let _ = self.tcp.write(&out);
            if !self.later { let _ = self.tcp.set_nonblocking(false); }
        }
    }

    /// Avisa de que no se escribe más y descarta un rato lo que quede por llegar, para que
    /// el otro lado reciba la respuesta aunque siguiera enviando.
    pub fn finish(&mut self) {
        self.part();
        if self.tcp.shutdown(Shutdown::Write).is_err() { return; }
        let end = Some(Instant::now() + Duration::from_millis(500));
        let mut left = 64;
        while left > 0 && matches!(self.more(end), Ok(true)) { self.at = self.buffer.len(); left -= 1; }
    }
}
impl Drop for Stream { fn drop(&mut self) { self.part(); } }
