//! Lo que tarda y ocupa un programa de Nexo frente al mismo en Rust y en C++.
//!
//! En la batería, los pares de `medidas/velocidad` y el informe de envíos se compilan con Nexo y con Rust, tienen que dar lo mismo,
//! y falla si Nexo se pasa del tope que tiene cada uno. Los topes dejan sitio al ruido: avisan de un paso atrás de verdad.
//! La medida entera, también con C++ y con el archivo de un millón de líneas, es aparte:
//!
//!     cargo test --release --test velocidad -- --ignored --nocapture
//!
//! C++ va con `CXX`, o `cl` en Windows y `g++` en lo demás; sin él, su columna queda vacía. `NEXO_ANTES` es otro compilador de Nexo
//! con el que comparar, y `NEXO_MEDIDA`, parte del nombre de lo que se quiere medir. Lo medido está en `medidas/velocidad.md`.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Instant;

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

/// Un programa: su fuente en Nexo, la de los otros dos (sin extensión) y cuántas veces lo de Rust puede tardar, en
/// Linux con clang y en Windows con Visual C++, y ocupar.
struct Pair { name: &'static str, nexo: &'static str, other: &'static str, time: [f64; 2], memory: f64 }

const PAIRS: &[Pair] = &[
    Pair { name: "envíos, copiando las claves", nexo: "ejemplos/validacion/envios/main.n", other: "envios_copia", time: [1.4, 1.9], memory: 1.5 },
    Pair { name: "envíos, con vistas", nexo: "medidas/velocidad/envios_vistas.n", other: "envios_vistas", time: [1.4, 1.9], memory: 1.5 },
    Pair { name: "palabras", nexo: "medidas/velocidad/palabras.n", other: "palabras", time: [1.6, 1.9], memory: 3.5 },
    Pair { name: "claves", nexo: "medidas/velocidad/claves.n", other: "claves", time: [1.9, 1.9], memory: 1.5 },
    Pair { name: "listas", nexo: "medidas/velocidad/listas.n", other: "listas", time: [1.9, 2.6], memory: 1.7 },
    Pair { name: "MATMUL", nexo: "medidas/velocidad/bateria/g1/MATMUL/main.n", other: "bateria/g1/MATMUL/main", time: [1.5, 1.9], memory: 1.7 },
    Pair { name: "STENCIL", nexo: "medidas/velocidad/bateria/g1/STENCIL/main.n", other: "bateria/g1/STENCIL/main", time: [1.8, 1.9], memory: 1.7 },
    Pair { name: "LEV", nexo: "medidas/velocidad/bateria/g1/LEV/main.n", other: "bateria/g1/LEV/main", time: [1.5, 1.9], memory: 2.0 },
    Pair { name: "BFS", nexo: "medidas/velocidad/bateria/g2/bfs/main.n", other: "bateria/g2/bfs/main", time: [1.8, 1.9], memory: 1.7 },
    Pair { name: "RADIX", nexo: "medidas/velocidad/bateria/g2/radix/main.n", other: "bateria/g2/radix/main", time: [1.8, 1.9], memory: 1.7 },
    Pair { name: "KMP", nexo: "medidas/velocidad/bateria/g2/kmp/main.n", other: "bateria/g2/kmp/main", time: [1.5, 1.9], memory: 1.7 },
    Pair { name: "MAP", nexo: "medidas/velocidad/bateria/g3/MAP/main.n", other: "bateria/g3/MAP/main", time: [1.8, 1.9], memory: 1.7 },
    Pair { name: "CRC32", nexo: "medidas/velocidad/bateria/g3/CRC32/main.n", other: "bateria/g3/CRC32/main", time: [1.5, 1.9], memory: 1.7 },
    Pair { name: "RLE", nexo: "medidas/velocidad/bateria/g3/RLE/main.n", other: "bateria/g3/RLE/main", time: [1.5, 1.9], memory: 2.3 },
    Pair { name: "cuerpos", nexo: "medidas/velocidad/cuerpos.n", other: "cuerpos", time: [1.8, 2.2], memory: 2.0 },
];

/// Segundos de procesador y MB de una vuelta.
#[derive(Clone, Copy)]
struct Cost { seconds: f64, megas: f64 }

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn wait(child: Child) -> (bool, Cost) {
    unsafe extern "C" { fn wait4(pid: i32, status: *mut i32, options: i32, usage: *mut [i64; 18]) -> i32; }
    let (mut status, mut usage) = (0, [0i64; 18]);
    let pid = child.id() as i32;
    assert_eq!(unsafe { wait4(pid, &mut status, 0, &mut usage) }, pid);
    // En macOS las millonésimas son de 32 bits, y la memoria va en bytes.
    let seconds = (usage[0] + usage[2]) as f64 + (usage[1] as i32 + usage[3] as i32) as f64 / 1e6;
    (status == 0, Cost { seconds, megas: usage[4] as f64 / if cfg!(target_os = "macos") { 1048576.0 } else { 1024.0 } })
}

#[cfg(windows)]
fn wait(mut child: Child) -> (bool, Cost) {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryProcessCycleTime(process: *mut c_void, cycles: *mut u64) -> i32;
        fn QueryThreadCycleTime(thread: *mut c_void, cycles: *mut u64) -> i32;
        fn GetCurrentThread() -> *mut c_void;
        fn K32GetProcessMemoryInfo(process: *mut c_void, out: *mut [usize; 9], size: u32) -> i32;
    }
    // Windows cuenta los segundos de un proceso de quince en quince milésimas. Los ciclos, de uno en uno: aquí se ve cuántos da
    // en un segundo un hilo que no para, y vale la vez que menos le han interrumpido.
    static HERTZ: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    let hertz = *HERTZ.get_or_init(|| (0..10).map(|_| unsafe {
        let (mut a, mut b, from) = (0, 0, Instant::now());
        QueryThreadCycleTime(GetCurrentThread(), &mut a);
        while from.elapsed().as_millis() < 20 {}
        QueryThreadCycleTime(GetCurrentThread(), &mut b);
        (b - a) as f64 / from.elapsed().as_secs_f64()
    }).fold(0.0, f64::max));
    let good = child.wait().unwrap().success();
    let (mut cycles, mut memory) = (0u64, [0usize; 9]);
    assert!(unsafe { QueryProcessCycleTime(child.as_raw_handle(), &mut cycles) } != 0);
    assert!(unsafe { K32GetProcessMemoryInfo(child.as_raw_handle(), &mut memory, 72) } != 0);
    // Lo primero son dos números de 32 bits; lo segundo, el máximo que ha ocupado.
    (good, Cost { seconds: cycles as f64 / hertz, megas: memory[1] as f64 / 1048576.0 })
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn wait(mut child: Child) -> (bool, Cost) {
    let from = Instant::now();
    (child.wait().unwrap().success(), Cost { seconds: from.elapsed().as_secs_f64(), megas: 1.0 })
}

/// Deja este programa, y los que lance, en una sola CPU. Si no se puede, se mide igual.
fn stay_in_one_cpu() {
    #[cfg(target_os = "linux")]
    unsafe {
        unsafe extern "C" { fn sched_setaffinity(pid: i32, size: usize, mask: *const [u64; 16]) -> i32; }
        let mut mask = [0u64; 16];
        mask[0] = 4;
        sched_setaffinity(0, 128, &mask);
    }
    #[cfg(windows)]
    unsafe {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut std::ffi::c_void;
            fn SetProcessAffinityMask(process: *mut std::ffi::c_void, mask: usize) -> i32;
        }
        SetProcessAffinityMask(GetCurrentProcess(), 4);
    }
}

fn root() -> &'static Path { Path::new(env!("CARGO_MANIFEST_DIR")) }

fn build(c: &mut Command) {
    let out = c.output().unwrap_or_else(|e| panic!("{c:?}: {e}"));
    assert!(out.status.success(), "{c:?}\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}

struct Built { name: &'static str, args: Vec<String>, exes: Vec<(&'static str, PathBuf)> }

/// Compila el par: Nexo, Rust y, si se pide y lo hay, C++.
fn make(p: &Pair, dir: &Path, data: &str, all: bool) -> Built {
    let source = |end: &str| root().join("medidas/velocidad").join(format!("{}.{end}", p.other));
    let exe = |who: &str| dir.join(format!("{}-{who}.exe", p.other.replace('/', "-")));
    let nexo = |which: &str, to: PathBuf| build(Command::new(which).arg("build").arg(root().join(p.nexo)).arg("-o").arg(to));
    nexo(NEXO, exe("nexo"));
    build(Command::new(std::env::var("RUSTC").unwrap_or("rustc".into())).args(["--edition", "2021", "-C", "opt-level=3", "-A", "warnings"]).arg(source("rs")).arg("-o").arg(exe("rust")));
    let mut exes = vec![("nexo", exe("nexo")), ("rust", exe("rust"))];
    if all {
        if let Ok(old) = std::env::var("NEXO_ANTES") {
            nexo(&old, exe("antes"));
            exes.push(("antes", exe("antes")));
        }
        let cc = std::env::var("CXX").unwrap_or(if cfg!(windows) { "cl".into() } else { "g++".into() });
        let mut c = Command::new(&cc);
        c.current_dir(dir);
        if cfg!(windows) { c.args(["/nologo", "/O2", "/std:c++20", "/EHsc", "/utf-8", "/DNDEBUG"]).arg(source("cpp")).arg(format!("/Fe:{}", exe("cpp").display())); }
        // Sin juntar una suma y un producto en una sola cuenta, que en ARM es lo normal y da otros decimales: ni Nexo ni Rust lo hacen.
        else { c.args(["-O3", "-std=c++20", "-DNDEBUG", "-ffp-contract=off"]).arg(source("cpp")).arg("-o").arg(exe("cpp")); }
        match c.output() {
            Ok(out) if out.status.success() => exes.push(("c++", exe("cpp"))),
            Ok(out) => panic!("{c:?}\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
            Err(_) => println!("Sin C++: no está `{cc}`"),
        }
    }
    let args = if p.other.starts_with("envios") { vec![data.to_string()] } else if p.other.starts_with("bateria") { input(p.name, dir) } else { vec![] };
    Built { name: p.name, args, exes }
}

/// Una vuelta de cada uno, intercaladas. Todos tienen que escribir lo mismo.
fn round(b: &Built, costs: &mut [Vec<Cost>]) {
    let mut first = None;
    for (i, (who, exe)) in b.exes.iter().enumerate() {
        let out = exe.with_extension("txt");
        let mut c = Command::new(exe);
        c.args(&b.args).stdout(Stdio::from(std::fs::File::create(&out).unwrap()));
        if (*who == "nexo" || *who == "antes") && exe.to_string_lossy().contains("envios_copia") { c.args(["--formato", "json", "--max-rechazos", "20000", "--registro", "error"]); }
        let (good, cost) = wait(c.spawn().unwrap());
        assert!(good, "{exe:?} ha fallado");
        costs[i].push(cost);
        let said = std::fs::read_to_string(&out).unwrap().replace('\r', "");
        match &first {
            None => first = Some(said),
            Some(text) => assert!(*text == said, "{}: {exe:?} no escribe lo mismo que Nexo", b.name),
        }
    }
}

/// El archivo de la prueba de envíos: `lines` líneas, con dieciséis de cada mil malas, cada una por algo distinto.
fn shipments(path: &Path, lines: usize) {
    let countries: Vec<&str> = "AR BR CL CO CU DO EC GT HN MX PE VE".split(' ').collect();
    // Según sale: lo que ocupe este programa cuenta, en Linux, en lo que ocupan los que lanza.
    let mut out = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    for i in 1..=lines {
        let (id, country, weight, price, done) = (format!("PKG-{i:07}"), countries[i * 7 % 12], (i * 73 % 70001).to_string(), (i * 191 % 999999).to_string(), if i % 3 > 0 { "si" } else { "no" });
        let line = match i % 500 {
            0 => format!("{id};ZZ;{weight};{price};{done}\n"),
            25 => format!("{id};{country};4x0;{price};{done}\n"),
            50 => format!("{id};{country};{weight};-1;{done}\n"),
            75 => format!("PKG-{:07};{country};{weight};{price};{done}\n", i - 1),
            100 => format!(" ;{country};{weight};{price};{done}\n"),
            125 => format!("{id};{country};70001;{price};{done}\n"),
            150 => format!("{id};{country};{weight}\n"),
            175 => format!("{id};{country};{weight};9999999999999999999;{done}\n"),
            200 => "# observacion\n".into(),
            225 => "\n".into(),
            _ => format!("{id};{country};{weight};{price};{done}\n"),
        };
        out.write_all(line.as_bytes()).unwrap();
    }
    out.flush().unwrap();
}

/// El archivo de cada programa de la batería (`medidas/velocidad/bateria`), siempre el mismo, y lo que hay que decirle.
fn input(name: &str, dir: &Path) -> Vec<String> {
    const NAMES: [&str; 9] = ["MATMUL", "STENCIL", "LEV", "RADIX", "BFS", "KMP", "MAP", "CRC32", "RLE"];
    let path = dir.join(format!("{name}.bin"));
    // Según sale, como el de envíos.
    let mut out = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
    let mut x: u32 = 0x31415926 ^ (NAMES.iter().position(|n| *n == name).unwrap() as u32 + 1);
    let mut r = || { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x };
    let mut put = |b: &[u8]| out.write_all(b).unwrap();
    let mut more = vec![path.to_str().unwrap().to_owned()];
    let mut say = |s: &str| more.extend(s.split(' ').map(str::to_owned));
    match name {
        "MATMUL" => { say("512"); for _ in 0..2 * 512 * 512 { put(&[r() as u8 & 15]); } }
        "STENCIL" => { say("2048 2048"); for _ in 0..2048 * 2048 { put(&[r() as u8]); } }
        "LEV" => { say("10000 10000"); for _ in 0..20000 { put(&[b"ACGT"[r() as usize & 3]]); } }
        "RADIX" => for i in 0..3_000_000 { let v = r(); put(&(if i % 16 > 0 { v & 0xfffff } else { v }).to_le_bytes()); },
        "BFS" => for i in 0..300_000u32 { for j in 0..8 { put(&(if j > 0 { r() % 300_000 } else { (i + 1) % 300_000 }).to_le_bytes()); } },
        "KMP" => {
            let (n, word) = (24usize << 20, b"abababacababaca");
            let other = dir.join("KMP.pat");
            std::fs::write(&other, word).unwrap();
            say(other.to_str().unwrap());
            // La palabra buscada está cada 4096 letras desde la 17.
            for i in 0..n { let v = 97 + (r() % 3) as u8; let at = i.wrapping_sub(17) % 4096; put(&[if i >= 17 && at < word.len() && i - at < n - word.len() + 1 { word[at] } else { v }]); }
        }
        "MAP" => for _ in 0..1_500_000 { let (a, b) = (r() % 350_000, r() % 1000); put(format!("{a:012x} {b:03}").as_bytes()); },
        "CRC32" => for _ in 0..32usize << 20 { put(&[r() as u8]); },
        _ => {
            let mut left = 16usize << 20;
            while left > 0 { let v = r(); let run = if v & 4 > 0 { v % 512 } else { v % 4 } + 1; let c = r() as u8; for _ in 0..(run as usize).min(left) { put(&[c]); left -= 1; } }
        }
    }
    out.flush().unwrap();
    more
}

fn least(costs: &[Cost]) -> Cost {
    costs.iter().fold(Cost { seconds: f64::MAX, megas: f64::MAX }, |a, c| Cost { seconds: a.seconds.min(c.seconds), megas: a.megas.min(c.megas) })
}

fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn nexo_stays_close_to_rust() {
    let dir = folder("velocidad");
    let data = dir.join("envios.csv");
    shipments(&data, 300_000);
    let data = data.to_str().unwrap();
    let built: Vec<Built> = std::thread::scope(|s| {
        let all: Vec<_> = PAIRS.iter().map(|p| { let dir = &dir; s.spawn(move || make(p, dir, data, false)) }).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let limit = |p: &Pair| p.time[usize::from(cfg!(windows))];
    let mut bad = vec![];
    for (p, b) in PAIRS.iter().zip(&built) {
        let mut costs = vec![vec![]; b.exes.len()];
        // Con la máquina ocupada hacen falta más vueltas para que cada uno tenga una buena.
        let mut over = String::new();
        for turn in 0..15 {
            round(b, &mut costs);
            if turn < 2 { continue; }
            let (nexo, rust) = (least(&costs[0]), least(&costs[1]));
            let (time, memory) = (nexo.seconds / rust.seconds, nexo.megas / rust.megas);
            println!("{}: {:.3} s y {:.0} MB; Rust {:.3} s y {:.0} MB ({time:.2} y {memory:.2} veces)", b.name, nexo.seconds, nexo.megas, rust.seconds, rust.megas);
            over = if time > limit(p) || memory > p.memory { format!("{}: {time:.2} veces lo que tarda Rust, con tope {}, y {memory:.2} veces lo que ocupa, con tope {}", b.name, limit(p), p.memory) } else { String::new() };
            if over.is_empty() { break; }
        }
        if !over.is_empty() { bad.push(over); }
    }
    assert!(bad.is_empty(), "Nexo va peor que cuando se midió (medidas/velocidad.md):\n{}", bad.join("\n"));
}

#[test]
#[ignore = "es la medida entera: tarda un par de minutos y pide la máquina libre"]
fn measure_everything() {
    let dir = folder("velocidad-entera");
    let data = dir.join("envios.csv");
    shipments(&data, 1_000_000);
    let only = std::env::var("NEXO_MEDIDA").unwrap_or_default();
    let built: Vec<Built> = PAIRS.iter().filter(|p| p.name.contains(&only)).map(|p| make(p, &dir, data.to_str().unwrap(), true)).collect();
    stay_in_one_cpu();
    let from = Instant::now();
    println!("| Programa | Nexo antes | Nexo | Rust | C++ | Nexo / Rust | Nexo / C++ |\n|---|---|---|---|---|---|---|");
    for b in &built {
        let mut costs = vec![vec![]; b.exes.len()];
        round(b, &mut costs);
        for c in &mut costs { c.clear(); }
        for _ in 0..9 { round(b, &mut costs); }
        let middle: Vec<Cost> = costs.iter().map(|c| {
            let of = |f: fn(&Cost) -> f64| { let mut v: Vec<f64> = c.iter().map(f).collect(); v.sort_by(f64::total_cmp); v[v.len() / 2] };
            Cost { seconds: of(|c| c.seconds), megas: of(|c| c.megas) }
        }).collect();
        let of = |who: &str| b.exes.iter().position(|e| e.0 == who).map(|i| middle[i]);
        let cell = |who: &str| of(who).map_or("—".to_string(), |c| format!("{:.3} s, {:.0} MB", c.seconds, c.megas));
        let times = |who: &str| of(who).map_or("—".to_string(), |c| format!("{:.2}", middle[0].seconds / c.seconds));
        println!("| {} | {} | {} | {} | {} | {} | {} |", b.name, cell("antes"), cell("nexo"), cell("rust"), cell("c++"), times("rust"), times("c++"));
    }
    println!("{:.0} s en total", from.elapsed().as_secs_f64());
}
