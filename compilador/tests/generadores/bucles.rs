//! Programas con bucles que cuentan, al azar, y datos que a veces se salen o se desbordan.
use std::fmt::Write as _;

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng { Rng(seed.wrapping_mul(0x9e3779b97f4a7c15) ^ 0x51_7cc1) }
    fn next(&mut self) -> u64 { self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15); let mut z = self.0; z = (z ^ z >> 30).wrapping_mul(0xbf58476d1ce4e5b9); z = (z ^ z >> 27).wrapping_mul(0x94d049bb133111eb); z ^ z >> 31 }
    fn below(&mut self, n: usize) -> usize { (self.next() % n.max(1) as u64) as usize }
    fn chance(&mut self, percent: usize) -> bool { self.below(100) < percent }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T { &xs[self.below(xs.len())] }
}

/// Las listas que recibe cada función: nombre y tipo de lo que tienen.
const LISTS: &[(&str, &str)] = &[("a", "I64"), ("b", "U32"), ("c", "I32"), ("d", "U8"), ("e", "U64"), ("f", "I16"), ("b2", "U32"), ("c2", "I32"), ("a2", "I64"), ("m", "U32")];
const KINDS: &[&str] = &["I64", "U32", "I32", "U8", "U64", "I16"];
const PRELUDE: &str = "use std.cli;
use std.core;
use std.parse;
struct S { x: U32; y: I64; }
struct Azar { s: U64; }
extend Azar {
    fn Next(self: edit) -> U64 { self.s = self.s.WrappingAdd(11400714819323198485); let z = self.s.BitXor(self.s.ShiftRight(30)).WrappingMul(13787848793156543929); return z.BitXor(z.ShiftRight(27)); }
    fn Below(self: edit, n: view I64) -> I64 { return I64((edit self.Next()) % U64(n)); }
    // Casi siempre pequeño. Según `how`, alguno se acerca a lo más que cabe, por arriba o por abajo.
    fn Value(self: edit, how: view I64, low: view I64, high: view I64) -> I64 {
        let r = edit self.Below(40);
        if how == 1 and r == 0 { return high - edit self.Below(3); }
        if how == 2 and r == 0 { return low + edit self.Below(3); }
        if how == 3 { return edit self.Below(if high < 70000 then high else 70000); }
        if how == 4 and r < 3 { return high / 2 + edit self.Below(3); }
        // Al lado de una potencia de dos, que es donde se decide si algo cabe.
        if how >= 7 and r < (how - 6) * 6 {
            var v = 1;
            for _ in 0..<edit self.Below(63) { if v <= high / 2 { v *= 2; } }
            v = v - 1 + edit self.Below(3);
            if v > high { v = high; }
            return if low < 0 and r % 2 == 0 then 0 - v else v;
        }
        return edit self.Below(if high < 60 then high else 60);
    }
}
";

pub struct Gen { r: Rng, out: String, tab: usize, temps: Vec<(String, &'static str, bool)>, n: usize, turns: Vec<String>, fuel: usize, noisy: bool, held: &'static str }
impl Gen {
    fn line(&mut self, s: impl AsRef<str>) { let _ = writeln!(self.out, "{}{}", "    ".repeat(self.tab), s.as_ref()); }
    /// Una lista donde escribir: no la que se está recorriendo.
    fn list(&mut self) -> (&'static str, &'static str) { loop { let l = *self.r.pick(LISTS); if l.0 != self.held { return l; } } }
    fn index(&mut self) -> String {
        let i = self.turns.last().unwrap().clone();
        let c = self.r.below(3) + 1;
        match self.r.below(22) {
            0..=8 => i,
            // Prestado: lo cambie o no el bucle.
            20 => format!("o + {i}"),
            21 => format!("{i} * {c} - o"),
            9 | 10 => format!("{i} + {c}"),
            11 | 12 => format!("{i} - {c}"),
            13 => format!("n - {c} - {i}"),
            14 => format!("{i} * {c}"),
            15 => format!("k * w + {i}"),
            16 => format!("{i} * w"),
            17 => { let c = *self.r.pick(&["0", "1", "k", "n - 1", "w"]); c.into() }
            18 if self.turns.len() > 1 => format!("{} * w + {i}", self.turns[0]),
            _ => { let (l, _) = *self.r.pick(&LISTS[1..4]); format!("I64({l}[{i}]) % n") }
        }
    }
    fn expr(&mut self, t: &'static str, deep: usize) -> String {
        if deep == 0 || self.r.chance(25) {
            let known: Vec<String> = self.temps.iter().filter(|v| v.1 == t).map(|v| v.0.clone()).collect();
            return match self.r.below(10) {
                0 => { let c = self.r.below(4); if t == "I64" { c.to_string() } else { format!("{t}({c})") } }
                1..=3 if !known.is_empty() => self.r.pick(&known).clone(),
                4 if t == "I64" && self.r.chance(30) => "o".into(),
                4 if t == "U32" && self.r.chance(40) => "u".into(),
                4 if t == "I64" => self.turns.last().unwrap().clone(),
                5 if t == "I64" => { let i = self.index(); format!("g[{i}].y") }
                5 if t == "U32" => { let i = self.index(); format!("g[{i}].x") }
                _ => { let of: Vec<&str> = LISTS.iter().filter(|l| l.1 == t).map(|l| l.0).collect(); let l = *self.r.pick(&of); let i = self.index(); format!("{l}[{i}]") }
            };
        }
        match self.r.below(14) {
            0..=4 => format!("({} + {})", self.expr(t, deep - 1), self.expr(t, deep - 1)),
            5 | 6 => format!("({} - {})", self.expr(t, deep - 1), self.expr(t, deep - 1)),
            7 => format!("({} * {})", self.expr(t, deep - 1), self.expr(t, deep - 1)),
            8 => format!("({} * {})", self.r.below(5) + 1, self.expr(t, deep - 1)),
            9 => { let c = self.r.below(9) + 1; format!("({} / {c})", self.expr(t, deep - 1)) }
            10 => { let c = self.r.below(9) + 1; format!("({} % {c})", self.expr(t, deep - 1)) }
            11 | 12 => { let from = *self.r.pick(KINDS); if from == t { return self.expr(t, deep - 1); } format!("{t}({})", self.expr(from, deep - 1)) }
            _ => { let c = self.cond(deep - 1); format!("(if {c} then {} else {})", self.expr(t, deep - 1), self.expr(t, deep - 1)) }
        }
    }
    fn cond(&mut self, deep: usize) -> String { let t = *self.r.pick(KINDS); let op = *self.r.pick(&["<", ">", "==", "!=", "<="]); format!("{} {op} {}", self.expr(t, deep), self.expr(t, deep)) }
    fn stmts(&mut self, n: usize) { let kept = self.temps.len(); for _ in 0..n { if self.fuel == 0 { break; } self.fuel -= 1; self.stmt(); } self.temps.truncate(kept); }
    fn block(&mut self, head: &str, n: usize) { self.line(format!("{head} {{")); self.tab += 1; self.stmts(n); self.tab -= 1; }
    fn stmt(&mut self) {
        let deep = self.r.below(3) + 1;
        match self.r.below(if self.noisy { 22 } else { 17 }) {
            0 if self.r.chance(6) => { let v = self.expr("I64", 1); let what = *self.r.pick(&["o += 1;", "o = 1 - o;", "u += 2;", "o = {v} % 3;"]); self.line(what.replace("{v}", &v)); }
            // Cuatro bytes seguidos, o casi.
            1 if self.held != "d" && self.r.chance(35) => {
                let at = match self.r.below(4) { 0 => self.turns.last().unwrap().clone(), 1 => format!("{} * 4", self.turns.last().unwrap()), 2 => format!("o + {}", self.turns.last().unwrap()), _ => self.index() };
                let v = self.expr("U8", 1);
                self.n += 1;
                let name = format!("t{}", self.n);
                self.line(format!("let {name} = {v};"));
                let mut order = [0, 1, 2, 3];
                if self.r.chance(40) { let (a, b) = (self.r.below(4), self.r.below(4)); order.swap(a, b); }
                for c in order {
                    let c = if self.r.chance(4) { 4 } else { c };
                    let v = match self.r.below(8) { 0 => "255".into(), 1 | 2 => self.expr("U8", 0), 3 if c > 0 => format!("d[{at} + {}]", c - 1), _ => name.clone() };
                    self.line(format!("d[{at} + {c}] = {v};"));
                }
                self.temps.push((name, "U8", false));
            }
            0..=5 => { let (l, t) = self.list(); let (i, v) = (self.index(), self.expr(t, deep)); self.line(format!("{l}[{i}] = {v};")); }
            6 | 7 => { let (l, t) = self.list(); let (i, v, op) = (self.index(), self.expr(t, deep - 1), *self.r.pick(&["+", "+", "-"])); self.line(format!("{l}[{i}] {op}= {v};")); }
            8 | 9 => { let t = *self.r.pick(KINDS); let v = self.expr(t, deep); self.n += 1; let name = format!("t{}", self.n); self.line(format!("let {name}: {t} = {v};")); self.temps.push((name, t, false)); }
            10..=13 => {
                let vars: Vec<_> = self.temps.iter().filter(|v| v.2).cloned().collect();
                let (name, t, _) = self.r.pick(&vars).clone();
                let v = self.expr(t, deep);
                let op = *self.r.pick(&["+=", "+=", "+=", "-=", "="]);
                self.line(format!("{name} {op} {v};"));
            }
            14 => { let (i, v) = (self.index(), self.expr("U32", deep - 1)); self.line(format!("g[{i}].x = {v};")); }
            15 => { let c = self.cond(1); self.block(&format!("if {c}"), 2); if self.r.chance(40) { self.block("} else", 2); } self.line("}"); }
            16 => { let v = self.expr("U32", 1); self.line(format!("edit p.Push({v});")); }
            17 => { let c = self.cond(1); let what = *self.r.pick(&["break", "continue", "return"]); self.line(format!("if {c} {{ {what}; }}")); }
            18 => { let v = self.expr("I64", 1); self.line(format!("Print({v});")); }
            19 => { let c = self.cond(1); self.line(format!("if {c} {{ Fail(\"parado en {{i}}\"); }}")); }
            20 => { let v = self.expr("I64", 1); self.line(format!("edit q.Push({v});")); }
            _ => { let (i, j) = (self.index(), self.index()); self.line(format!("g[{i}] = g[{j}];")); }
        }
    }
    fn function(&mut self, k: usize) {
        let lists: Vec<String> = LISTS.iter().map(|(l, t)| if *l == "m" { format!("{l}: edit Array<{t}, length: 48>") } else if self.r.chance(50) { format!("{l}: edit Slice<{t}>") } else { format!("{l}: edit List<{t}>") }).collect();
        self.line(format!("fn F{k}({}, g: edit List<S>, p: edit List<U32>, q: edit List<I64>, o: edit I64, u: edit U32, n: view I64, w: view I64, k: view I64) {{", lists.join(", ")));
        self.tab += 1;
        self.temps.clear();
        for t in KINDS { if self.r.chance(50) || *t == "I64" { let v = self.r.below(3); self.line(format!("var s{t}: {t} = {v};")); self.temps.push((format!("s{t}"), t, true)); } }
        self.noisy = self.r.chance(35);
        let (from, to) = (*self.r.pick(&["0", "0", "1", "2", "3", "k"]), *self.r.pick(&["n", "n", "n", "n - 1", "n - 2", "n + 1", "Len(b)", "12", "40", "4", "7"]));
        let nested = self.r.chance(30);
        // De los de pocas vueltas, algunos empiezan donde dice el de fuera. Y listas que solo reciben ceros.
        let from = if nested && self.r.chance(30) { "j + 1" } else { from };
        if self.r.chance(20) { let (list, from) = (*self.r.pick(&["p", "q"]), self.r.below(3)); self.line(format!("for z in {from}..<{to} {{ edit {list}.Push(0); }}")); }
        self.turns.clear();
        if nested { let to = *self.r.pick(&["3", "3", "5"]); self.line(format!("for j in 0..<{to} {{")); self.tab += 1; self.turns.push("j".into()); }
        self.fuel = 9;
        self.turns.push("i".into());
        let many = self.r.below(4) + 1;
        if self.r.chance(15) { self.line("var i = 0;"); self.line("for x in b {"); self.held = "b"; self.tab += 1; self.line("sI64 += I64(x);"); self.stmts(many); self.line("i += 1;"); self.tab -= 1; self.held = ""; }
        else { let head = format!("for i in {from}..<{to}"); self.block(&head, many); }
        self.line("}");
        if nested { self.tab -= 1; self.line("}"); }
        let shown: Vec<String> = self.temps.iter().map(|v| format!("{{{}}}", v.0)).collect();
        self.line(format!("Print(\"{}\");", shown.join(" ")));
        self.tab -= 1;
        self.line("}");
    }
    pub fn program(seed: u64, funcs: usize) -> String {
        let mut g = Gen { r: Rng::new(seed), out: PRELUDE.into(), tab: 0, temps: vec![], n: 0, turns: vec![], fuel: 0, noisy: false, held: "" };
        for k in 0..funcs { g.function(k); }
        g.line("fn Main() {");
        g.tab = 1;
        g.line("let args = cli.Args();\n    var r = Azar(U64(parse.I64(args[1]).Or(0)));\n    let which = parse.I64(args[0]).Or(0);");
        g.line("let n = if edit r.Below(5) == 0 then edit r.Below(700) else edit r.Below(40);\n    let w = edit r.Below(5);\n    let k = edit r.Below(3);");
        for (l, t) in LISTS {
            let (low, high): (i64, i64) = match *t { "I64" => (-(1 << 62) * 2, i64::MAX), "U32" => (0, u32::MAX.into()), "I32" => (i32::MIN.into(), i32::MAX.into()), "U8" => (0, 255), "U64" => (0, i64::MAX), _ => (-32768, 32767) };
            let low = if low == i64::MIN { "0 - 9223372036854775807".into() } else { low.to_string() };
            g.line(format!("let how{l} = edit r.Below(11);"));
            if *l == "m" { g.line("var m: Array<U32, length: 48> = core.FillArray(0);"); g.line(format!("for i in 0..<48 {{ m[i] = U32(edit r.Value(how{l}, {low}, {high})); }}")); continue; }
            g.line(format!("var {l}: List<{t}> = [];"));
            g.line(format!("for _ in 0..<n + (edit r.Below(8)) / 2 * 2 {{ edit {l}.Push({}(edit r.Value(how{l}, {low}, {high}))); }}", if *t == "I64" { "" } else { t }));
        }
        g.line("var g: List<S> = [];\n    for _ in 0..<n + 2 { edit g.Push(S(U32(edit r.Below(90)), edit r.Below(90))); }\n    var p: List<U32> = [];\n    var q: List<I64> = [];\n    for i in 0..<edit r.Below(9) { edit p.Push(1); edit q.Push(i); }\n    var o = edit r.Below(4);\n    var u: U32 = U32(edit r.Below(9));");
        let given = LISTS.iter().map(|l| format!("edit {}", l.0)).collect::<Vec<_>>().join(", ");
        for k in 0..funcs { g.line(format!("if which == {k} {{ F{k}({given}, edit g, edit p, edit q, edit o, edit u, n, w, k); }}")); }
        for (l, _) in LISTS { g.line(format!("Print({l}[0..<Len({l})]);")); }
        g.line("for x in g { Print(\"{x.x} {x.y}\"); }\n    Print(\"{p} {q} {o} {u}\");");
        g.tab = 0;
        g.line("}");
        g.out
    }
}
