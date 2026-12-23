//! Tablas y listas de región con operaciones al azar. El mismo programa por filas, por columnas y
//! sobre la lista corriente, en los dos motores, tiene que escribir lo mismo.
//! `NEXO_TABLAS=200` hace más; `NEXO_SEMILLA` empieza por otra.
use std::fmt::Write;
use std::path::Path;
use std::process::Command;

struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
    fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str { of[self.roll(of.len())] }
}

const TYPES: [&str; 6] = ["I64", "F32", "String", "Array<I64>", "Option<String>", "Bool"];
fn value(d: &mut Dice, t: &str) -> String {
    let n = d.roll(50);
    match t {
        "I64" => format!("{n}"), "F32" => format!("{n}.5"), "String" => format!("\"t{n}\""), "Array<I64>" => format!("[{n}, {}]", n + 1),
        "Bool" => (if n < 25 { "true" } else { "false" }).into(), _ => if n < 25 { "None".into() } else { format!("Some(\"o{n}\")") },
    }
}
/// Una sentencia que cambia el campo `f` de tipo `t`.
fn change(d: &mut Dice, f: &str, t: &str) -> String {
    let n = d.roll(9);
    match (t, d.roll(3)) {
        ("I64", 0) => format!("{f} += {n};"), ("I64", _) => format!("Sube(edit {f}, {n});"), ("F32", 0) => format!("{f} *= 2.0;"),
        ("String", 0) => format!("{f} = \"{{{f}}}{n}\";"), ("String", 1) => format!("edit {f}.Append(\"+\");"),
        ("Array<I64>", 0) => format!("Push(edit {f}, {n});"), ("Array<I64>", 1) => format!("{f}[0] += {n};"),
        ("Option<String>", 0) => format!("match edit {f} {{ Some(edit s) => {{ s = \"{{s}}.\"; }}, None => {{ }} }}"),
        ("Bool", _) => format!("{f} = not {f};"),
        _ => format!("{f} = {};", value(d, t)),
    }
}

struct Row { fields: Vec<&'static str> }
impl Row {
    fn new(d: &mut Dice) -> Self { Self { fields: (0..=d.roll(5)).map(|_| TYPES[d.roll(TYPES.len())]).collect() } }
    fn make(&self, d: &mut Dice) -> String { format!("Fila({})", self.fields.iter().map(|t| value(d, t)).collect::<Vec<_>>().join(", ")) }
    fn any(&self, d: &mut Dice, of: &str) -> String { let k = d.roll(self.fields.len()); change(d, &format!("{of}.c{k}"), self.fields[k]) }
    fn body(&self, d: &mut Dice) -> String {
        match d.roll(9) {
            0 => format!("Toca(edit p, {});", d.roll(9)),
            1 => format!("edit p.Suyo({});", d.roll(9)),
            2 => format!("let f = fn [edit p](n: view I64) {{ {} }}; edit f(1); edit f(2); Drop(f); {}", self.any(d, "p"), self.any(d, "p")),
            3 => format!("p = {};", self.make(d)),
            4 => format!("let q = Replace(edit p, {}); Print(q);", self.make(d)),
            5 => "let g = fn [view p]() -> String { return p.Format(); }; Print(g());".into(),
            6 => format!("if p == {} {{ continue; }} else {{ {} }}", self.make(d), self.any(d, "p")),
            _ => format!("{} {}", self.any(d, "p"), self.any(d, "p")),
        }
    }
}

/// Las formas de decir lo mismo en una tabla, en una lista de región y en un Array.
struct Way { head: &'static str, open: &'static str, exclusive: &'static str, over: &'static str, row: &'static str, edit_row: &'static str, set: &'static str, close: &'static str }
const TABLE: Way = Way { head: "Todo(Table<Fila, L>.FromValues(filas));", open: "fn Todo<L: TableLayout>(inicio: view Table<Fila, L>) { var t = inicio;", exclusive: "with t.PrepareUnique() as v", over: "v", row: "t.Row", edit_row: "v.Row", set: "edit t.Set(I, F);", close: "}" };
const LIST: Way = Way { head: "Todo(filas);", open: "fn Todo(inicio: view Array<Fila>) { var t = inicio;", exclusive: "", over: "t", row: "t", edit_row: "t", set: "t[I] = F;", close: "}" };
const REGION: Way = Way { head: "Todo(filas);", open: "fn Todo(inicio: view Array<Fila>) { region r(capacity: 1000000) { var t = memory.CopyArray(inicio, using: r);", exclusive: "", over: "t", row: "t", edit_row: "t", set: "t[I] = F;", close: "} }" };

fn program(seed: u64, way: &Way, layout: &str) -> String {
    let d = &mut Dice(seed * 7919 + 13);
    for _ in 0..5 { d.roll(2); }
    let row = Row::new(d);
    let at = |w: &str, i: &str| if w.contains('.') { format!("{w}({i})") } else { format!("{w}[{i}]") };
    let mut o = String::from("use std.memory;\nuse std.table.{Table, TableLayout, Aos, Soa};\n@derive(Format, PartialEq)\nstruct Fila {\n");
    for (i, t) in row.fields.iter().enumerate() { let _ = writeln!(o, "c{i}: {t};"); }
    let _ = write!(o, "}}\nfn Sube(n: edit I64, x: view I64) {{ n += x; }}\nfn Toca(p: edit Fila, n: view I64) {{ {} {} }}\nextend Fila {{ fn Suyo(self: edit, n: view I64) {{ {} }} }}\nfn Lee(p: view Fila) -> I64 {{ return p.Format().ByteLen(); }}\n", row.any(d, "p"), row.any(d, "p"), row.any(d, "self"));
    let _ = writeln!(o, "{}", way.open);
    for k in 0..12 {
        let i = d.roll(3);
        let _ = match d.roll(10) {
            0 => writeln!(o, "edit t.Push({});", row.make(d)),
            1 => writeln!(o, "Print(edit t.Pop()); edit t.Push({});", row.make(d)),
            2 => { let f = row.make(d); writeln!(o, "{}", way.set.replace('I', &i.to_string()).replace(" F)", &format!(" {f})")).replace("= F", &format!("= {f}"))) }
            3 => writeln!(o, "var i{k} = 0; while i{k} < t.Len() {{ let p = {}; i{k} += 1; Print(p); }}", at(way.row, &format!("i{k}"))),
            4 => writeln!(o, "for p in t {{ Print(Lee(p)); if p == {} {{ break; }} }}", at(way.row, &i.to_string())),
            5 => writeln!(o, "{} {{ {} }}", way.exclusive, row.any(d, &at(way.edit_row, &i.to_string()))),
            6 => writeln!(o, "{} {{ Toca(edit {}, 3); Print(Replace(edit {}, {})); }}", way.exclusive, at(way.edit_row, &i.to_string()), at(way.edit_row, "0"), row.make(d)),
            _ => writeln!(o, "{} {{ for edit p in {} {{ {} }} }}", way.exclusive, way.over, row.body(d)),
        };
        let _ = writeln!(o, "Print({});", d.pick(&["t", "t.Len()", "t.ToArray()"]).replace("t.ToArray()", if way.over == "t" && way.close == "}" { "t" } else { "t.ToArray()" }));
    }
    let _ = write!(o, "{}\nfn Main() {{ let filas = [{}, {}, {}]; {} }}\n", way.close, row.make(d), row.make(d), row.make(d), way.head.replace('L', layout));
    o
}

fn output(c: &mut Command) -> String {
    let o = c.output().unwrap();
    format!("{:?}\n{}{}", o.status.code(), String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).replace('\r', "")
}

#[test]
fn every_way_writes_the_same() {
    let number = |n: &str, or: u64| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (count, first) = (number("NEXO_TABLAS", 24), number("NEXO_SEMILLA", 1));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("tablas");
    std::fs::create_dir_all(&dir).unwrap();
    std::thread::scope(|s| for w in 0..4 {
        let dir = &dir;
        s.spawn(move || for seed in (first..first + count).filter(|n| n % 4 == w) {
            let mut want: Option<String> = None;
            for (name, way, layout) in [("lista", &LIST, ""), ("filas", &TABLE, "Aos"), ("columnas", &TABLE, "Soa"), ("region", &REGION, "")] {
                let file = dir.join(format!("{name}{seed}.n"));
                let exe = file.with_extension("exe");
                std::fs::write(&file, program(seed, way, layout)).unwrap();
                let nexo = || Command::new(env!("CARGO_BIN_EXE_nexo"));
                let run = output(nexo().arg("run").arg(&file));
                assert!(run.starts_with("Some(0)"), "{}:\n{run}", file.display());
                let want = want.get_or_insert_with(|| run.clone());
                assert!(run == *want, "{} interpretado:\n{run}\n--- la lista da:\n{want}", file.display());
                let built = output(nexo().arg("build").arg(&file).arg("-o").arg(&exe));
                assert!(built.starts_with("Some(0)"), "{}: {built}", file.display());
                let run = output(&mut Command::new(&exe));
                assert!(run == *want, "{} compilado:\n{run}\n--- la lista da:\n{want}", file.display());
                let _ = std::fs::remove_file(exe);
            }
        });
    });
}
