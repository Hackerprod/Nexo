use nexo::{cgen, check, diag, interp, ir, rt, toolchain};
use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "\
Nexo

  nexo run programa.n [argumentos…]     ejecuta el programa
  nexo check programa.n [--json]        solo busca errores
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
