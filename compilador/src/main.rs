use nexo::{cgen, check, contracts, cost, derive, diag, docs, fmt, interp, ir, migrate, naming, package, python, rename, repl, rt, stack, testing, times, trust, toolchain, vivo};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
Nexo

  nexo run programa.n [argumentos…]     ejecuta el programa
                                        si cambias el código mientras corre, lo cambia sin pararlo
        --json         va delante del programa: dice en JSON, una línea por aviso, qué pasa con cada cambio
        --no-hot       va delante del programa: no mira si cambia el código
  nexo check programa.n [--json]        solo busca errores
        --costs        dice además dónde puede reservar memoria cada función, y qué contratos cumple
        --trust        dice en qué se confía sin comprobarlo: librerías de C, módulos `unsafe mod`
                       y lo que usa de la biblioteca que no es Nexo
        --expand       enseña el código que escribe cada `@derive`
        --filter TEXTO con --costs, solo las que lleven ese texto en el nombre
        --times        cuánto tarda cada parte de la comprobación
  nexo repl                             consola interactiva: escribe código y mira el resultado
  nexo fmt archivo.n… [--check]         da al código la forma oficial; con una carpeta, a todos sus .n
        --check        no escribe: falla si algo no la tiene
        --fix-names    cambia en todo el programa los nombres fuera de la convención
        --add-contracts  escribe los contratos que faltan, sin prometer nada
        --migrate      pone al día un programa de antes de la 0.8: `Array<T>` pasa a `List<T>`,
                       y escribe los contratos que faltan
  nexo test [archivo.n o carpeta…]      ejecuta las funciones `fn Test…()`
        --doc          ejecuta los ejemplos de los .md y de los comentarios
        --filter TEXTO solo las que lleven ese texto en el nombre
        --timeout S, --memory MB, --net, --json
  nexo build programa.n [-o salida]     crea un ejecutable
        --debug        sin optimizar y con símbolos
        --no-hot       un ejecutable que no se puede cambiar en marcha
        --cc RUTA      compilador de C que se usará
        --stack MB     pila de cada hilo, en megas o como 512K; sin decirlo, 256
        --cpu NOMBRE   aprovecha las instrucciones de ese procesador, como x86-64-v3
                       o native; el ejecutable ya no vale en uno anterior
        --map-path CARPETA=NOMBRE  con `--no-hot`, `--emit-c` o `--python`: las rutas que empiezan por esa
                       carpeta salen en el ejecutable con ese nombre, y así sale igual en cualquier equipo
        -L CARPETA     otra carpeta donde buscar librerías de C
        --emit-c       escribe el C generado en vez de compilarlo
        --times        cuánto tarda cada parte, y la memoria que usa
        --python       crea un módulo que Python importa, con las funciones `pub` del archivo
        --json         con --python, dice en JSON qué ha creado o qué errores hay
  nexo doc [qué] [Nombre]               enseña lo que publica un programa, una dependencia o `std`
        --all          también lo privado
        --json         para otro programa
  nexo lock [--check]                   fija las versiones de las dependencias, o mira si han cambiado
  nexo version                          la versión
        --verbose      además, de qué revisión del código se compiló, y si llevaba cambios
        --json         lo mismo, para otro programa

  nexo help build                       la ayuda de una sola orden; también `nexo build --help`

  Con un nexo.toml en la carpeta, `run`, `check`, `build` y `fmt` valen sin decir el archivo: `nexo run -- uno dos`.
";

/// Lo que dice la ayuda de una orden, o nada si no la hay.
fn help(order: &str) -> String {
    let mut inside = false;
    HELP.lines().filter(|l| {
        if let Some(l) = l.strip_prefix("  nexo ") { inside = l.split(' ').next() == Some(order); }
        inside &= !l.is_empty();
        inside
    }).fold(String::new(), |o, l| o + l + "\n")
}
/// ¿Se pide la ayuda de esa orden? Lo que va detrás del programa de `run`, o de una opción con valor, es otra cosa.
fn asks_help(order: &str, args: &[String]) -> bool {
    if matches!(order, "test-caso" | "ir" | "recarga") || help(order).is_empty() { return false; }
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return true,
            "--" => return false,
            "-o" | "--cc" | "-L" | "--filter" | "--timeout" | "--memory" | "--stack" | "--cpu" | "--map-path" => { it.next(); }
            x if order == "run" && !x.starts_with('-') => return false,
            _ => {}
        }
    }
    false
}

fn main() -> ExitCode {
    // Lo que no compila nada no necesita más pila que la suya.
    if std::env::args_os().nth(1).is_none_or(|a| ["version", "--version", "help", "--help", "-h"].iter().any(|x| a == *x)) { return ExitCode::from(order()); }
    match stack::deep(real_main) {
        Ok(t) => ExitCode::from(t.join().unwrap_or(70)),
        Err(e) => { eprintln!("error: no queda memoria para empezar: hacen falta 128 MiB de direcciones libres ({e})\n  = ayuda: si hay un límite de memoria, súbelo: con `ulimit -v` cuenta lo que se reserva, no lo que se gasta"); ExitCode::from(2) }
    }
}

fn read(path: &str) -> Result<String, u8> {
    match std::fs::read(path) {
        Ok(b) => String::from_utf8(b).map_err(|_| { eprintln!("error: {path} no es texto UTF-8"); 2 }),
        Err(e) => { eprintln!("error: no puedo leer {path}: {e}"); Err(2) }
    }
}
fn load(path: &str, json: bool, need_main: bool) -> Result<ir::Program, u8> {
    let src = read(path)?;
    package::settled(Path::new(path)).and_then(|()| check::compile(path, &src, need_main)).map_err(|e| diag::report(&e, json))
}

/// Qué programa se pide: un archivo, o el proyecto de una carpeta. Sin decir nada, el de esta.
/// Con un proyecto da también dónde está y cómo se llama.
fn program(arg: Option<&str>, order: &str, json: bool) -> Result<(String, Option<(PathBuf, String)>), u8> {
    let dir = match arg {
        Some(a) if !Path::new(a).is_dir() => return Ok((a.to_owned(), None)),
        Some(a) => Some(package::clean(Path::new(a))).filter(|d| d.join(package::MANIFEST).is_file()),
        None => package::find(Path::new("")),
    };
    let Some(dir) = dir else {
        eprintln!("uso: nexo {order}\n{} no hay ningún {}: di qué programa, o crea uno", arg.map_or("en esta carpeta".into(), |a| format!("en {a}")), package::MANIFEST);
        return Err(2);
    };
    let (root, name) = package::main_file(&dir).map_err(|e| diag::report(&e, json))?;
    Ok((root.to_string_lossy().into_owned(), Some((dir, name))))
}

/// `nexo version`. La revisión la apunta `build.rs` al compilar.
fn version(args: &[String]) -> u8 {
    let (number, revision, dirty) = (env!("CARGO_PKG_VERSION"), env!("NEXO_BUILT_FROM"), env!("NEXO_BUILT_DIRTY"));
    let known = revision != "unknown";
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => println!("nexo {number}"),
        ["--verbose"] => {
            println!("nexo {number}\nrevisión: {}", if known { revision } else { "desconocida" });
            println!("cambios sin guardar: {}", match dirty { "no" => "no", "yes" => "sí", _ => "no se sabe" });
        }
        ["--json"] => println!("{{\"version\":{},\"revision\":{},\"dirty\":{}}}", diag::quote(number), if known { diag::quote(revision) } else { "null".into() }, match dirty { "no" => "false", "yes" => "true", _ => "null" }),
        _ => { eprintln!("uso: nexo version [--verbose | --json]"); return 2; }
    }
    0
}

/// `nexo lock`: vuelve a fijar las dependencias, o mira si han cambiado.
fn lock(args: &[String]) -> u8 {
    let (mut only_check, mut dir) = (false, None);
    for a in args {
        match a.as_str() {
            "--check" => only_check = true,
            x if x.starts_with('-') || dir.is_some() => { eprintln!("uso: nexo lock [carpeta] [--check]"); return 2; }
            x => dir = Some(PathBuf::from(x)),
        }
    }
    let Some(dir) = package::find(dir.as_deref().unwrap_or(Path::new(""))) else { eprintln!("error: no hay ningún {}", package::MANIFEST); return 2 };
    match if only_check { package::drift(&dir).map(|n| (n, None)) } else { package::settle(&dir, true) } {
        Err(e) => diag::report(&e, false),
        // Se ha pedido escribirlo: si no se puede, no ha ido bien.
        Ok((_, Some(why))) => { eprintln!("error: {why}"); 1 }
        Ok((news, None)) => {
            for n in &news { println!("{n}"); }
            if news.is_empty() { println!("todo está como en {}", package::LOCK); }
            u8::from(only_check && !news.is_empty())
        }
    }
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

/// Escribe al lado el texto nuevo de un archivo. Devuelve dónde está y a cuál sustituye.
fn stage(path: &Path, old: &[u8], new: &[u8]) -> std::io::Result<(PathBuf, PathBuf)> {
    use std::io::Write;
    // Con un enlace se cambia el archivo al que apunta, no el enlace.
    let path = std::fs::canonicalize(path)?;
    let rights = std::fs::metadata(&path)?.permissions();
    if rights.readonly() { return Err(std::io::Error::other("es de solo lectura")); }
    let name = format!(".{}.nexo-fmt-{}", path.file_name().unwrap_or_default().to_string_lossy(), std::process::id());
    let temp = path.with_file_name(name);
    let done = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        f.write_all(new)?;
        f.sync_all()?;
        drop(f);
        std::fs::set_permissions(&temp, rights)?;
        if std::fs::read(&path)? != old { return Err(std::io::Error::other("ha cambiado mientras se leía; vuelve a intentarlo")); }
        Ok(())
    })();
    if let Err(e) = done { let _ = std::fs::remove_file(&temp); return Err(e); }
    Ok((temp, path))
}
/// Cambia unos archivos: quedan todos con su texto nuevo o siguen todos con el anterior.
fn replace(list: &[(PathBuf, Vec<u8>, Vec<u8>)]) -> Result<(), (PathBuf, std::io::Error)> {
    let mut ready = vec![];
    let undo = |ready: &[(PathBuf, PathBuf)]| for (temp, _) in ready { let _ = std::fs::remove_file(temp); };
    for (path, old, new) in list {
        match stage(path, old, new) { Ok(x) => ready.push(x), Err(e) => { undo(&ready); return Err((path.clone(), e)); } }
    }
    for i in 0..ready.len() {
        let Err(e) = std::fs::rename(&ready[i].0, &ready[i].1) else { continue };
        undo(&ready[i..]);
        for (path, old, new) in &list[..i] { if let Ok((temp, path)) = stage(path, new, old) { let _ = std::fs::rename(temp, path); } }
        return Err((list[i].0.clone(), e));
    }
    Ok(())
}

/// Una ruta como la escribiría quien está en esta carpeta.
fn near(path: &Path) -> String {
    let here = std::env::current_dir().and_then(std::fs::canonicalize).unwrap_or_default();
    let text = path.strip_prefix(&here).unwrap_or(path).to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map(str::to_owned).unwrap_or(text)
}
fn count(n: usize, one: &str, many: &str) -> String { if n == 1 { format!("1 {one}") } else { format!("{n} {many}") } }

/// Por qué no se puede trabajar con un programa entero.
fn trouble(t: &rename::Trouble) {
    match t {
        rename::Trouble::Errors(e) => for d in &e.1 { eprintln!("{}", diag::render(&e.0, d)); },
        rename::Trouble::Part { module, of } => eprintln!("error: `{}` es un módulo de `{}`: da también ese archivo, para cambiar los dos a la vez", near(module), near(of)),
    }
}

/// `--migrate`. Con `only_check` solo dice qué cambiaría.
fn migrate(files: &[PathBuf], only_check: bool) -> u8 {
    let plan = match migrate::plan(files) { Ok(p) => p, Err(e) => { for t in &e { trouble(t); } eprintln!("no se ha cambiado ningún archivo"); return 1 } };
    for b in &plan.blocked { eprintln!("error: {b}"); }
    if !plan.blocked.is_empty() { eprintln!("no se ha cambiado ningún archivo"); return 1; }
    if only_check {
        for (path, _, _, n) in &plan.files { println!("sin poner al día: {}, en {}", near(path), count(*n, "sitio", "sitios")); }
        return u8::from(!plan.files.is_empty());
    }
    let list: Vec<_> = plan.files.iter().map(|(p, old, new, _)| (p.clone(), old.clone(), new.clone())).collect();
    let code = write_all(&list);
    if code == 0 { for (path, _, _, n) in &plan.files { println!("puesto al día: {}, en {}", near(path), count(*n, "sitio", "sitios")); } }
    code
}

/// Escribe unos archivos (ruta, texto que había y nuevo): todos o ninguno.
fn write_all(files: &[(PathBuf, String, String)]) -> u8 {
    let mut list = vec![];
    for (path, old, new) in files {
        let bytes = std::fs::read(path).unwrap_or_default();
        let mark = if bytes.starts_with(b"\xEF\xBB\xBF") { "\u{feff}" } else { "" };
        if bytes[mark.len()..] != *old.strip_prefix('\u{feff}').unwrap_or(old).as_bytes() { eprintln!("error: {} ha cambiado mientras se leía; vuelve a intentarlo", near(path)); return 2; }
        list.push((path.clone(), bytes, format!("{mark}{}", new.strip_prefix('\u{feff}').unwrap_or(new)).into_bytes()));
    }
    if let Err((path, e)) = replace(&list) { eprintln!("error: no puedo escribir {}: {e}\nno se ha cambiado ningún archivo", near(&path)); return 2; }
    0
}

/// `--fix-names`. Con `only_check` solo dice lo que lo impide.
fn fix_names(files: &[PathBuf], only_check: bool) -> u8 {
    let (mut code, mut plans) = (0, vec![]);
    for p in rename::plans(files) {
        match p {
            Ok(p) => plans.push(p),
            Err(t) => { trouble(&t); code = 1; }
        }
    }
    let texts: std::collections::HashMap<PathBuf, String> = plans.iter().flat_map(|p| &p.all).filter_map(|p| Some((p.clone(), std::fs::read_to_string(p).ok()?))).collect();
    let place = |(path, start): &rename::Place| {
        let text = texts.get(path).map_or("", |t| t.strip_prefix('\u{feff}').unwrap_or(t));
        let (line, col, _) = diag::position(text, *start);
        format!("{}:{line}:{col}", near(path))
    };
    for b in plans.iter().flat_map(|p| &p.blocked) { eprintln!("{}: `{}` no puede llamarse `{}`: {}", place(&b.at), b.old, b.new, b.why); code = 1; }
    for k in plans.iter().flat_map(|p| &p.kept) { eprintln!("{}: `{}` se queda así y no `{}`: {}", place(&k.at), k.old, k.new, k.why); }
    if only_check { return code; }
    if code != 0 { eprintln!("no se ha cambiado ningún archivo"); return code; }
    let list: Vec<_> = plans.iter().flat_map(|p| p.files.iter().cloned()).collect();
    let done = write_all(&list);
    if done != 0 { return done; }
    let changes: Vec<_> = plans.iter().flat_map(|p| &p.changes).collect();
    for c in &changes { println!("{}: `{}` ahora es `{}`, en {}", place(&c.at), c.old, c.new, count(c.sites, "sitio", "sitios")); }
    0
}

fn format(args: &[String]) -> u8 {
    let (mut only_check, mut names, mut contracts, mut old, mut files, mut code) = (false, false, false, false, vec![], 0);
    for a in args {
        match a.as_str() {
            "--check" => only_check = true,
            "--fix-names" => names = true,
            "--add-contracts" => contracts = true,
            "--migrate" => old = true,
            x if x.starts_with('-') => { eprintln!("opción desconocida: {x}"); return 2; }
            x if Path::new(x).is_dir() => if let Err(e) = sources(Path::new(x), &mut files) { eprintln!("error: no puedo leer {x}: {e}"); code = 2; },
            x => files.push(x.into()),
        }
    }
    if args.iter().all(|a| a.starts_with('-')) && let Some(dir) = package::find(Path::new("")) {
        let dir = if dir.as_os_str().is_empty() { PathBuf::from(".") } else { dir };
        if let Err(e) = sources(&dir, &mut files) { eprintln!("error: no puedo leer {}: {e}", dir.display()); code = 2; }
        // Como los escribiría la persona, sin `./` delante.
        for f in &mut files { *f = package::clean(f); }
    }
    if files.is_empty() && code == 0 {
        if args.iter().all(|a| a.starts_with('-')) { eprintln!("uso: nexo fmt archivo.n… [--check] [--fix-names] [--add-contracts] [--migrate]"); } else { eprintln!("error: no hay ningún archivo .n"); }
        return 2;
    }
    if old {
        // Solo eso: la forma es otra cosa, y mezclarlas esconde lo que ha cambiado.
        let c = migrate(&files, only_check);
        if c != 0 && !only_check || !names && !contracts { return code.max(c); }
        code = code.max(c);
    }
    if names {
        let c = fix_names(&files, only_check);
        if c != 0 && !only_check { return c; }
        code = code.max(c);
    }
    let (mut changed, mut odd, mut wrong, mut open) = (0, 0, 0, 0);
    for path in &files {
        let name = path.display().to_string();
        let bytes = match std::fs::read(path) { Ok(b) => b, Err(e) => { eprintln!("error: no puedo leer {name}: {e}"); code = 2; continue; } };
        let Ok(src) = std::str::from_utf8(&bytes) else { eprintln!("error: {name} no es texto UTF-8"); code = 2; continue };
        let text = src.strip_prefix('\u{feff}').unwrap_or(src);
        let added = if contracts { contracts::add(0, text).ok().filter(|a| !a.gaps.is_empty()) } else { None };
        let new = match fmt::format(0, added.as_ref().map_or(text, |a| &a.text)) {
            Ok(n) => n,
            Err(fmt::Fail::Syntax(d)) => { eprintln!("{}", diag::render(&[(name, text.into())], &d)); wrong += 1; code = code.max(1); continue; }
            Err(fmt::Fail::Changed) => { eprintln!("error: no sé dar forma a {name} sin cambiar lo que dice, así que lo dejo como está; es un fallo de Nexo"); code = 2; continue; }
        };
        let base = added.as_ref().map_or(text, |a| &a.text);
        for o in naming::check(&new.ast) {
            odd += 1;
            // Con `--fix-names` ya se ha dicho por qué se queda.
            if names && !only_check { continue; }
            let (line, col, _) = diag::position(base, o.span.start);
            eprintln!("{name}:{line}:{col}: `{}` debería llamarse `{}`", o.name, o.want);
        }
        let lacking = added.map_or(vec![], |a| a.gaps);
        open += lacking.len();
        if only_check { for (s, why) in &lacking { let (line, col, _) = diag::position(text, s.start); eprintln!("{name}:{line}:{col}: {why}"); } }
        if new.text == src { continue; }
        changed += 1;
        if only_check { println!("sin formato: {name}"); continue; }
        match replace(&[(path.clone(), bytes.clone(), new.text.into_bytes())]) {
            Ok(()) => println!("formateado: {name}{}", if lacking.is_empty() { String::new() } else { format!(", con {}", count(lacking.len(), "contrato más", "contratos más")) }),
            Err((_, e)) => { eprintln!("error: no puedo escribir {name}: {e}"); changed -= 1; open -= lacking.len(); code = 2; }
        }
    }
    let mut parts = vec![count(files.len(), "archivo", "archivos")];
    parts.push(if only_check { format!("{changed} sin formato") } else { count(changed, "cambiado", "cambiados") });
    if odd > 0 { parts.push(count(odd, "nombre fuera de la convención", "nombres fuera de la convención")); }
    if open > 0 && only_check { parts.push(count(open, "contrato que falta", "contratos que faltan")); }
    if wrong > 0 { parts.push(format!("{wrong} con errores, sin tocar")); }
    println!("{}", parts.join(", "));
    if only_check && changed + odd > 0 { code = code.max(1); }
    code
}

/// `nexo build --python`: el módulo y, a su lado, el `.pyi` con sus firmas.
fn build_python(path: &str, project: Option<(PathBuf, String)>, mut o: toolchain::Options, emit: bool, json: bool) -> u8 {
    let fail = |e: String| { eprintln!("error: {e}"); 2 };
    // De `-o` valen la carpeta y el nombre. La terminación es la que Python busca.
    let asked = if o.output.as_os_str().is_empty() { match &project { Some((dir, name)) => dir.join(name), None => Path::new(path).with_extension("") } }
        else if o.output.is_dir() { o.output.join(project.as_ref().map_or_else(|| Path::new(path).file_stem().map(PathBuf::from).unwrap_or_default(), |p| p.1.clone().into())) }
        else { o.output.clone() };
    let file = asked.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let name = [".abi3.so", ".so", ".pyd", ".c"].iter().find_map(|e| file.strip_suffix(e)).unwrap_or(&file);
    if let Some(why) = python::bad_module(name) { return fail(why); }
    let src = match read(path) { Ok(s) => s, Err(c) => return c };
    let (mut p, m) = match package::settled(Path::new(path)).and_then(|()| python::compile(path, &src, name)) { Ok(x) => x, Err(e) => return diag::report(&e, json) };
    toolchain::rename(&mut p.files, &o.names);
    let code = cgen::generate_python(&p, &m);
    if emit {
        if o.output.as_os_str().is_empty() { print!("{code}"); return 0; }
        return match std::fs::write(&o.output, code) { Ok(()) => 0, Err(e) => fail(e.to_string()) };
    }
    o.output = asked.with_file_name(format!("{name}.{}", if cfg!(windows) { "pyd" } else { "abi3.so" }));
    o.links = p.links.clone();
    if let Err(e) = toolchain::build(&code, &o) { return fail(e); }
    let stub = asked.with_file_name(format!("{name}.pyi"));
    if let Err(e) = std::fs::write(&stub, m.stub(&p)) { return fail(format!("no puedo escribir {}: {e}", stub.display())); }
    let files = [near(&o.output), near(&stub)];
    if json { println!("{}", m.json(&p, &files)); } else { println!("módulo `{name}` para Python: {} y {}", files[0], files[1]); }
    0
}

fn real_main() -> u8 {
    let code = order();
    eprint!("{}", times::report());
    code
}

fn order() -> u8 {
    // Un argumento que no es UTF-8 llega con U+FFFD en su sitio, como en el ejecutable.
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| rt::lossy(&a)).collect();
    // Y al programa, tal como es: puede ser una ruta.
    let exact: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let Some(cmd) = args.first() else { print!("{HELP}"); return 0 };
    if asks_help(cmd, &args[1..]) { print!("{}", help(cmd)); return 0; }
    match cmd.as_str() {
        "version" | "--version" => version(&args[1..]),
        "help" | "--help" | "-h" => match args.get(1) {
            Some(x) if help(x).is_empty() => { eprintln!("no hay ninguna orden `{x}`\n\n{HELP}"); 2 }
            x => { print!("{}", x.map_or(HELP.to_owned(), |x| help(x))); 0 }
        },
        "run" => {
            // Las opciones van delante del programa: detrás, son suyas.
            let n = args[1..].iter().take_while(|a| matches!(a.as_str(), "--no-hot" | "--json")).count();
            let has = |o: &str| args[1..=n].iter().any(|a| a == o);
            let (hot, json) = (!has("--no-hot"), has("--json"));
            if json && !hot { eprintln!("`--json` dice en JSON qué pasa con cada cambio del código, y con `--no-hot` no los hay"); return 2; }
            // `nexo run -- uno`: el `--` donde iría el programa deja el del proyecto.
            let said = args.get(1 + n).filter(|a| *a != "--");
            if let Some(o) = said.filter(|a| a.starts_with('-')) { eprintln!("opción desconocida: {o}"); return 2; }
            let path = match program(said.map(String::as_str), "run programa.n [-- argumentos…]", false) { Ok(p) => p.0, Err(c) => return c };
            // `nexo run a.n -- --help`: el `--` separa lo de `nexo` de lo del programa.
            let more = exact.get(1 + n + usize::from(said.is_some())..).unwrap_or(&[]);
            let more = if more.first().is_some_and(|a| a == "--") { &more[1..] } else { more };
            let p = match load(&path, false, true) { Ok(p) => p, Err(c) => return c };
            if !p.foreign.is_empty() {
                // El intérprete no llega a las librerías de C: se compila y se ejecuta.
                let mut o = toolchain::Options { debug: true, links: p.links.clone(), ..Default::default() };
                if hot { o.hot = Some(vivo::id(&path, &p, &o)); vivo::save(&path, &p, &o); }
                return match toolchain::run(&p, o, more, json) { Ok(c) => c as u8, Err(e) => { eprintln!("error: {e}"); 2 } };
            }
            let mut host = rt::Host::system(more.to_vec());
            if !hot { return interp::run(&p, &mut host) as u8; }
            let again = move || check::compile_fresh(&path);
            interp::run_hot(&mut host, nexo::hot::watch(p, json, again)) as u8
        }
        "check" => {
            let (mut json, mut costs, mut trusted, mut expand, mut only, mut path) = (false, false, false, false, None, None);
            let mut it = args[1..].iter();
            while let Some(a) = it.next() {
                match a.as_str() {
                    "--json" => json = true,
                    "--costs" => costs = true,
                    "--trust" => trusted = true,
                    "--expand" => expand = true,
                    "--times" => times::start(),
                    "--filter" => match it.next() { Some(x) => only = Some(x.clone()), None => { eprintln!("falta el texto después de --filter"); return 2; } },
                    x if x.starts_with('-') => { eprintln!("opción desconocida: {x}"); return 2; }
                    x => path = Some(x),
                }
            }
            let path = match program(path, "check programa.n [--costs [--filter TEXTO] | --trust | --expand] [--json]", json) { Ok(p) => p.0, Err(c) => return c };
            if only.is_some() && !costs { eprintln!("`--filter` elige qué funciones enseña `--costs`"); return 2; }
            if u8::from(costs) + u8::from(trusted) + u8::from(expand) > 1 { eprintln!("`--costs`, `--trust` y `--expand` van por separado"); return 2; }
            if expand {
                let src = match read(&path) { Ok(s) => s, Err(c) => return c };
                let (p, files, seen) = match package::settled(Path::new(&path)) { Ok(()) => check::compile_derived(&path, &src), Err(e) => (Err(e), vec![], vec![]) };
                let failed = p.err();
                if json { println!("{}", derive::json(&files, failed.as_ref(), &seen)); return u8::from(failed.is_some()); }
                print!("{}", derive::render(&files, &seen));
                if let Some(e) = failed { return diag::report(&e, false); }
                if seen.is_empty() { eprintln!("ningún `@derive` de este programa escribe código: `Format`, `PartialEq`, `Eq`, `Order` y `Hash` van campo a campo, en orden"); }
                return 0;
            }
            if trusted {
                let src = match read(&path) { Ok(s) => s, Err(c) => return c };
                let (p, r) = match package::settled(Path::new(&path)) { Ok(()) => trust::compile(&path, &src), Err(e) => (Err(e), trust::Report::default()) };
                if json {
                    let (files, errors) = match p { Ok(p) => (p.files, vec![]), Err(e) => e };
                    println!("{}", trust::json(&files, &errors, &r));
                    return u8::from(!errors.is_empty());
                }
                if let Err(e) = p { return diag::report(&e, false); }
                print!("{}", trust::render(&r));
                return 0;
            }
            if costs {
                let src = match read(&path) { Ok(s) => s, Err(c) => return c };
                let (p, r) = match package::settled(Path::new(&path)) { Ok(()) => cost::compile(&path, &src, false), Err(e) => (Err(e), None) };
                let costs = r.map_or(vec![], |r| r.costs);
                let list: Vec<_> = costs.iter().filter(|c| cost::matches(c, only.as_deref())).collect();
                let (files, errors) = match p { Ok(p) => (p.files, vec![]), Err(e) => e };
                if json { println!("{}", cost::json(&files, &errors, &list)); return u8::from(!errors.is_empty()); }
                print!("{}", cost::render(&files, &list));
                if !errors.is_empty() { return diag::report(&(files, errors), false); }
                if list.is_empty() { eprintln!("{}", if only.is_some() { "ninguna función lleva ese texto en su nombre" } else { "no hay ninguna función" }); return u8::from(only.is_some()); }
                return 0;
            }
            match load(&path, json, false) { Ok(_) => { println!("{}", if json { "[]" } else { "sin errores" }); 0 } Err(c) => c }
        }
        "fmt" => format(&args[1..]),
        "lock" => lock(&args[1..]),
        "doc" => docs::main(&args[1..]),
        "repl" => {
            if let Some(a) = args.get(1) { eprintln!("`nexo repl` no lleva argumentos y hay `{a}`; un archivo se carga dentro, con `:load`"); return 2; }
            let person = std::io::IsTerminal::is_terminal(&std::io::stdin());
            if person { repl::interrupt::listen(); }
            let here = Path::new("");
            let project = match package::find(here).map(|d| package::settled(here).and_then(|()| package::graph(&d))).transpose() { Ok(g) => g, Err(e) => return diag::report(&e, false) };
            repl::run(&mut rt::Host::system(vec![]), person, project)
        }
        "test" => testing::main(&args[1..]),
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
            let (mut path, mut o, mut emit, mut json, mut hot) = (None, toolchain::Options::default(), false, false, true);
            let mut it = args[1..].iter();
            while let Some(a) = it.next() {
                match a.as_str() {
                    "-o" => match it.next() { Some(x) => o.output = PathBuf::from(x), None => { eprintln!("falta el nombre después de -o"); return 2; } },
                    "--cc" => match it.next() { Some(x) => o.cc = Some(x.clone()), None => { eprintln!("falta la ruta después de --cc"); return 2; } },
                    "-L" => match it.next() { Some(x) => o.folders.push(x.into()), None => { eprintln!("falta la carpeta después de -L"); return 2; } },
                    "--stack" => match it.next().ok_or("falta el tamaño después de --stack".to_owned()).and_then(|x| toolchain::stack_size(x)) { Ok(n) => o.stack = Some(n), Err(e) => { eprintln!("{e}"); return 2; } },
                    "--cpu" => match it.next().ok_or("falta el nombre después de --cpu".to_owned()).and_then(|x| toolchain::cpu_name(x)) { Ok(n) => o.cpu = Some(n), Err(e) => { eprintln!("{e}"); return 2; } },
                    "--map-path" => match it.next().ok_or("falta `CARPETA=NOMBRE` después de --map-path".to_owned()).and_then(|x| toolchain::renamed(x)) { Ok(n) => o.names.push(n), Err(e) => { eprintln!("{e}"); return 2; } },
                    "--debug" => o.debug = true,
                    "--emit-c" => emit = true,
                    "--no-hot" => hot = false,
                    "--times" => times::start(),
                    "--python" => o.shared = true,
                    "--json" => json = true,
                    x if x.starts_with('-') => { eprintln!("opción desconocida: {x}"); return 2; }
                    x => path = Some(x.to_owned()),
                }
            }
            if !o.names.is_empty() && hot && !o.shared && !emit { eprintln!("`--map-path` va con `--no-hot`: un ejecutable que se puede cambiar en marcha guarda dónde está su código"); return 2; }
            if json && !o.shared { eprintln!("`--json` va con `--python`; para ver los errores de un programa en JSON, `nexo check --json`"); return 2; }
            if o.shared && o.stack.is_some() { eprintln!("`--stack` es de un ejecutable: un módulo de Python usa la pila de quien lo llama"); return 2; }
            let (path, project) = match program(path.as_deref(), "build programa.n [-o salida]", json) { Ok(p) => p, Err(c) => return c };
            if o.shared { return build_python(&path, project, o, emit, json); }
            let mut p = match load(&path, false, true) { Ok(p) => p, Err(c) => return c };
            toolchain::rename(&mut p.files, &o.names);
            o.links = p.links.clone();
            if emit {
                if o.cpu.is_some() { eprintln!("`--cpu` es del compilador de C, y con `--emit-c` no se usa ninguno"); return 2; }
                let code = o.stack.map_or_else(String::new, |n| format!("#define NX_STACK_BYTES {n}\n")) + &cgen::generate(&p);
                if o.output.as_os_str().is_empty() { print!("{code}"); return 0; }
                return match std::fs::write(&o.output, code) { Ok(()) => 0, Err(e) => { eprintln!("error: {e}"); 2 } };
            }
            if o.output.as_os_str().is_empty() {
                let name = match project { Some((dir, name)) => dir.join(name), None => PathBuf::from(&path).with_extension("") };
                o.output = name.with_extension(std::env::consts::EXE_EXTENSION);
            }
            if hot { o.hot = Some(vivo::id(&path, &p, &o)); }
            match toolchain::build_program(&p, &o) { Ok(()) => { vivo::save(&path, &p, &o); 0 } Err(e) => { eprintln!("error: {e}"); 2 } }
        }
        // La llama un ejecutable en marcha cuando cambia su código (rt/nx_hot.h).
        "recarga" => vivo::help(args.get(1).map_or("", String::as_str)),
        x if x.ends_with(".n") => { eprintln!("uso: nexo run {x}"); 2 }
        x => { eprintln!("orden desconocida: {x}\n\n{HELP}"); 2 }
    }
}
