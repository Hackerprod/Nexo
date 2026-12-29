//! `nexo check --trust`: en qué se confía sin comprobarlo (D16 R15). Que no falte nada se mira contra el programa que de verdad
//! se ejecuta, y las tablas de `CONTRATO.md` son las que da el compilador.
use nexo::ir::{Inst, Program};
use nexo::trust::{self, Kind, LANGUAGE, LEAVES};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> &'static Path { Path::new(env!("CARGO_MANIFEST_DIR")) }

#[test]
fn the_contract_has_the_tables_of_the_compiler() {
    // También lo que solo usa el compilador escrito en Nexo, `std.raw`. SAFETY: antes que nada, y nadie más lo cambia.
    unsafe { std::env::set_var("NEXO_INTERNO", "1") };
    let r = trust::library();
    let said: BTreeSet<_> = LEAVES.iter().chain(LANGUAGE).map(|l| l.0.to_owned()).collect();
    assert_eq!(said.len(), LEAVES.len() + LANGUAGE.len(), "alguna está dos veces");
    let real: BTreeSet<_> = r.symbols.iter().filter(|s| s.kind == Kind::Runtime).map(|s| s.symbol.clone().unwrap()).collect();
    assert_eq!(said, real, "`LEAVES`, de src/trust.rs, no nombra las que hay en std/");
    // Cada una está en los dos motores, y no sobra ninguna.
    let extra: Vec<_> = nexo::rt::NAMES.iter().filter(|n| !real.contains(**n)).collect();
    assert!(extra.is_empty(), "nadie las usa: {extra:?}");

    let path = root().join("CONTRATO.md");
    let text = std::fs::read_to_string(&path).unwrap().replace('\r', "");
    let (from, to) = ("<!-- inventario: lo escribe el compilador -->\n", "<!-- fin del inventario -->");
    let (before, rest) = text.split_once(from).unwrap();
    let (now, after) = rest.split_once(to).unwrap();
    let want = trust::tables(&r);
    if std::env::var("NEXO_CONTRATO").is_ok_and(|x| x == "escribir") { std::fs::write(&path, format!("{before}{from}{want}{to}{after}")).unwrap(); return; }
    let other = now.lines().zip(want.lines()).find(|(a, b)| a != b);
    assert!(now == want, "CONTRATO.md no dice lo que hay, desde aquí: {other:?}\nSe vuelve a escribir con NEXO_CONTRATO=escribir cargo test --test confianza");
}

/// Los nombres de fuera de Nexo a los que llega un programa desde `Main`, mirando las instrucciones que se ejecutan.
fn reached(p: &Program) -> BTreeSet<String> {
    let (mut seen, mut work, mut out) = (BTreeSet::new(), vec![p.main], BTreeSet::new());
    while let Some(f) = work.pop() {
        if !seen.insert(f) { continue; }
        let f = &p.funcs[f as usize];
        work.extend(f.task.and_then(|t| t.closer));
        for i in &f.code {
            if let Inst::Raw(..) | Inst::CallExt(..) = i { out.insert(trust::outside(i).unwrap().to_owned()); }
            match i {
                Inst::Call(_, g, _) | Inst::MakeFuture(_, g, ..) | Inst::Static(_, g) => work.push(*g),
                Inst::MakeClosure(l, _) => if let nexo::ir::TyDef::Closure { func, .. } = &p.types[f.locals[*l as usize].ty as usize] { work.push(*func) },
                Inst::MakeGen(l, _) => if let nexo::ir::TyDef::Gen { func, .. } = &p.types[f.locals[*l as usize].ty as usize] { work.push(*func) },
                Inst::CallC(_, n, _) => { out.insert(p.foreign[*n as usize].symbol.clone()); }
                _ => {}
            }
        }
    }
    out
}

/// En todos los programas válidos del contrato y en los ejemplos, lo que se ejecuta está en el inventario, y como usado.
#[test]
fn nothing_that_runs_is_missing() {
    let mut all: Vec<PathBuf> = vec![];
    for folder in ["contrato/valido", "ejemplos", "ejemplos/validacion"] {
        for e in std::fs::read_dir(root().join(folder)).unwrap() {
            let p = e.unwrap().path();
            all.extend([p.join("raiz.n"), p.join("main.n"), p].into_iter().filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "n")));
        }
    }
    all.sort();
    assert!(all.len() > 300, "solo hay {}", all.len());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get().min(4)) {
        std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, || while let Some(path) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let (name, src) = (path.to_string_lossy(), std::fs::read_to_string(path).unwrap());
            let (p, r) = trust::compile(&name, &src);
            let p = p.unwrap_or_else(|e| panic!("{name}: {:?}", e.1));
            if !src.contains("fn Main(") { continue; }
            let known: BTreeSet<_> = r.symbols.iter().filter(|s| s.used).filter_map(|s| s.symbol.clone()).collect();
            let missing: Vec<_> = reached(&p).into_iter().filter(|n| !known.contains(n)).collect();
            assert!(missing.is_empty(), "{name}: el inventario no dice {missing:?}");
        }).unwrap();
    });
}

fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nexo_confianza_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (f, text) in files { let p = dir.join(f); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, text).unwrap(); }
    dir
}
fn nexo(dir: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_nexo")).current_dir(dir).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).replace('\r', "") + &String::from_utf8_lossy(&o.stderr).replace('\r', ""))
}

/// Una librería de C, un módulo de confianza de un paquete, lo que se alcanza por una closure, un genérico sin usar y un nombre reexportado.
#[test]
fn a_program_with_its_own_trust() {
    let dir = folder("propio", &[
        ("nexo.toml", "[package]\nname = \"app\"\nversion = \"1.0.0\"\nroot = \"main.n\"\n\n[dependencies]\ncaja = { path = \"caja\" }\n"),
        ("main.n", "@link(\"m\") unsafe mod c;\nuse caja;\nfn Raiz(x: view I64) -> F64 { return c.Raiz(F64(x)); }\nfn Main() {\n    let f = fn (x: view I64) -> F64 { return Raiz(x) + c.Otra(1.0); };\n    Print(f(9)); Print(caja.Una(4));\n}\n"),
        ("c.n", "@extern(\"sqrt\") pub fn Raiz(x: view F64) -> F64 with no_io, no_alloc, no_block;\n@extern(\"fabs\") pub fn Otra(x: view F64) -> F64 with unrestricted;\n@extern(\"free\") pub fn Nunca(x: view F64) with unrestricted;\n@close(\"cerrar\") pub struct Cosa;\n"),
        ("caja/nexo.toml", "[package]\nname = \"caja\"\nversion = \"2.1.0\"\nroot = \"main.n\"\n"),
        ("caja/main.n", "unsafe mod dentro;\npub use dentro.Una;\n"),
        ("caja/dentro.n", "use std.mem;\nuse std.mem.RawAllocation;\n/// Guarda y saca.\npub fn Una(x: view I64) -> I64 with unrestricted {\n    var b: RawAllocation<I64> = mem.Allocate<I64>(1);\n    mem.Init(edit b, 0, x);\n    return mem.Take(edit b, 0);\n}\nfn Suelta<T>(b: edit RawAllocation<T>) -> T { return mem.Take(edit b, 0); }\n"),
    ]);
    let (code, out) = nexo(&dir, &["lock"]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = nexo(&dir, &["check", "--trust", "main.n"]);
    assert_eq!(code, 0, "{out}");
    for want in [
        "c.n: módulo de confianza, con la librería de C `m`\n",
        "  1: `Raiz` llama a `sqrt`, de C; se cree que cumple `no_io`, `no_alloc`, `no_block`\n      la llama `Raiz`\n",
        "  2: `Otra` llama a `fabs`, de C, que no promete nada\n      la llama `Main`\n",
        "  3: `Nunca` llama a `free`, de C, que no promete nada\n  4: `Cosa` se cierra con `cerrar`, de C\n",
        "dentro.n: módulo de confianza, del paquete `caja` 2.1.0\n",
        "  4: `Una` es Nexo, y usa `std.mem.Allocate`, `std.mem.Init`, `std.mem.Take`\n      la llama `Main`\n",
        "  9: `Suelta` es Nexo, y usa `std.mem.Take`\n",
        "`mem_take`",
    ] { assert!(out.contains(want), "falta {want}\n{out}"); }

    let (code, out) = nexo(&dir, &["check", "--trust", "--json", "main.n"]);
    assert_eq!(code, 0, "{out}");
    for want in [
        "\"errors\":[]", "\"links\":[\"m\"],\"package\":{\"name\":\"app\",\"version\":\"1.0.0\",\"checksum\":\"sha256:",
        "\"package\":{\"name\":\"caja\",\"version\":\"2.1.0\",\"checksum\":\"sha256:",
        "\"name\":\"c.Raiz\",\"kind\":\"c\",\"symbol\":\"sqrt\",\"module\":\"c\",\"file\":\"c.n\",\"line\":1,",
        "\"signature\":\"@extern(\\\"sqrt\\\") pub fn Raiz(x: view F64) -> F64 with no_io, no_alloc, no_block\",\"effects\":[],\"promises\":[\"no_io\",\"no_alloc\",\"no_block\"]",
        "\"effects\":[\"alloc\",\"io\",\"block\"],\"promises\":[\"unrestricted\"]", "\"hooks\":[{\"does\":\"drop\",\"type\":\"Cosa\"}]",
        "\"name\":\"caja.dentro.Suelta\",\"kind\":\"trusted\",\"symbol\":null",
        "\"name\":\"std.mem.Take\",\"kind\":\"runtime\",\"symbol\":\"mem_take\",\"module\":\"std.mem\"", "\"used\":true,\"used_by\":[\"caja.dentro.Suelta\",\"caja.dentro.Una\"]",
    ] { assert!(out.contains(want), "falta {want}\n{out}"); }
    // Lo que no usa nadie de la biblioteca no se dice.
    assert!(!out.contains("net_open") && !out.contains("sin clase"), "{out}");

    std::fs::write(dir.join("main.n"), "fn Main() { Print(x); }\n").unwrap();
    let (code, out) = nexo(&dir, &["check", "--trust", "--json", "main.n"]);
    assert!(code == 1 && out.contains("\"errors\":[{") && out.contains("\"functions\":[]"), "{out}");
    let alone = folder("solo", &[("main.n", "fn Main() { }\n")]);
    let (code, out) = nexo(&alone, &["check", "--trust", "main.n"]);
    assert!(code == 0 && out.starts_with("El programa no tiene módulos de confianza ni librerías de C.\n"), "{out}");
    assert_eq!(nexo(&dir, &["check", "--trust", "--costs", "main.n"]).0, 2);
    for d in [dir, alone] { let _ = std::fs::remove_dir_all(&d); }
}
