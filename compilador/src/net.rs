//! Conexiones TCP para el intérprete. `rt/nx_net.h` hace lo mismo en C.
use crate::rt::code;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

pub enum Socket { Listener(TcpListener, Vec<(TcpStream, String, Instant)>), Stream(Box<Stream>) }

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
    TcpListener::bind(&all[..]).map(|l| Socket::Listener(l, vec![])).map_err(|e| failure(&e))
}

fn stream(tcp: TcpStream, timeout: i64) -> Socket {
    let _ = tcp.set_nodelay(true);
    let timeout = timeout.clamp(0, MAX_WAIT) as u64;
    Socket::Stream(Box::new(Stream { tcp, buffer: vec![], at: 0, body: vec![], timeout, limit: None }))
}

pub fn connect(host: &str, port: i64, timeout: i64) -> Result<Socket, i64> {
    let end = (timeout > 0).then(|| Instant::now() + Duration::from_millis(timeout.min(MAX_WAIT) as u64));
    let mut failed = code::OTHER_NET;
    for address in resolve(host, port)? {
        let made = match end {
            None => TcpStream::connect(address),
            Some(end) => match left(end) { None => return Err(code::TIMEOUT), Some(t) => TcpStream::connect_timeout(&address, t) },
        };
        match made { Ok(tcp) => return Ok(stream(tcp, timeout)), Err(e) => failed = failure(&e) }
    }
    Err(failed)
}

fn left(end: Instant) -> Option<Duration> {
    end.checked_duration_since(Instant::now()).filter(|d| *d >= Duration::from_millis(1))
}

impl Socket {
    pub fn port(&self) -> i64 {
        let address = match self { Socket::Listener(l, _) => l.local_addr(), Socket::Stream(s) => s.tcp.local_addr() };
        address.map_or(0, |a| i64::from(a.port()))
    }

    /// La conexión nueva y desde dónde llega.
    pub fn accept(&self, timeout: i64) -> Result<(Socket, String), i64> {
        let Socket::Listener(l, _) = self else { return Err(code::OTHER_NET) };
        l.set_nonblocking(false).map_err(|e| failure(&e))?;
        loop {
            match l.accept() {
                Ok((tcp, from)) => return Ok((stream(tcp, timeout), from.ip().to_string())),
                Err(e) if matches!(e.kind(), ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset | ErrorKind::Interrupted) => {}
                Err(e) => return Err(failure(&e)),
            }
        }
    }

    /// Como `accept`, pero espera a que la conexión ya haya enviado algo. Mantiene hasta `most`
    /// conexiones calladas y cierra las que pasan de `idle` ms: una sola no para a las demás.
    pub fn next(&mut self, timeout: i64, most: i64, idle: i64) -> Result<(Socket, String), i64> {
        let Socket::Listener(l, quiet) = self else { return Err(code::OTHER_NET) };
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
                return Ok((stream(tcp, timeout), from));
            }
            if idle > 0 { quiet.retain(|x| x.2.elapsed().as_millis() < idle as u128); }
            nap = (nap + 1).min(10);
            std::thread::sleep(Duration::from_millis(nap));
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

    fn end(&self) -> Option<Instant> {
        let own = (self.timeout > 0).then(|| Instant::now() + Duration::from_millis(self.timeout));
        match (own, self.limit) { (Some(a), Some(b)) => Some(a.min(b)), (a, b) => a.or(b) }
    }

    /// Recibe más. `false` si el otro lado ya terminó.
    fn more(&mut self, end: Option<Instant>) -> Result<bool, i64> {
        if self.at == self.buffer.len() { self.buffer.clear(); self.at = 0; }
        let mut chunk = [0; CHUNK];
        loop {
            let wait = match end { None => None, Some(end) => Some(left(end).ok_or(code::TIMEOUT)?) };
            self.tcp.set_read_timeout(wait).map_err(|e| failure(&e))?;
            match self.tcp.read(&mut chunk) {
                Ok(n) => { self.buffer.extend_from_slice(&chunk[..n]); return Ok(n > 0); }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(failure(&e)),
            }
        }
    }

    /// Una línea sin su salto (LF o CRLF), de `max` bytes como mucho. `None` si ya no hay más.
    pub fn read_line(&mut self, max: i64) -> Result<Option<String>, i64> {
        let max = usize::try_from(max).unwrap_or(0);
        let end = self.end();
        let mut seen = 0;
        let (line, next) = loop {
            let have = &self.buffer[self.at..];
            if let Some(n) = have[seen..].iter().position(|b| *b == b'\n') { break (seen + n, seen + n + 1); }
            seen = have.len();
            // Con un byte de margen para el CR.
            if seen > max.saturating_add(1) { return Err(code::TOO_LONG); }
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
    pub fn take(&mut self, n: i64, max: i64) -> Result<(), i64> {
        let room = usize::try_from(max).unwrap_or(0).saturating_sub(self.body.len());
        let mut want = usize::try_from(n).ok();
        if want.is_some_and(|n| n > room) { return Err(code::TOO_LONG); }
        let end = self.end();
        let mut room = room;
        loop {
            let have = self.buffer.len() - self.at;
            let now = want.map_or(have, |n| n.min(have));
            if now > room { return Err(code::TOO_LONG); }
            self.body.extend_from_slice(&self.buffer[self.at..self.at + now]);
            self.at += now;
            room -= now;
            if let Some(n) = &mut want { *n -= now; if *n == 0 { return Ok(()); } }
            if !self.more(end)? { return if want.is_none() { Ok(()) } else { Err(code::CUT) }; }
        }
    }

    pub fn taken(&mut self) -> Result<String, i64> {
        String::from_utf8(std::mem::take(&mut self.body)).map_err(|_| code::NOT_UTF8)
    }

    pub fn write(&mut self, text: &str) -> Result<(), i64> {
        let end = self.end();
        let mut rest = text.as_bytes();
        while !rest.is_empty() {
            let wait = match end { None => None, Some(end) => Some(left(end).ok_or(code::TIMEOUT)?) };
            self.tcp.set_write_timeout(wait).map_err(|e| failure(&e))?;
            match self.tcp.write(rest) {
                Ok(0) => return Err(code::CUT),
                Ok(n) => rest = &rest[n..],
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(failure(&e)),
            }
        }
        Ok(())
    }

    /// Avisa de que no se escribe más y descarta un rato lo que quede por llegar, para que
    /// el otro lado reciba la respuesta aunque siguiera enviando.
    pub fn finish(&mut self) {
        if self.tcp.shutdown(Shutdown::Write).is_err() { return; }
        let end = Some(Instant::now() + Duration::from_millis(500));
        let mut left = 64;
        while left > 0 && matches!(self.more(end), Ok(true)) { self.at = self.buffer.len(); left -= 1; }
    }
}
