//! Otros programas, para el intérprete: lanzarlos, esperar a que acaben y leer lo que escriben. `rt/nx_process.h` hace lo mismo en C.
use std::ffi::OsString;
use std::io::{self, Read};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

pub struct Process {
    child: Child,
    ended: Option<i64>,
    /// Lo que escribe, con 1 si es de la salida y 2 si es de errores. Lo lee un hilo por cada una: ninguna para a la otra.
    from: Receiver<(i64, io::Result<Vec<u8>>)>,
}

/// `io`: entrada, salida y errores, con dos bits cada una. 0, la hereda; 1, vacía; 2, la lee quien lo lanza.
pub fn start(words: &[OsString], vars: &[(OsString, OsString)], dir: Option<OsString>, how: i64) -> io::Result<Process> {
    let kind = |at: i64| match how >> (at * 2) & 3 { 0 => Stdio::inherit(), 2 if at > 0 => Stdio::piped(), _ => Stdio::null() };
    let mut c = Command::new(&words[0]);
    c.args(&words[1..]).envs(vars.iter().map(|x| (&x.0, &x.1))).stdin(kind(0)).stdout(kind(1)).stderr(kind(2));
    if let Some(d) = dir { c.current_dir(d); }
    let mut child = c.spawn()?;
    let (to, from) = channel();
    if let Some(x) = child.stdout.take() { follow(1, x, to.clone()); }
    if let Some(x) = child.stderr.take() { follow(2, x, to); }
    Ok(Process { child, ended: None, from })
}
fn follow(which: i64, mut from: impl Read + Send + 'static, to: Sender<(i64, io::Result<Vec<u8>>)>) {
    std::thread::spawn(move || loop {
        let mut part = vec![0; 1 << 16];
        let got = match from.read(&mut part) { Err(e) if e.kind() == io::ErrorKind::Interrupted => continue, Ok(0) => return, Ok(n) => { part.truncate(n); Ok(part) } Err(e) => Err(e) };
        let failed = got.is_err();
        if to.send((which, got)).is_err() || failed { return; }
    });
}
fn number(s: ExitStatus) -> i64 {
    #[cfg(unix)]
    if let Some(n) = std::os::unix::process::ExitStatusExt::signal(&s) { return -i64::from(n); }
    // En Windows es un número sin signo.
    s.code().map_or(0, |c| if cfg!(windows) { i64::from(c as u32) } else { i64::from(c) })
}

impl Process {
    pub fn id(&self) -> i64 { i64::from(self.child.id()) }
    /// El código con que acabó, o `None` si pasan `ms` antes. Con `ms` negativo espera lo que haga falta.
    pub fn wait(&mut self, ms: i64) -> io::Result<Option<i64>> {
        if self.ended.is_some() { return Ok(self.ended); }
        if ms < 0 { self.ended = Some(number(self.child.wait()?)); return Ok(self.ended); }
        let until = Instant::now().checked_add(Duration::from_millis(ms as u64));
        loop {
            if let Some(s) = self.child.try_wait()? { self.ended = Some(number(s)); return Ok(self.ended); }
            if until.is_some_and(|u| Instant::now() >= u) { return Ok(None); }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    /// Lo siguiente que escriba, y de cuál; 0 cuando ya no va a escribir más, y 3 si pasan `ms` antes. Con `ms` negativo espera lo que haga falta.
    pub fn read(&mut self, ms: i64) -> io::Result<(i64, Vec<u8>)> {
        let got = if ms < 0 { self.from.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { self.from.recv_timeout(Duration::from_millis(ms.min(1_000_000_000) as u64)) };
        match got { Ok((which, part)) => Ok((which, part?)), Err(RecvTimeoutError::Disconnected) => Ok((0, vec![])), Err(RecvTimeoutError::Timeout) => Ok((3, vec![])) }
    }
    pub fn stop(&mut self) -> io::Result<()> { if self.ended.is_some() { Ok(()) } else { self.child.kill() } }
}
