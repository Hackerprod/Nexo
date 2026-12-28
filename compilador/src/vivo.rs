//! La recarga de un ejecutable ya hecho (F0-D17 §7, H2), del lado de `nexo`.
//!
//! `nexo build` deja en la carpeta de lo ya compilado, con el nombre que lleva dentro el ejecutable, con qué se hizo: los textos y las opciones
//! (`save`). El ejecutable la busca al empezar; si no está, como en cualquier otro equipo, ahí se acaba. Si está, mira si cambian los archivos, y la
//! primera vez que pasa llama a `nexo recarga CARPETA` (`help`), que vuelve a compilar lo de antes, lo compara con lo de ahora y escribe
//! una biblioteca con lo que cambia (`cgen/hot.rs`). Hablan por la entrada y la salida: la ruta de cada una, y si se ha cargado. Al acabar el
//! programa se cierra la entrada, y acaba también esto.
use crate::cache::Cache;
use crate::cgen::hot::Session;
use crate::hot::{Next, Not, Sink, Waiting, Watcher, kept};
use crate::ir::Program;
use crate::toolchain::{self, Options, Workspace};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

/// Cuántos ejecutables se recuerdan.
const MOST: usize = 100;

fn parts(path: &str, p: &Program, o: &Options) -> Vec<String> {
    let here = std::env::current_dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    let mut all = vec![env!("CARGO_PKG_VERSION").into(), here, path.into(), if o.debug { "debug" } else { "" }.into(), o.cc.clone().unwrap_or_default(),
        o.stack.map_or_else(String::new, |n| n.to_string()), o.cpu.clone().unwrap_or_default()];
    for (n, t) in &p.files { if !n.starts_with("std/") { all.push(n.clone()); all.push(t.clone()); } }
    all
}
fn pack(all: &[String]) -> Vec<u8> { all.iter().flat_map(|x| [format!("{}\n", x.len()).as_bytes(), x.as_bytes(), b"\n"].concat()).collect() }
fn unpack(mut b: &[u8]) -> Option<Vec<String>> {
    let mut out = vec![];
    while !b.is_empty() {
        let at = b.iter().position(|c| *c == b'\n')?;
        let n: usize = std::str::from_utf8(&b[..at]).ok()?.parse().ok()?;
        out.push(std::str::from_utf8(b.get(at + 1..at + 1 + n)?).ok()?.to_owned());
        b = b.get(at + n + 2..)?;
    }
    Some(out)
}

/// El nombre de un ejecutable hecho con esto.
pub fn id(path: &str, p: &Program, o: &Options) -> String { crate::package::sha256(&pack(&parts(path, p, o)))[..32].into() }

/// Deja lo que hará falta. Si no se puede, el ejecutable va igual y no se recarga.
pub fn save(path: &str, p: &Program, o: &Options) {
    let Some(id) = &o.hot else { return };
    let cache = Cache::open(o.cache.clone());
    let Some(all) = cache.folder().map(|d| d.join("vivo")) else { return };
    let dir = all.join(id);
    let Ok(nexo) = std::env::current_exe() else { return };
    let mut make = std::fs::DirBuilder::new();
    make.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    if make.create(&dir).is_err() { return; }
    let mut list = format!("{}\n", nexo.display());
    for (n, _) in &p.files { if !n.starts_with("std/") && let Ok(f) = std::path::absolute(n) { list += &format!("{}\n", f.display()); } }
    // `archivos` es lo último: si está, está todo.
    for (name, bytes) in [("fuentes", pack(&parts(path, p, o))), ("archivos", list.into_bytes())] {
        let temp = dir.join(format!("{name}.{}", std::process::id()));
        // En Windows, quien mira los archivos nuevos (el antivirus) puede tenerlo abierto un momento.
        let put = || std::fs::write(&temp, &bytes).and_then(|()| std::fs::rename(&temp, dir.join(name)));
        let done = (0..20).any(|n| { if n > 0 { std::thread::sleep(std::time::Duration::from_millis(5 * n)); } put().is_ok() });
        if !done { let _ = std::fs::remove_file(&temp); eprintln!("aviso: este ejecutable no se podrá cambiar en marcha: no se puede escribir en {}", dir.display()); return; }
    }
    let mut old: Vec<_> = std::fs::read_dir(&all).into_iter().flatten().flatten().filter_map(|e| Some((std::fs::metadata(e.path().join("archivos")).and_then(|m| m.modified()).ok()?, e.path()))).collect();
    old.sort();
    let many = old.len().saturating_sub(MOST);
    for (_, dir) in old.into_iter().take(many) { for n in ["archivos", "fuentes"] { let _ = std::fs::remove_file(dir.join(n)); } let _ = std::fs::remove_dir(dir); }
}

/// El ejecutable en marcha.
struct Live { session: Session, options: Options, dir: PathBuf, made: usize, json: bool, heard: Receiver<String> }
impl Sink for Live {
    const PAST: bool = false;
    fn put(&mut self, next: &Next, again: &dyn Fn() -> bool) -> Result<usize, Not> {
        let json = self.json;
        let Some((code, part)) = self.session.change(&next.unit.program, &next.unit.past, next.plan.as_ref(), &|name, why| kept(json, name, why))? else { return Ok(0) };
        self.made += 1;
        let output = self.dir.join(format!("cambio{}", self.made)).with_extension(std::env::consts::DLL_EXTENSION);
        toolchain::build(&code, &Options { output: output.clone(), shared: true, ..self.options.clone() })?;
        let mut wait = Waiting::new(json, next.plan.as_ref().map_or(&[], |p| &p.names));
        loop {
            println!("{}", output.display());
            let _ = std::io::stdout().flush();
            let said = self.heard.recv().map_err(|_| "el programa ha acabado".to_owned())?;
            let (how, more) = said.split_at_checked(2).unwrap_or((&said, ""));
            match how.trim() {
                "a" => { self.session.loaded(part); return Ok(more.trim().parse().unwrap_or(0)); }
                "y" => if !wait.more(more, again) { return Err(Not::Again); },
                "n" => { let mut x = more.splitn(3, '\t'); let mut one = || x.next().unwrap_or("").to_owned(); let (name, up) = (one(), one() == "1"); return Err(Not::Value(name, up, one())); }
                _ => return Err(Not::Restart(format!("no se pudo cargar el cambio: {more}"))),
            }
        }
    }
}

/// `nexo recarga CARPETA`: prepara los cambios de un ejecutable en marcha hasta que acaba.
pub fn help(dir: &str) -> u8 {
    let json = std::env::var("NEXO_RELOAD").is_ok_and(|v| v == "json");
    let Some(all) = std::fs::read(Path::new(dir).join("fuentes")).ok().and_then(|b| unpack(&b)).filter(|a| a.len() > 8 && a.len() % 2 == 1) else { eprintln!("recarga: falta lo que dejó `nexo build`; constrúyelo otra vez"); return 2 };
    if all[0] != env!("CARGO_PKG_VERSION") || std::env::set_current_dir(&all[1]).is_err() { eprintln!("recarga: el ejecutable se hizo con otro Nexo, o en una carpeta que ya no está; constrúyelo otra vez"); return 2; }
    let Ok(room) = Workspace::new() else { eprintln!("recarga: no se puede escribir en la carpeta de archivos temporales"); return 2 };
    // Cuando se cierra la entrada, el programa ha acabado.
    let (tell, heard) = std::sync::mpsc::channel();
    let gone = room.path().to_owned();
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines() { let Ok(l) = l else { break }; if tell.send(l).is_err() { break; } }
        // En Windows lo cargado no se puede borrar hasta que el programa se ha ido del todo.
        for _ in 0..50 { if std::fs::remove_dir_all(&gone).is_ok() || !gone.exists() { break; } std::thread::sleep(std::time::Duration::from_millis(40)); }
        std::process::exit(0);
    });
    let path = all[2].clone();
    let options = Options { debug: !all[3].is_empty(), cc: Some(all[4].clone()).filter(|c| !c.is_empty()), stack: all[5].parse().ok(), cpu: Some(all[6].clone()).filter(|c| !c.is_empty()), ..Options::default() };
    let files: Vec<(String, String)> = all[7..].chunks(2).map(|x| (x[0].clone(), x[1].clone())).collect();
    let (dir, again) = (room.path().to_owned(), path.clone());
    let work = move || {
        let open = std::rc::Rc::new(files.iter().map(|(n, t)| (PathBuf::from(n), t.clone())).collect());
        let main = files.iter().find(|f| f.0 == path).map(|f| f.1.clone()).unwrap_or_default();
        let p = match crate::check::compile_from(&path, &main, open) {
            Ok(p) if p.files.iter().filter(|f| !f.0.starts_with("std/")).cloned().collect::<Vec<_>>() == files => Arc::new(p),
            _ => { eprintln!("recarga: el proyecto no es ya el de este ejecutable; constrúyelo otra vez"); return 2 }
        };
        let live = Live { session: Session::new(&p), options, dir, made: 0, json, heard };
        Watcher { sink: live, json, base: Err(p) }.run(&move || crate::check::compile_fresh(&again));
        0
    };
    // El compilador necesita una pila grande.
    std::thread::Builder::new().stack_size(1 << 30).spawn(work).map_or(2, |t| t.join().unwrap_or(2))
}
