use nexo::{cgen, check, diag, fmt, interp, ir, lsp, naming, repl, rt, testing, toolchain};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
Nexo

  nexo run programa.n [argumentos…]     ejecuta el programa
  nexo check programa.n [--json]        solo busca errores
  nexo repl                             consola interactiva: escribe código y mira el resultado
  nexo fmt archivo.n… [--check]         da al código la forma oficial; con una carpeta, a todos sus .n
        --check        no escribe: falla si algo no la tiene
  nexo test [archivo.n o carpeta…]      ejecuta las funciones `fn Test…()`
        --doc          ejecuta los ejemplos de los .md y de los comentarios
        --filter TEXTO solo las que lleven ese texto en el nombre
        --timeout S, --memory MB, --net, --json
  nexo lsp                              ayuda para editores: habla LSP por la entrada y la salida
  nexo build programa.n [-o salida]     crea un ejecutable
        --debug        sin optimizar y con símbolos
        --cc RUTA      compilador de C que se usará
        -L CARPETA     otra carpeta donde buscar librerías de C
        --emit-c       escribe el C generado en vez de compilarlo
  nexo version
";

fn main() -> ExitCode {
    // El comprobador es recursivo: le damos pila de sobra.
    let t = std::thread::Builder::new().stack_size(1 << 30).spawn(real_main).expect("no se pudo crear el hilo principal");
    ExitCode::from(t.join().unwrap_or(70))
}

fn load(path: &str, json: bool, need_main: bool) -> Result<ir::Program, u8> {
    let src = match std::fs::read(path) {
        Ok(b) => match String::from_utf8(b) { Ok(s) => s, Err(_) => { eprintln!("error: {path} no es texto UTF-8"); return Err(2); } },
        Err(e) => { eprintln!("error: no puedo leer {path}: {e}"); return Err(2); }
    };
    check::compile(path, &src, need_main).map_err(|(files, errors)| {
        if json { println!("[{}]", errors.iter().map(|d| diag::json(&files, d)).collect::<Vec<_>>().join(",")); } else {
            for d in &errors { eprintln!("{}", diag::render(&files, d)); }
            eprintln!("{}", if errors.len() == 1 { "1 error".into() } else { format!("{} errores", errors.len()) });
        }
        1
    })
}

/// Los `.n` de una carpeta y de las que tiene dentro, sin seguir enlaces ni entrar en carpetas ocultas.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut all = std::fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    all.sort_by_key(std::fs::DirEntry::file_name);
    for e in all {
        let kind = e.file_type()?;
        if kind.is_dir() { if !e.file_name().to_string_lossy().starts_with('.') { sources(&e.path(), out)?; } }
        else if kind.is_file() && e.path().extension().is_some_and(|x| x == "n") { out.push(e.path()); }
    }
    Ok(())
}

/// Cambia el archivo de una vez: o queda el texto nuevo entero o sigue el anterior.
fn replace(path: &Path, old: &[u8], new: &str) -> std::io::Result<()> {
    use std::io::Write;
    // Con un enlace se cambia el archivo al que apunta, no el enlace.
    let path = std::fs::canonicalize(path)?;
    let rights = std::fs::metadata(&path)?.permissions();
    if rights.readonly() { return Err(std::io::Error::other("es de solo lectura")); }
    let name = format!(".{}.nexo-fmt-{}", path.file_name().unwrap_or_default().to_string_lossy(), std::process::id());
    let temp = path.with_file_name(name);
    let done = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        f.write_all(new.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::set_permissions(&temp, rights)?;
        if std::fs::read(&path)? != old { return Err(std::io::Error::other("ha cambiado mientras se leía; vuelve a intentarlo")); }
        std::fs::rename(&temp, &path)
    })();
    if done.is_err() { let _ = std::fs::remove_file(&temp); }
    done
}

fn format(args: &[String]) -> u8 {
    let (mut only_check, mut files, mut code) = (false, vec![], 0);
    for a in args {
        match a.as_str() {
            "--check" => only_check = true,
            x if x.starts_with('-') => { eprintln!("opción desconocida: {x}"); return 2; }
            x if Path::new(x).is_dir() => if let Err(e) = sources(Path::new(x), &mut files) { eprintln!("error: no puedo leer {x}: {e}"); code = 2; },
            x => files.push(x.into()),
        }
    }
    if files.is_empty() && code == 0 {
        if args.iter().all(|a| a.starts_with('-')) { eprintln!("uso: nexo fmt archivo.n… [--check]"); } else { eprintln!("error: no hay ningún archivo .n"); }
        return 2;
    }
    let (mut changed, mut odd, mut wrong) = (0, 0, 0);
    for path in &files {
        let name = path.display().to_string();
        let bytes = match std::fs::read(path) { Ok(b) => b, Err(e) => { eprintln!("error: no puedo leer {name}: {e}"); code = 2; continue; } };
        let Ok(src) = std::str::from_utf8(&bytes) else { eprintln!("error: {name} no es texto UTF-8"); code = 2; continue };
        let text = src.strip_prefix('\u{feff}').unwrap_or(src);
        let new = match fmt::format(0, text) {
            Ok(n) => n,
            Err(fmt::Fail::Syntax(d)) => { eprintln!("{}", diag::render(&[(name, text.into())], &d)); wrong += 1; code = code.max(1); continue; }
            Err(fmt::Fail::Changed) => { eprintln!("error: no sé dar forma a {name} sin cambiar lo que dice, así que lo dejo como está; es un fallo de Nexo"); code = 2; continue; }
        };
        for o in naming::check(&new.ast) {
            let (line, col, _) = diag::position(text, o.span.start);
            eprintln!("{name}:{line}:{col}: `{}` debería llamarse `{}`", o.name, o.want);
            odd += 1;
        }
        if new.text == src { continue; }
        changed += 1;
        if only_check { println!("sin formato: {name}"); continue; }
        match replace(path, &bytes, &new.text) {
            Ok(()) => println!("formateado: {name}"),
            Err(e) => { eprintln!("error: no puedo escribir {name}: {e}"); changed -= 1; code = 2; }
        }
    }
    let count = |n: usize, one: &str, many: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {many}") };
    let mut parts = vec![count(files.len(), "archivo", "archivos")];
    parts.push(if only_check { format!("{changed} sin formato") } else { count(changed, "cambiado", "cambiados") });
    if odd > 0 { parts.push(count(odd, "nombre fuera de la convención", "nombres fuera de la convención")); }
    if wrong > 0 { parts.push(format!("{wrong} con errores, sin tocar")); }
    println!("{}", parts.join(", "));
    if only_check && changed + odd > 0 { code = code.max(1); }
    code
}

fn real_main() -> u8 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else { print!("{HELP}"); return 0 };
    match cmd.as_str() {
        "version" | "--version" => { println!("nexo {}", env!("CARGO_PKG_VERSION")); 0 }
        "help" | "--help" | "-h" => { print!("{HELP}"); 0 }
        "run" => {
            let Some(path) = args.get(1) else { eprintln!("uso: nexo run programa.n"); return 2 };
            let p = match load(path, false, true) { Ok(p) => p, Err(c) => return c };
            if !p.foreign.is_empty() {
                // El intérprete no llega a las librerías de C: se compila y se ejecuta.
                let o = toolchain::Options { debug: true, links: p.links.clone(), ..Default::default() };
                return match toolchain::run(&cgen::generate(&p), o, &args[2..]) { Ok(c) => c as u8, Err(e) => { eprintln!("error: {e}"); 2 } };
            }
            interp::run(&p, &mut rt::Host::system(args[2..].to_vec())) as u8
        }
        "check" => {
            let json = args.iter().any(|a| a == "--json");
            let Some(path) = args[1..].iter().find(|a| !a.starts_with("--")) else { eprintln!("uso: nexo check programa.n [--json]"); return 2 };
            match load(path, json, false) { Ok(_) => { println!("{}", if json { "[]" } else { "sin errores" }); 0 } Err(c) => c }
        }
        "fmt" => format(&args[1..]),
        "repl" => {
            if let Some(a) = args.get(1) { eprintln!("`nexo repl` no lleva argumentos y hay `{a}`; un archivo se carga dentro, con `:load`"); return 2; }
            let person = std::io::IsTerminal::is_terminal(&std::io::stdin());
            if person { repl::interrupt::listen(); }
            repl::run(&mut rt::Host::system(vec![]), person)
        }
        "test" => testing::main(&args[1..]),
        "lsp" => lsp::main(),
        "test-caso" => testing::case(&args[1..]),
        "ir" => {
            let p = match load(&args[1], false, true) { Ok(p) => p, Err(c) => return c };
            for (i, f) in p.funcs.iter().enumerate() {
                println!("#{i} {} params={} ret={}", f.name, f.params, f.ret);
                for (i, l) in f.locals.iter().enumerate() { println!("   {i}: {}{} {:?}", if l.is_ref { "&" } else { "" }, l.ty, l.name); }
                for (i, c) in f.code.iter().enumerate() { println!("  {i:4} {c:?}"); }
            }
            0
        }
        "build" => {
            let (mut path, mut o, mut emit) = (None, toolchain::Options::default(), false);
            let mut it = args[1..].iter();
            while let Some(a) = it.next() {
                match a.as_str() {
                    "-o" => match it.next() { Some(x) => o.output = PathBuf::from(x), None => { eprintln!("falta el nombre después de -o"); return 2; } },
                    "--cc" => match it.next() { Some(x) => o.cc = Some(x.clone()), None => { eprintln!("falta la ruta después de --cc"); return 2; } },
                    "-L" => match it.next() { Some(x) => o.folders.push(x.into()), None => { eprintln!("falta la carpeta después de -L"); return 2; } },
                    "--debug" => o.debug = true,
                    "--emit-c" => emit = true,
                    x if x.starts_with('-') => { eprintln!("opción desconocida: {x}"); return 2; }
                    x => path = Some(x.to_owned()),
                }
            }
            let Some(path) = path else { eprintln!("uso: nexo build programa.n [-o salida]"); return 2 };
            let p = match load(&path, false, true) { Ok(p) => p, Err(c) => return c };
            let code = cgen::generate(&p);
            o.links = p.links.clone();
            if emit {
                if o.output.as_os_str().is_empty() { print!("{code}"); return 0; }
                return match std::fs::write(&o.output, code) { Ok(()) => 0, Err(e) => { eprintln!("error: {e}"); 2 } };
            }
            if o.output.as_os_str().is_empty() { o.output = PathBuf::from(&path).with_extension(std::env::consts::EXE_EXTENSION); }
            match toolchain::build(&code, &o) { Ok(()) => 0, Err(e) => { eprintln!("error: {e}"); 2 } }
        }
        x if x.ends_with(".n") => { eprintln!("uso: nexo run {x}"); 2 }
        x => { eprintln!("orden desconocida: {x}\n\n{HELP}"); 2 }
    }
}
