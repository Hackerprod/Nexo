//! Programas que prestan listas y guardan lo prestado en cualquier sitio.
use super::tipos::Rng;
use std::fmt::Write as _;

/// Lo que comparten los casos. `mk` y `Cuenta` se acuerdan de lo que había al prestar: si cambia mientras lo tienen, el programa para.
pub const LENT: &str = "use std.task;
struct Caja<F> { a: F; b: Option<F> }
fn Suma(x: view Slice<I64>) -> I64 { var s = 0; for i in x { s += i; } return s * 10 + Len(x); }
fn Parte(x: view Slice<I64>) -> Slice<I64> { return x[0..<Len(x)]; }
fn Sube(x: edit Slice<I64>) -> Slice<I64> { for edit e in x { e += 1; } return x; }
fn Igual<F>(v: move F) -> F { return move v; }
fn Uno<F>(a: move F, b: move F, n: view I64) -> F from(a, b) { if n % 2 == 0 { return move a; } return move b; }
fn Guardar<F>(o: edit Option<F>, v: move F) retains(v, in: o) { o = Some(move v); }
fn Meter<F>(l: edit List<F>, v: move F) retains(v, in: l) { edit l.Push(move v); }
fn Pasar<F>(o: edit Option<F>, l: edit List<F>) retains(o, in: l) { match Replace(edit o, None) { Some(move v) => { Push(edit l, move v); }, None => {} } }
async fn Cuenta(x: view Slice<I64>, d: view I64) -> I64 { await task.Yield(); if Suma(x) != d { Fail(\"cambia mientras se cuenta\"); } return d; }
fn Junta(x: view List<I64>, y: edit List<I64>) { let d = Suma(x); for e in x { if Len(y) < 200 { edit y.Push(e); } } if Suma(x) != d { Fail(\"cambia mientras se mira\"); } }
async fn Luego<F>(v: move F) -> F result_from(v) { await task.Yield(); return move v; }
fn Mismo(s: view Slice<I64>, e: view List<I64>) { if Len(s) != Len(e) { Fail(\"la vista mira otra cosa\"); } for i in 0..<Len(s) { if s[i] != e[i] { Fail(\"otro cambia lo de la vista\"); } } }
fn Pon(s: edit Slice<I64>, e: edit List<I64>, k: view I64) { Mismo(s, e); for i in 0..<Len(s) { s[i] = s[i] % 50 + k; e[i] = s[i]; } }
";
/// Qué es cada variable de un caso.
#[derive(Clone, Copy, PartialEq)]
enum Is { Data, Fun, Opt, List, Box, Work, /** Una vista para cambiar. Su `e…` se acuerda de lo que tiene que haber. */ View, Gone }
/// Programas que prestan listas, guardan lo prestado en cualquier sitio y cambian, mueven o sueltan las listas, sin mirar si se
/// puede. Lo decide el comprobador; lo que acepte no puede usar memoria soltada ni ver cambiar algo que tiene prestado.
pub struct Lend { r: Rng, out: String, tab: usize, n: usize, fuel: usize, vars: Vec<(String, Is)>, waits: bool, loops: usize, slices: bool }
impl Lend {
    fn line(&mut self, s: impl AsRef<str>) { let _ = writeln!(self.out, "{}{}", "    ".repeat(self.tab), s.as_ref()); }
    fn new_name(&mut self, is: Is) -> String { self.n += 1; let n = format!("{}{}", match is { Is::Data => "x", Is::Fun => "k", Is::Opt => "o", Is::List => "l", Is::Box => "c", Is::Work => "w", Is::View => "v", Is::Gone => "g" }, self.n); self.vars.push((n.clone(), is)); n }
    fn some(&mut self, is: Is) -> Option<String> { let all: Vec<_> = self.vars.iter().filter(|v| v.1 == is).map(|v| v.0.clone()).collect(); if all.is_empty() { None } else { let k = if self.r.chance(60) { all.len() - 1 - self.r.below(all.len().min(2)) } else { self.r.below(all.len()) }; Some(all[k].clone()) } }
    fn data(&mut self) -> String { if self.r.chance(4) { return "[7, 8]".into(); } if self.slices && self.r.chance(12) && let Some(v) = self.some(Is::View) { return v; } self.some(Is::Data).unwrap() }
    fn fun(&mut self) -> String {
        match self.r.below(12) {
            0 if let Some(k) = self.some(Is::Fun) => format!("move {k}"),
            1 => { let f = self.fun(); format!("Igual({f})") }
            2 => { let (a, b) = (self.fun(), self.fun()); format!("Uno({a}, {b}, n)") }
            3 => { let (x, y) = (self.data(), self.data()); format!("Some(mk({x})).Or(mk({y}))") }
            4 if self.waits => { let f = self.fun(); format!("await Luego({f})") }
            _ => { let x = self.data(); format!("mk({x})") }
        }
    }
    fn body(&mut self, head: String, n: usize) { self.line(format!("{head} {{")); self.tab += 1; let v = self.vars.len(); self.stmts(n); self.vars.truncate(v); self.tab -= 1; self.line("}"); }
    fn stmts(&mut self, n: usize) { for _ in 0..n { if self.fuel == 0 { return; } self.fuel -= 1; self.stmt(); } }
    fn stmt(&mut self) {
        let k = self.r.below(100);
        if self.r.chance(22) { return self.view(k); }
        if self.r.chance(4) && let Some(x) = self.some(Is::Data).filter(|x| x != "q") { let y = self.data(); return self.line(if k % 3 == 0 { format!("Junta({y}[0..<Len({y})], edit {x});") } else if k % 3 == 1 { format!("edit {x}.Append({y});") } else { format!("edit {x}.Append({y}[0..<Len({y}) / 2]);") }); }
        match self.r.below(34) {
            0 | 1 => { let x = self.new_name(Is::Data); self.line(format!("var {x} = [{k}, n];")); }
            2 | 3 => { let f = self.fun(); let k = self.new_name(Is::Fun); self.line(format!("var {k} = {f};")); }
            4 | 5 => { let f = self.fun(); let o = self.new_name(Is::Opt); self.line(format!("var {o} = Some({f});")); }
            6 | 7 => { let (f, g) = (self.fun(), self.fun()); let l = self.new_name(Is::List); self.line(format!("var {l} = [{f}, {g}];")); }
            8 => { let (f, g) = (self.fun(), self.fun()); let c = self.new_name(Is::Box); self.line(format!("var {c} = Caja({f}, Some({g}));")); }
            9 => if let Some(k) = self.some(Is::Fun) { let f = self.fun(); self.line(format!("{k} = {f};")); },
            10 | 11 => if let Some(o) = self.some(Is::Opt) { let f = self.fun(); self.line(match k % 4 { 0 => format!("{o} = None;"), 1 => format!("Guardar(edit {o}, {f});"), _ => format!("{o} = Some({f});") }); },
            12 | 13 => if let Some(l) = self.some(Is::List) { let f = self.fun(); self.line(match k % 4 { 0 => format!("Push(edit {l}, {f});"), 1 => format!("Meter(edit {l}, {f});"), 2 => format!("edit {l}.Push({f});"), _ => format!("if Len({l}) > 0 {{ {l}[0] = {f}; }}") }); },
            14 => if let Some(c) = self.some(Is::Box) { let f = self.fun(); self.line(if k % 2 == 0 { format!("{c}.a = {f};") } else { format!("{c}.b = Some({f});") }); },
            15..=17 => if let Some(x) = self.some(Is::Data).filter(|x| x != "q") { let line = match k % 7 { 5 => format!("Sube(edit {x});"), 6 => { self.n += 1; format!("let s{0} = Sube(edit {x}); Print(s{0});", self.n) } 0 => format!("{x} = [n, {k}];"), 1 => format!("Push(edit {x}, {k});"), 2 => format!("Drop({x});"), 3 => { let y = self.new_name(Is::Data); format!("var {y} = move {x};") } _ => format!("if Len({x}) > 0 {{ {x}[0] += 1; }}") }; self.line(line); },
            18 => { let is = *self.r.pick(&[Is::Fun, Is::Opt, Is::List, Is::Box, Is::Work]); if let Some(v) = self.some(is) { if k % 2 == 0 { self.line(format!("Drop({v});")); } else { let w = self.new_name(is); self.line(format!("var {w} = move {v};")); } } }
            19 | 20 => if let Some(o) = self.some(Is::Opt) { self.line(format!("match {} {{", if k % 2 == 0 { o.clone() } else { format!("Replace(edit {o}, None)") })); self.tab += 1; self.line(if k % 2 == 0 { "Some(h) => { Print(h()); }," } else { "Some(move h) => { Print(h()); }," }); self.line("None => {}"); self.tab -= 1; self.line("}"); },
            21 => if let (Some(o), Some(l)) = (self.some(Is::Opt), self.some(Is::List)) { self.line(if k % 2 == 0 { format!("Pasar(edit {o}, edit {l});") } else { format!("match Pop(edit {l}) {{ Some(move h) => {{ {o} = Some(move h); }}, None => {{}} }}") }); },
            22 => if let Some(o) = self.some(Is::Opt) { let x = self.data(); self.line(format!("match edit {o} {{ Some(edit h) => {{ h = mk({x}); }}, None => {{}} }}")); },
            23 => if let Some(l) = self.some(Is::List) { let x = self.data(); self.line(format!("for edit h in {l} {{ h = mk({x}); }}")); },
            24 => if let Some(l) = self.some(Is::List) { let (x, y) = (self.data(), self.data()); self.n += 1; let f = format!("a{}", self.n); if x.starts_with(['[', 'v']) || y.starts_with(['[', 'v']) { return; }
                if k % 2 == 0 { self.line(format!("var {f} = fn [edit {l}, view mk](x: view List<I64>) {{ Push(edit {l}, mk(x)); }};")); self.line(format!("edit {f}({x});")); } else { self.line(format!("var {f} = fn [edit {l}, view {y}, view mk]() {{ Push(edit {l}, mk({y})); }};")); self.line(format!("edit {f}();")); }
                if k % 3 != 0 { self.line(format!("Drop({f});")); } },
            25 => { let (x, f) = (self.data(), self.fun()); let v = self.new_name(Is::Fun); self.line(format!("var {v} = if n > {k} then {{ let y = [{k}]; value: {}; }} else {{ value: {f}; }};", if k % 3 == 0 { "mk(y)".into() } else { format!("mk({x})") })); }
            26 | 27 => { let n = 1 + self.r.below(4); self.body(String::new(), n); }
            28 => { let n = 1 + self.r.below(4); self.body(format!("if n % 3 == {}", k % 3), n); }
            29 if self.loops < 2 => { self.loops += 1; let n = 1 + self.r.below(4); self.body(format!("for i{k} in 0..<2"), n); self.loops -= 1; }
            30 if self.waits => { let x = self.some(Is::Data).unwrap(); if k % 2 == 0 { let w = self.new_name(Is::Work); self.line(format!("var {w} = Some(Cuenta({x}, Suma({x})));")); } else if let Some(w) = self.some(Is::Work) { self.line(format!("{w} = Some(Cuenta({x}, Suma({x})));")); } }
            31 if self.waits => if let Some(w) = self.some(Is::Work) { self.line(format!("match Replace(edit {w}, None) {{ Some(move t) => {{ Print(await move t); }}, None => {{}} }}")); } else { self.line("await task.Yield();"); },
            32 if self.waits && self.loops == 0 => { let x = self.some(Is::Data).unwrap(); let n = self.r.below(3); self.loops += 2; self.line("region r(capacity: 0) {"); self.tab += 1; let v = self.vars.len(); self.stmts(n); let x = if k % 2 == 0 { x } else { self.some(Is::Data).unwrap() }; self.line(format!("let t = r.Spawn(Cuenta({x}, Suma({x})));")); self.stmts(n); if k % 3 == 0 { self.line("await move t;"); } self.vars.truncate(v); self.tab -= 1; self.line("}"); self.loops -= 2; }
            33 if k % 4 == 0 => self.line("if n == 5 { return; }"),
            _ => match self.r.below(3) { 0 if let Some(l) = self.some(Is::List) => self.line(format!("for h in {l} {{ Print(h()); }}")), 1 if let Some(c) = self.some(Is::Box) => self.line(format!("Print(({c}.a)());")), _ => if let Some(f) = self.some(Is::Fun) { self.line(format!("Print({f}());")); } },
        }
    }
    /// Algo con una vista para cambiar.
    fn view(&mut self, k: usize) {
        let from = |x: &str| match k % 3 { 0 => format!("edit {x}[Len({x}) / 2..<Len({x})]"), _ => format!("edit {x}[0..<Len({x})]") };
        let v = if self.r.chance(65) { self.some(Is::View) } else { None };
        let Some(v) = v else {
            let Some(x) = self.some(Is::Data).filter(|x| x != "q") else { return };
            let v = self.new_name(Is::View);
            self.line(format!("var {v}: Slice<I64> = {}; var e{v} = {v}.ToList();", from(&x)));
            return self.line(format!("Pon(edit {v}, edit e{v}, {k});"));
        };
        let s = match k % 12 {
            0..=2 => format!("Pon(edit {v}, edit e{v}, {k});"),
            3 => format!("Mismo({v}, e{v}); if Len({v}) > 0 {{ {v}[0] = {k}; e{v}[0] = {k}; }}"),
            4 => format!("Mismo({v}, e{v}); Sube(edit {v}); e{v} = {v}.ToList();"),
            5 => format!("{{ Mismo({v}, e{v}); var t: Slice<I64> = {}; var et = t.ToList(); Pon(edit t, edit et, {k}); {}Mismo(t, et); }} e{v} = {v}.ToList();", from(&v), if self.r.chance(15) { format!("Mismo({v}, e{v}); ") } else { String::new() }),
            6 => format!("{{ Mismo({v}, e{v}); var a = fn [edit {v}]() {{ if Len({v}) > 0 {{ {v}[0] += 1; }} }}; edit a(); edit a(); }} e{v} = {v}.ToList();"),
            7 => format!("Mismo({v}, e{v}); edit {v}.Reverse(); for edit x in {v} {{ x += 1; }} e{v} = {v}.ToList();"),
            _ => format!("Mismo({v}, e{v}); Drop({v});"),
        };
        self.line(s);
        if k % 12 > 7 && self.r.chance(90) { for x in &mut self.vars { if x.0 == v { x.1 = Is::Gone; } } }
    }
    pub fn case(seed: u64) -> String {
        let mut g = Lend { r: Rng::new(seed ^ 0xbeef), out: String::new(), tab: 0, n: 0, fuel: 0, vars: vec![], waits: false, loops: 0, slices: false };
        g.waits = g.r.chance(35);
        g.fuel = 5 + g.r.below(14);
        g.vars = vec![("p".into(), Is::Data), ("q".into(), Is::Data)];
        g.line(format!("{}fn Caso{seed}(p: edit List<I64>, q: view List<I64>, n: view I64) {{", if g.waits { "async " } else { "" }));
        g.tab = 1;
        // La mitad guarda una vista, y la otra una closure que mira la lista.
        g.slices = g.r.chance(50);
        if g.slices { g.line("let mk = fn(x: view Slice<I64>) { let s = Parte(x); let d = Suma(s); return fn [copy s, copy d]() -> I64 { if Suma(s) != d { Fail(\"cambia mientras se tiene prestado\"); } return d; }; };"); }
        else { g.line("let mk = fn(x: view List<I64>) { let d = Suma(x); return fn [view x, copy d]() -> I64 { if Suma(x) != d { Fail(\"cambia mientras se tiene prestado\"); } return d; }; };"); }
        g.line("var x0 = [n, 1];");
        g.vars.push(("x0".into(), Is::Data));
        while g.fuel > 0 { g.stmts(1); }
        // Al final se usa todo lo que quede a la vista.
        for (v, is) in g.vars.clone() { if g.r.chance(50) { match is { Is::View => g.line(format!("Mismo({v}, e{v});")), Is::Fun => g.line(format!("Print({v}());")), Is::List => g.line(format!("for h in {v} {{ Print(h()); }}")), Is::Opt => g.line(format!("match {v} {{ Some(h) => {{ Print(h()); }}, None => {{}} }}")), Is::Box => g.line(format!("Print(({v}.a)());")), _ => {} } } }
        g.tab = 0;
        g.line("}");
        g.out
    }
    pub fn call(seed: u64, waits: bool) -> String { let c = format!("Caso{seed}(edit p, [1, 2], {})", seed % 7); format!("    {{ Print(\"caso {seed}\"); var p = [3, 4]; {}; Print(Suma(p)); }}\n", if waits { format!("task.Run({c})") } else { c }) }
}
