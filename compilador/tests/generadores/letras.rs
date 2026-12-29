//! Funciones al azar que leen letras de un texto con posiciones que a veces se han mirado antes y a veces no.
pub struct Letters { seed: u64, out: String, loops: Vec<bool>, vars: Vec<String>, made: usize }

impl Letters {
    fn next(&mut self, n: usize) -> usize { self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.seed >> 33) as usize % n }
    fn pick(&mut self, all: &[&str]) -> String { let n = self.next(all.len()); all[n].to_owned() }
    fn at(&mut self) -> String { let n = self.next(self.vars.len()); self.vars[n].clone() }
    fn len(&mut self) -> String { self.pick(&["s.ByteLen()", "s.ByteLen()", "s.ByteLen()", "largo", "s.ByteLen() - 1", "s.ByteLen() + 1", "otro.ByteLen()", "3"]) }
    fn cond(&mut self, deep: usize) -> String {
        let (x, l) = (self.at(), self.len());
        match self.next(if deep > 0 { 12 } else { 8 }) {
            0..=2 => format!("{x} < {l}"),
            3 => format!("{l} > {x}"),
            4 => format!("{x} >= {l}"),
            5 => format!("{x} <= {l}"),
            6 => format!("{x} >= 0"),
            7 => format!("s.ByteAt({x}) == 97"),
            8 | 9 => format!("{} and {}", self.cond(0), self.cond(0)),
            10 => format!("{} or {}", self.cond(0), self.cond(0)),
            _ => format!("not ({})", self.cond(deep - 1)),
        }
    }
    fn line(&mut self, tab: usize, text: &str) { self.out += &"    ".repeat(tab); self.out += text; self.out.push('\n'); }
    fn block(&mut self, tab: usize, deep: usize) { for _ in 0..1 + self.next(3) { self.stmt(tab, deep); } }
    fn stmt(&mut self, tab: usize, deep: usize) {
        match self.next(if deep > 0 { 13 } else { 8 }) {
            0..=2 => { let x = self.at(); let more = self.pick(&["", "", "", " + 1"]); self.line(tab, &format!("n = n.WrappingMul(31).WrappingAdd(I64(s.ByteAt({x}{more})));")) }
            3 | 4 => { let x = self.pick(&["at", "b"]); let y = self.at(); let v = match self.next(9) { 0..=3 => format!("{x} + 1"), 4 => format!("{y} + 2"), 5 => y, 6 => format!("{x} - 1"), 7 => "0".into(), _ => format!("{x}.WrappingAdd({})", self.pick(&["1", "4611686018427387904", "9223372036854775807"])) }; self.line(tab, &format!("{x} = {v};")) }
            5 => { let x = self.pick(&["at", "b"]); self.line(tab, &format!("Mueve(edit {x});")) }
            6 if !self.loops.is_empty() => { let c = self.cond(0); let what = self.pick(&["break", "continue"]); self.line(tab, &format!("if {c} {{ {what}; }}")) }
            6 | 7 => { let c = self.cond(1); self.line(tab, &format!("if {c} {{ return n; }}")) }
            8 | 9 => {
                let c = self.cond(2);
                self.line(tab, &format!("if {c} {{"));
                self.block(tab + 1, deep - 1);
                if self.next(3) == 0 { self.line(tab, "} else {"); self.block(tab + 1, deep - 1); }
                self.line(tab, "}");
            }
            10 | 11 => {
                let c = self.cond(2);
                self.line(tab, &format!("while {c} {{"));
                self.line(tab + 1, "vueltas -= 1;");
                self.line(tab + 1, "if vueltas < 0 { return n; }");
                self.loops.push(true);
                self.block(tab + 1, deep - 1);
                self.loops.pop();
                if self.next(4) > 0 { let x = self.pick(&["at", "at", "b"]); self.line(tab + 1, &format!("{x} += 1;")); }
                self.line(tab, "}");
            }
            _ => {
                self.made += 1;
                let (i, from, l) = (format!("i{}", self.made), self.at(), self.len());
                let from = if self.next(2) == 0 { "0".into() } else { from };
                self.line(tab, &format!("for {i} in {from}..<{l} {{"));
                self.line(tab + 1, "vueltas -= 1;");
                self.line(tab + 1, "if vueltas < 0 { return n; }");
                self.loops.push(true);
                self.vars.push(i);
                self.block(tab + 1, deep - 1);
                self.vars.pop();
                self.loops.pop();
                self.line(tab, "}");
            }
        }
    }
    /// Un programa con `funcs` funciones. El primer argumento dice cuál, y los otros dos, con qué textos.
    pub fn program(seed: u64, funcs: usize) -> String {
        let mut g = Self { seed: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, out: "use std.cli;\n\nfn Mueve(at: edit I64) {\n    at += 1;\n}\n".into(), loops: vec![], vars: vec![], made: 0 };
        for f in 0..funcs {
            g.vars = vec!["at".into(), "b".into()];
            let how = g.pick(&["view", "view", "edit"]);
            g.line(0, &format!("fn F{f}(s: {how} String, otro: view String) -> I64 {{\n    var n = 0;\n    var vueltas = 60;\n    var at = 0;\n    var b = 1;\n    let largo = s.ByteLen();"));
            for _ in 0..3 { g.stmt(1, 3); }
            if how == "edit" && g.next(2) == 0 { g.line(1, "s = \"\";"); }
            g.line(1, "return n + at + b + largo;\n}");
        }
        g.line(0, "fn Main() {\n    let args = cli.Args();\n    var s = args[1];\n    let cual = args[0];");
        for f in 0..funcs { let edit = if g.out.contains(&format!("fn F{f}(s: edit")) { "edit " } else { "" }; g.line(1, &format!("if cual == \"{f}\" {{ Print(F{f}({edit}s, args[2])); }}")); }
        g.line(0, "}");
        g.out
    }
}
