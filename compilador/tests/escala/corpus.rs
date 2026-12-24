//! Un programa sintético del tamaño que se pida, con muchos módulos y ninguno igual a otro: funciones
//! corrientes, tipos propios, genéricos y traits, préstamos, código derivado, closures, generadores y
//! errores. Todo lo que declara se ejecuta desde `Main`, que escribe una cuenta de cada módulo.
//! Es para medir la capacidad del compilador; no dice cómo es el día a día con un programa de verdad.
use std::fmt::Write as _;
use std::path::Path;

pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 { self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15); let mut z = self.0; z = (z ^ z >> 30).wrapping_mul(0xbf58476d1ce4e5b9); z = (z ^ z >> 27).wrapping_mul(0x94d049bb133111eb); z ^ z >> 31 }
    pub fn below(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize }
    fn pick(&mut self, xs: &[&'static str]) -> &'static str { xs[self.below(xs.len())] }
}

pub struct Corpus { pub files: Vec<(String, String)> }

impl Corpus {
    pub fn new(lines: usize) -> Corpus {
        let mut r = Rng(lines as u64);
        let mut files = vec![("comun.n".to_owned(), COMMON.to_owned())];
        let mut total = COMMON.lines().count();
        while total < lines {
            let text = module(files.len() - 1, &mut r);
            total += text.lines().count() + 2;
            files.push((format!("m{}.n", files.len() - 1), text));
        }
        let n = files.len() - 1;
        let mut main = String::from("mod comun;\n");
        for k in 0..n { let _ = writeln!(main, "mod m{k};"); }
        main += "\nfn Main() {\n    var total = 0;\n";
        for k in 0..n { let _ = writeln!(main, "    total = comun.Mezclar(total, m{k}.Ejecutar({k}));"); }
        main += "    Print(total);\n}\n";
        files.push(("main.n".into(), main));
        Corpus { files }
    }
    pub fn modules(&self) -> usize { self.files.len() - 2 }
    pub fn lines(&self) -> usize { self.files.iter().map(|f| f.1.lines().count()).sum() }
    pub fn write(&self, dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        for (name, text) in &self.files { std::fs::write(dir.join(name), text).unwrap(); }
    }
    /// Cambia un sitio de un archivo.
    pub fn replaced(&self, file: &str, old: &str, new: &str) -> (String, String) {
        let text = &self.files.iter().find(|f| f.0 == file).unwrap().1;
        assert!(text.contains(old), "{file} no lleva {old}");
        (file.to_owned(), text.replacen(old, new, 1))
    }
}

/// Lo que comparten todos los módulos.
const COMMON: &str = r#"pub trait Medible {
    fn Medida(self: view) -> I64 with no_alloc, no_io;
    fn Doble(self: view) -> I64 with no_alloc, no_io {
        return self.Medida().WrappingMul(2);
    }
}

@derive(Format, PartialEq, Order, Hash)
pub struct Marca {
    pub Origen: I64;
    pub Peso: I64;
}

pub fn NuevaMarca(origen: view I64, peso: view I64) -> Marca with no_alloc, no_io {
    return Marca(Origen: origen, Peso: peso);
}

impl Medible for Marca {
    fn Medida(self: view) -> I64 with no_alloc, no_io {
        return Mezclar(self.Origen, self.Peso);
    }
}

pub const Base: I64 = comptime 1000003;

pub fn Mezclar(a: view I64, b: view I64) -> I64 with no_alloc, no_io {
    return a.WrappingMul(31).WrappingAdd(b) % Base;
}

pub fn Sumar<T: Medible>(xs: view List<T>) -> I64 with no_alloc, no_io {
    var suma = 0;
    for x in xs {
        suma = Mezclar(suma, x.Medida());
    }
    return suma;
}

pub struct Pila<T: Copy> {
    datos: List<T>;
    tope: I64;
}

pub fn NuevaPila<T: Copy>(tope: view I64) -> Pila<T> with no_alloc, no_io {
    return Pila<T>([], tope);
}

extend Pila<T> {
    pub fn Poner(self: edit, x: view T) -> Bool retains(x, in: self) with no_io {
        if Len(self.datos) >= self.tope {
            return false;
        }
        Push(edit self.datos, x);
        return true;
    }
    pub fn Quitar(self: edit) -> Option<T> from(self) with no_alloc, no_io {
        return Pop(edit self.datos);
    }
    pub fn Cuantos(self: view) -> I64 with no_alloc, no_io {
        return Len(self.datos);
    }
}
"#;

fn module(k: usize, r: &mut Rng) -> String {
    let mut m = Module { k, r, out: String::new(), calls: vec![] };
    m.out += "use std.json;\nuse std.map;\nuse super.comun;\nuse super.comun.{Marca, Medible};\n";
    if k > 0 { let _ = writeln!(m.out, "use super.m{};", m.r.below(k)); }
    m.out.push('\n');
    m.types();
    m.generics();
    for i in 0..5 + m.r.below(4) { m.plain(i); }
    m.views();
    m.flow();
    // La única función de otro módulo que se llama es barata, para que ejecutarlo todo lo sea también.
    if k > 0 { let uses = m.out.split("use super.m").nth(1).unwrap().split(';').next().unwrap().to_owned(); m.calls.push(format!("m{uses}.Ajustar(n)")); }
    let calls: String = m.calls.iter().map(|c| format!("    t = comun.Mezclar(t, {c});\n")).collect();
    let _ = write!(m.out, "/// Usa todo lo del módulo y devuelve una cuenta.\npub fn Ejecutar(n: view I64) -> I64 with unrestricted {{\n    var t = n;\n{calls}    return t;\n}}\n");
    m.out
}

const WORDS: [&str; 24] = ["Pedido", "Cliente", "Factura", "Ruta", "Nodo", "Sensor", "Cuenta", "Lote", "Turno", "Viaje", "Pieza", "Mapa", "Trama", "Bloque", "Orden", "Tarea", "Plano", "Caja", "Senal", "Tramo", "Equipo", "Fuente", "Pago", "Envio"];

struct Module<'a> { k: usize, r: &'a mut Rng, out: String, calls: Vec<String> }

impl Module<'_> {
    fn word(&mut self) -> String { format!("{}{}", self.r.pick(&WORDS), self.k) }
    fn n(&mut self, to: usize) -> usize { 1 + self.r.below(to) }

    /// Structs y enums con su código derivado, y `match` sobre ellos.
    fn types(&mut self) {
        let k = self.k;
        let (name, extra) = (self.word(), 1 + self.r.below(4));
        let mut fields = String::new(); let mut values = String::new(); let mut sum = String::from("self.id");
        for i in 0..extra {
            let (t, v, s) = match self.r.below(4) {
                0 => ("I64", format!("n % {}", 5 + self.r.below(90)), format!("self.c{i}")),
                1 => ("String", format!("\"{}{{n}}\"", self.r.pick(&["a", "ruta ", "ñ", "x-"])), format!("self.c{i}.ByteLen()")),
                2 => ("List<I64>", format!("[n, {}, n % 7]", self.r.below(50)), format!("Len(self.c{i})")),
                _ => ("Bool", format!("n % 2 == {}", self.r.below(2)), format!("(if self.c{i} then 1 else 0)")),
            };
            let _ = writeln!(fields, "    c{i}: {t};");
            let _ = write!(values, ", c{i}: {v}");
            let _ = write!(sum, " + {s}");
        }
        let (a, b, c) = (self.n(9), self.n(9), self.n(99));
        let _ = write!(self.out, r#"@derive(Format, PartialEq, Order, Hash, JsonEncode, JsonDecode)
struct {name} {{
    id: I64;
{fields}}}

impl Medible for {name} {{
    fn Medida(self: view) -> I64 with no_alloc, no_io {{
        return {sum};
    }}
}}

fn Crear{name}(n: view I64) -> {name} {{
    return {name}(id: n % 10007{values});
}}

fn Texto{k}(n: view I64) -> I64 {{
    let uno = Crear{name}(n);
    let texto = json.Encode(uno).Or("");
    let vuelta = json.Decode<{name}>(texto);
    return match vuelta {{
        Ok(otro) => {{
            value: if otro == uno then texto.ByteLen() else -1;
        }},
        Err(_) => {{
            value: -2;
        }}
    }};
}}

@derive(Format, PartialEq)
enum Suceso{k} {{
    Nada,
    Uno({name}),
    Varios(List<I64>, I64),
    Aviso(String)
}}

fn Leer{k}(n: view I64) -> Suceso{k} {{
    if n % {a} == 0 {{
        return Suceso{k}.Nada;
    }}
    if n % {b} == 1 {{
        return Suceso{k}.Uno(Crear{name}(n));
    }}
    if n % 2 == 0 {{
        return Suceso{k}.Varios([n, n % 3, {c}], n);
    }}
    return Suceso{k}.Aviso("suceso {{n}}");
}}

fn Atender{k}(s: view Suceso{k}) -> I64 {{
    return match s {{
        Suceso{k}.Nada => {{
            value: 0;
        }},
        Suceso{k}.Uno(x) => {{
            value: x.Doble();
        }},
        Suceso{k}.Varios(xs, peso) => {{
            value: Len(xs) + peso % {c};
        }},
        Suceso{k}.Aviso(texto) => {{
            value: "{{s}}".ByteLen() + texto.ByteLen();
        }}
    }};
}}

"#);
        self.calls.push(format!("Texto{k}(n)"));
        self.calls.push(format!("Atender{k}(Leer{k}(n)) + comun.Sumar([Crear{name}(n), Crear{name}(n + 1)])"));
    }

    /// Un tipo y funciones con parámetros de tipo, y sus usos con tipos del módulo y de `comun`.
    fn generics(&mut self) {
        let k = self.k;
        let (a, b) = (self.n(30), self.n(200));
        let op = self.r.pick(&["WrappingAdd", "WrappingSub", "WrappingMul"]);
        let _ = write!(self.out, r#"struct Par{k}<A, B> {{
    primero: A;
    segundo: B;
}}

extend Par{k}<A, B> {{
    fn Cambiado(self: view) -> Par{k}<B, A> where A: Copy, B: Copy {{
        return Par{k}(self.segundo, self.primero);
    }}
}}

impl<A: Medible, B: Medible> Medible for Par{k}<A, B> {{
    fn Medida(self: view) -> I64 with no_alloc, no_io {{
        return self.primero.Medida().{op}(self.segundo.Medida());
    }}
}}

trait Regla{k} {{
    fn Aplicar{k}(self: view, x: view I64) -> I64;
}}

impl Regla{k} for Marca {{
    fn Aplicar{k}(self: view, x: view I64) -> I64 {{
        return comun.Mezclar(self.Peso, x) + {a};
    }}
}}

impl<A: Regla{k}, B> Regla{k} for Par{k}<A, B> {{
    fn Aplicar{k}(self: view, x: view I64) -> I64 {{
        return self.primero.Aplicar{k}(x + {b});
    }}
}}

fn ConRegla{k}<R: Regla{k}>(r: view R, n: view I64) -> I64 {{
    return r.Aplicar{k}(n) % {b};
}}

fn Mayor{k}<T: Order and Copy>(xs: view List<T>, defecto: view T) -> T {{
    var mejor = defecto;
    for x in xs {{
        if mejor < x {{
            mejor = x;
        }}
    }}
    return mejor;
}}

fn Plegar{k}<T, F: Call(view I64, view T) -> I64 with {{call(no_io)}}>(xs: view List<T>, f: view F) -> I64 {{
    var t = {a};
    for x in xs {{
        t = f(t, x);
    }}
    return t;
}}

fn Generico{k}(n: view I64) -> I64 {{
    let marcas = [comun.NuevaMarca(n, {a}), comun.NuevaMarca(n % {b}, 3), comun.NuevaMarca({b}, n)];
    let par = Par{k}(marcas[0], Par{k}(marcas[1], marcas[2]));
    var pila = comun.NuevaPila<Marca>({a});
    for m in marcas {{
        edit pila.Poner(m);
    }}
    let t = Plegar{k}(marcas, fn(t: view I64, m: view Marca) -> I64 {{
        return comun.Mezclar(t, m.Peso);
    }});
    return par.Cambiado().Doble() % {b} + Mayor{k}(marcas, marcas[1]).Origen + Mayor{k}(["b", "a"], "").ByteLen() + pila.Cuantos() + ConRegla{k}(par, n) + t;
}}

"#);
        self.calls.push(format!("Generico{k}(n)"));
    }

    /// Una función corriente, con el cuerpo al azar.
    fn plain(&mut self, i: usize) {
        let k = self.k;
        let public = i == 0;
        let name = if public { "Ajustar".into() } else { format!("Paso{i}") };
        let y = self.n(500) + k;
        let _ = writeln!(self.out, "{}fn {name}(a: view I64) -> I64{} {{\n    var x = a;\n    var y = {y};", if public { "pub " } else { "" }, if public { " with unrestricted" } else { "" });
        let mut vars = vec!["x".to_owned(), "y".to_owned()];
        for j in 0..3 + self.r.below(6) { self.stmt(1, j, &mut vars); }
        let _ = writeln!(self.out, "    return comun.Mezclar(x, y);\n}}\n");
        self.calls.push(format!("{name}(n)"));
    }
    fn value(&mut self, vars: &[String]) -> String {
        match self.r.below(4) { 0 => (self.r.below(999) + 1).to_string(), 1 => format!("{} % {}", vars[self.r.below(vars.len())], 2 + self.r.below(60)), _ => vars[self.r.below(vars.len())].clone() }
    }
    fn change(&mut self, tab: &str, vars: &[String]) {
        let v = self.r.pick(&["x", "y"]);
        let (op, e) = (self.r.pick(&["WrappingAdd", "WrappingSub", "WrappingMul"]), self.value(vars));
        let _ = writeln!(self.out, "{tab}{v} = {v}.{op}({e});");
    }
    fn stmt(&mut self, deep: usize, j: usize, vars: &mut Vec<String>) {
        let tab = "    ".repeat(deep);
        match self.r.below(if deep > 2 { 3 } else { 8 }) {
            0 | 1 => self.change(&tab, vars),
            2 if deep == 1 => { let e = self.value(vars); let _ = writeln!(self.out, "{tab}let z{j} = comun.Mezclar(x, {e});"); vars.push(format!("z{j}")); }
            2 => self.change(&tab, vars),
            3 | 4 => {
                let (a, b) = (self.value(vars), self.value(vars));
                let op = self.r.pick(&["<", ">=", "==", "!="]);
                let _ = writeln!(self.out, "{tab}if {a} {op} {b} {{");
                self.stmt(deep + 1, j, vars);
                let _ = writeln!(self.out, "{tab}}} else {{");
                self.stmt(deep + 1, j, vars);
                let _ = writeln!(self.out, "{tab}}}");
            }
            5 | 6 => {
                let i = format!("i{deep}");
                let _ = writeln!(self.out, "{tab}for {i} in 0..<{} {{", 2 + self.r.below(4));
                vars.push(i);
                self.stmt(deep + 1, j, vars); self.change(&"    ".repeat(deep + 1), vars);
                vars.retain(|v| *v != format!("i{deep}"));
                let _ = writeln!(self.out, "{tab}}}");
            }
            _ => {
                let _ = writeln!(self.out, "{tab}let texto{deep}{j} = \"{} {{x}} {{y % {}}}\";\n{tab}x = x.WrappingAdd(texto{deep}{j}.ByteLen());", self.r.pick(&["valor", "paso", "índice"]), 2 + self.r.below(50));
            }
        }
    }

    /// Listas y mapas prestados para leer y para cambiar.
    fn views(&mut self) {
        let k = self.k;
        let (a, b, c) = (3 + self.r.below(9), self.n(40), self.n(5));
        let _ = write!(self.out, r#"fn Llenar{k}(xs: edit List<I64>, n: view I64) {{
    for i in 0..<{a} {{
        edit xs.Push((n + i * {b}) % 97);
    }}
}}

fn Escalar{k}(xs: edit List<I64>, por: view I64) with no_alloc, no_io {{
    for edit x in xs {{
        x = x.WrappingMul(por);
    }}
    for i in 1..<xs.Len() {{
        if xs[i - 1] > xs[i] {{
            Swap(edit xs, i - 1, i);
        }}
    }}
}}

fn Prestado{k}(n: view I64) -> I64 {{
    var xs: List<I64> = [];
    Llenar{k}(edit xs, n);
    Escalar{k}(edit xs, {c});
    let medio = xs[1..<3];
    var cuenta = map.New<I64, I64>();
    for x in xs {{
        edit cuenta.EditOr(x % {c}, 0, fn(v: edit) {{
            v += 1;
        }});
    }}
    var t = medio[0] - medio[1];
    for e in cuenta.Entries() {{
        t = comun.Mezclar(t, e.Key * {b} + e.Value);
    }}
    edit xs.SortBy(fn(x: view) {{
        return x % {b};
    }}, descending: true);
    return t + xs[0];
}}

"#);
        self.calls.push(format!("Prestado{k}(n)"));
    }

    /// Generadores, closures, errores que se propagan y limpieza.
    fn flow(&mut self) {
        let k = self.k;
        let (a, b, c) = (2 + self.r.below(8), self.n(70), self.n(9));
        let _ = write!(self.out, r#"gen fn Serie{k}(desde: view I64, hasta: view I64) -> I64 {{
    var x = desde;
    while x < hasta {{
        yield x * {b};
        x += {c};
    }}
}}

@derive(Format)
enum Fallo{k} {{
    Vacio,
    Grande(I64)
}}

fn Validar{k}(x: view I64) -> Result<I64, Fallo{k}> {{
    if x == {b} {{
        return Err(Fallo{k}.Vacio);
    }}
    if x > {b} * {a} {{
        return Err(Fallo{k}.Grande(x));
    }}
    return Ok(x + {c});
}}

fn Encadenar{k}(n: view I64) -> Result<I64, Fallo{k}> {{
    let uno = Validar{k}(n % {b})?;
    let dos = Validar{k}(uno * {a})?;
    return Ok(uno + dos);
}}

fn Recorrer{k}(n: view I64) -> I64 {{
    var t = 0;
    for x in Serie{k}(n % 5, {a} + 10) {{
        if x > {b} * 9 {{
            break;
        }}
        t = comun.Mezclar(t, x);
    }}
    let lejos = [n, t, {b}].Filter(fn(x: view) {{
        return x > {c};
    }}).Map(fn(x: view) {{
        return x % {b} + t;
    }});
    return match Encadenar{k}(n) {{
        Ok(x) => {{
            value: x + lejos.Len();
        }},
        Err(e) => {{
            value: "{{e}}".ByteLen();
        }}
    }};
}}

"#);
        self.calls.push(format!("Recorrer{k}(n)"));
    }
}
