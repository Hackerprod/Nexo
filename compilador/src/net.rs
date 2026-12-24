//! Conexiones TCP para el intérprete: lo que solo sabe hacer el sistema, y el cifrado. Nada de esto espera, salvo buscar un nombre,
//! conectar y las dos esperas. Los plazos, las líneas y lo demás, en `std/net.n`. `rt/nx_net.h` hace lo mismo en C.
use crate::rt::code;
use crate::tls::{self, Tls};
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::time::Duration;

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

pub enum Socket { Listener(TcpListener, Option<tls::Keys>), Stream(Box<Stream>) }

pub struct Stream {
    tcp: TcpStream,
    /// Un texto a medio enviar: al cerrar, el otro lado tiene que notarlo.
    cut: bool,
    /// Si va cifrada.
    tls: Option<Tls>,
}

const CHUNK: usize = 16384;

fn failure(e: &std::io::Error) -> i64 {
    match e.kind() {
        ErrorKind::WouldBlock | ErrorKind::Interrupted => code::LATER,
        ErrorKind::ConnectionRefused => code::REFUSED,
        ErrorKind::TimedOut => code::TIMEOUT,
        ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted | ErrorKind::BrokenPipe | ErrorKind::NotConnected => code::CUT,
        ErrorKind::AddrInUse => code::PORT_IN_USE,
        ErrorKind::PermissionDenied => code::PORT_DENIED,
        ErrorKind::AddrNotAvailable => code::NOT_LOCAL,
        ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable => code::UNREACHABLE,
        _ => code::OTHER_NET,
    }
}

/// Las direcciones de un equipo, con números y una por línea.
pub fn find(host: &str) -> Result<String, i64> {
    let all = (host, 0).to_socket_addrs().map_err(|_| code::NO_HOST)?;
    let text = all.fold(String::new(), |t, a| t + &match a { SocketAddr::V6(x) if x.scope_id() != 0 => format!("{}%{}", x.ip(), x.scope_id()), a => a.ip().to_string() } + "\n");
    if text.is_empty() { Err(code::NO_HOST) } else { Ok(text) }
}
/// `ip` es una de las que da `find`.
fn numeric(ip: &str, port: i64) -> Result<SocketAddr, i64> {
    let port = u16::try_from(port).map_err(|_| code::BAD_ADDRESS)?;
    if !ip.contains('%') { return ip.parse().map(|ip| SocketAddr::new(ip, port)).map_err(|_| code::BAD_ADDRESS); }
    (ip, port).to_socket_addrs().ok().and_then(|mut all| all.next()).ok_or(code::BAD_ADDRESS)
}

pub fn listen(ip: &str, port: i64) -> Result<Socket, i64> {
    let l = TcpListener::bind(numeric(ip, port)?).map_err(|e| failure(&e))?;
    // `std` deja esperando a 128, y a los que llegan de golpe después se les hace esperar un segundo.
    #[cfg(unix)]
    {
        unsafe extern "C" { #[link_name = "listen"] fn again(socket: i32, waiting: i32) -> i32; }
        // SAFETY: es el descriptor de `l`, que sigue abierto; repetir `listen` solo cambia cuántos esperan.
        unsafe { again(std::os::fd::AsRawFd::as_raw_fd(&l), 4096); }
    }
    l.set_nonblocking(true).map_err(|e| failure(&e))?;
    Ok(Socket::Listener(l, None))
}

fn stream(tcp: TcpStream, tls: Option<Tls>) -> Result<Socket, i64> {
    let _ = tcp.set_nodelay(true);
    tcp.set_nonblocking(true).map_err(|e| failure(&e))?;
    Ok(Socket::Stream(Box::new(Stream { tcp, cut: false, tls })))
}

/// Aquí sí se espera a conectar, `ms` como mucho o, con 0, lo que tarde: el ejecutable tiene otra forma, y el intérprete, no.
pub fn open(ip: &str, port: i64, ms: i64) -> Result<Socket, i64> {
    let to = numeric(ip, port)?;
    let tcp = if ms > 0 { TcpStream::connect_timeout(&to, Duration::from_millis(ms as u64)) } else { TcpStream::connect(to) };
    stream(tcp.map_err(|e| failure(&e))?, None)
}

impl Socket {
    pub fn port(&self) -> i64 {
        let address = match self { Socket::Listener(l, ..) => l.local_addr(), Socket::Stream(s) => s.tcp.local_addr() };
        address.map_or(0, |a| i64::from(a.port()))
    }

    /// Una conexión que ya ha llegado, y desde dónde.
    pub fn accept(&self) -> Result<(Socket, String), i64> {
        let Socket::Listener(l, keys) = self else { return Err(code::OTHER_NET) };
        match l.accept() {
            Ok((tcp, from)) => Ok((stream(tcp, keys.as_ref().map(Tls::called))?, from.ip().to_string())),
            Err(e) if matches!(e.kind(), ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset) => Err(code::LATER),
            Err(e) => Err(failure(&e)),
        }
    }
    pub fn identify(&mut self, certificates: &[u8], key: &[u8]) -> Result<(), i64> {
        let Socket::Listener(_, keys) = self else { return Err(code::OTHER_NET) };
        *keys = Some(tls::Keys::new(certificates, key)?);
        Ok(())
    }
    /// Lo que se mira para saber cuándo seguir: leer o, si `write`, escribir. Para leer algo cifrado puede hacer
    /// falta enviar, y al revés.
    pub fn raw(&self, write: bool) -> (Raw, bool) {
        #[cfg(unix)]
        use std::os::fd::AsRawFd as _;
        #[cfg(windows)]
        use std::os::windows::io::AsRawSocket as _;
        #[cfg(unix)]
        macro_rules! raw { ($x:expr) => { $x.as_raw_fd() } }
        #[cfg(windows)]
        macro_rules! raw { ($x:expr) => { $x.as_raw_socket() } }
        match self {
            Socket::Listener(l, ..) => (raw!(l), write),
            Socket::Stream(s) => (raw!(s.tcp), s.tls.as_ref().filter(|t| !t.bye).map_or(write, |t| t.writing)),
        }
    }

    pub fn stream(&mut self) -> Option<&mut Stream> {
        match self { Socket::Stream(s) => Some(s), Socket::Listener(..) => None }
    }
}

impl Stream {
    /// Pone al final de `out` lo que haya llegado, y dice cuánto: 0 si el otro lado ya terminó.
    pub fn receive(&mut self, out: &mut Vec<u8>) -> Result<i64, i64> {
        let mut chunk = [0; CHUNK];
        // Tras despedirse solo se descarta lo que llegue.
        let n = if self.tls.as_ref().is_some_and(|t| !t.bye) { self.decipher(&mut chunk)? } else { self.tcp.read(&mut chunk).map_err(|e| failure(&e))? };
        out.extend_from_slice(&chunk[..n]);
        Ok(n as i64)
    }
    /// Envía lo que admita el sistema de `text[from..]`, y dice cuánto. 0 es que ya ha salido todo.
    pub fn send(&mut self, text: &[u8], from: i64) -> Result<i64, i64> {
        let part = usize::try_from(from).ok().and_then(|from| text.get(from..)).ok_or(code::OTHER_NET)?;
        if self.tls.is_none() {
            if part.is_empty() { return Ok(0); }
            return match self.tcp.write(part) { Ok(0) => Err(code::CUT), Ok(n) => Ok(n as i64), Err(e) => Err(failure(&e)) };
        }
        self.agree()?;
        self.flush()?;
        let now = &part[..part.len().min(tls::MOST)];
        if !now.is_empty() { self.tls.as_mut().expect("cifrada").seal(now)?; }
        self.cut = now.len() < part.len();
        Ok(now.len() as i64)
    }
    /// Avisa de que no se escribe más.
    pub fn shut_write(&mut self) -> Result<(), i64> { self.part(); self.tcp.shutdown(Shutdown::Write).map_err(|_| code::CUT) }

    /// Cifra la conexión que se ha abierto: nadie más que `host` puede contestar.
    pub fn secure(&mut self, host: &str, roots: Option<&[u8]>) -> Result<(), i64> {
        if self.tls.is_some() { return Err(code::TLS_REFUSED); }
        self.tls = Some(Tls::calling(host, roots)?);
        Ok(())
    }
    fn flush(&mut self) -> Result<(), i64> {
        let t = self.tls.as_mut().expect("cifrada");
        t.writing = false;
        while !t.out.is_empty() {
            match self.tcp.write(&t.out) {
                Ok(0) => return Err(code::CUT),
                Ok(n) => { t.out.drain(..n); }
                Err(e) => { let e = failure(&e); t.writing = e == code::LATER; return Err(e); }
            }
        }
        Ok(())
    }
    /// Trae algo cifrado. Que corten sin despedirse no es un final: puede faltar algo.
    fn pull(&mut self) -> Result<(), i64> {
        let mut chunk = [0; CHUNK];
        let n = self.tcp.read(&mut chunk).map_err(|e| failure(&e))?;
        if n == 0 { return Err(code::CUT); }
        self.tls.as_mut().expect("cifrada").feed(&chunk[..n]);
        Ok(())
    }
    /// Se ponen de acuerdo en el cifrado, si aún no lo están.
    pub fn agree(&mut self) -> Result<(), i64> {
        loop {
            let t = self.tls.as_mut().ok_or(code::TLS_REFUSED)?;
            if let Some(e) = t.failed { return Err(e); }
            if t.ready { return Ok(()); }
            let done = t.shake();
            let sent = self.flush();
            let done = done?;
            sent?;
            if !done { self.pull()?; }
        }
    }
    /// Descifra algo: cuántos bytes, 0 si el otro lado acabó.
    fn decipher(&mut self, to: &mut [u8; CHUNK]) -> Result<usize, i64> {
        loop {
            self.agree()?;
            let t = self.tls.as_mut().expect("cifrada");
            let n = t.open(to)?;
            if n > 0 || t.closed { return Ok(n); }
            if t.ready { self.flush()?; self.pull()?; }
        }
    }
    /// Se despide, sin esperar. No si algo quedó a medio enviar: el otro lado tiene que notar que falta.
    fn part(&mut self) {
        let Some(t) = &mut self.tls else { return };
        if t.bye { return; }
        let whole = t.out.is_empty() && !self.cut;
        if whole { t.say_goodbye(); }
        t.bye = true;
        let out = std::mem::take(&mut t.out);
        if !out.is_empty() && (whole || t.failed.is_some()) { let _ = self.tcp.write(&out); }
    }
}
impl Drop for Stream { fn drop(&mut self) { self.part(); } }
