//! Programas al azar, siempre bien tipados.
use std::fmt::Write as _;

pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Rng { Rng(seed.wrapping_mul(0x9e3779b97f4a7c15) ^ 0x1234567) }
    pub fn next(&mut self) -> u64 { self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15); let mut z = self.0; z = (z ^ z >> 30).wrapping_mul(0xbf58476d1ce4e5b9); z = (z ^ z >> 27).wrapping_mul(0x94d049bb133111eb); z ^ z >> 31 }
    pub fn below(&mut self, n: usize) -> usize { (self.next() % n.max(1) as u64) as usize }
    pub fn chance(&mut self, percent: usize) -> bool { self.below(100) < percent }
    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T { &xs[self.below(xs.len())] }
}

#[derive(Clone, PartialEq, Debug)]
enum T { Int(&'static str), Bool, Str, Arr(Box<T>), Opt(Box<T>), Struct(usize), Enum(usize) }
const I64: T = T::Int("I64");

#[derive(Clone)]
struct Var { name: String, ty: T, var: bool, alive: bool, own: bool, depth: usize, lock: usize, block: usize }
#[derive(Clone, Copy, PartialEq)]
enum Mode { View, Edit, Move }
struct Fun { name: String, params: Vec<(Mode, T)>, ret: T, yields: bool }
struct Struct { fields: Vec<T>, close: bool }

pub struct Gen {
    r: Rng, out: String, tab: usize, n: usize, fuel: usize,
    vars: Vec<Var>, structs: Vec<Struct>, enums: Vec<Vec<Vec<T>>>, funs: Vec<Fun>,
    depth: usize, block: usize, ret: Option<T>, quiet: bool,
}

impl Gen {
    fn name(&self, t: &T) -> String {
        match t {
            T::Int(k) => k.to_string(), T::Bool => "Bool".into(), T::Str => "String".into(),
            T::Arr(t) => format!("List<{}>", self.name(t)), T::Opt(t) => format!("Option<{}>", self.name(t)),
            T::Struct(i) => format!("S{i}"), T::Enum(i) => format!("E{i}"),
        }
    }
    fn copy(&self, t: &T) -> bool {
        match t {
            T::Arr(t) | T::Opt(t) => self.copy(t),
            T::Struct(i) => !self.structs[*i].close && self.structs[*i].fields.iter().all(|t| self.copy(t)),
            T::Enum(i) => self.enums[*i].iter().flatten().all(|t| self.copy(t)),
            _ => true,
        }
    }
    fn ty(&mut self, deep: usize) -> T {
        match self.r.below(if deep == 0 { 7 } else { 12 }) {
            0..=2 => I64, 3 => T::Int(*self.r.pick(&["I32", "U8", "U64", "I8"])), 4 => T::Bool, 5 | 6 => T::Str,
            7 | 8 => T::Arr(self.ty(deep - 1).into()), 9 => T::Opt(self.ty(deep - 1).into()),
            10 if !self.structs.is_empty() => T::Struct(self.r.below(self.structs.len())),
            11 if !self.enums.is_empty() => T::Enum(self.r.below(self.enums.len())),
            _ => I64,
        }
    }
    fn fresh(&mut self, p: &str) -> String { self.n += 1; format!("{p}{}", self.n) }
    fn line(&mut self, s: impl AsRef<str>) { let _ = writeln!(self.out, "{}{}", "    ".repeat(self.tab), s.as_ref()); }
    fn add(&mut self, name: String, ty: T, var: bool, own: bool) { self.vars.push(Var { name, ty, var, alive: true, own, depth: self.depth, lock: 0, block: self.block }); }

    /// Sitios de tipo `t` que se pueden leer: variables, campos y elementos.
    fn read(&mut self, t: &T) -> Option<String> {
        let mut found = vec![];
        for v in self.vars.iter().filter(|v| v.alive && v.lock < 100) {
            if v.ty == *t { found.push(v.name.clone()); }
            if let T::Struct(i) = &v.ty { for (k, f) in self.structs[*i].fields.iter().enumerate() { if f == t { found.push(format!("{}.c{k}", v.name)); } } }
        }
        (!found.is_empty()).then(|| self.r.pick(&found).clone())
    }
    /// Desde aquí, si `place` es una variable o algo suyo, nadie la cambia ni la mueve: hay que restar su `lock` después.
    fn lend(&mut self, place: &str) -> Option<usize> {
        let v = self.vars.iter().position(|v| place.split('.').next() == Some(&v.name))?;
        self.vars[v].lock += 1;
        Some(v)
    }
    fn edits(&mut self, t: impl Fn(&T) -> bool) -> Option<usize> {
        let found: Vec<_> = (0..self.vars.len()).filter(|i| { let v = &self.vars[*i]; v.alive && v.var && v.lock == 0 && t(&v.ty) }).collect();
        (!found.is_empty()).then(|| *self.r.pick(&found))
    }

    fn lit(&mut self, k: &str) -> String {
        let n = match self.r.below(12) { 0 => 100, 1 => 127, _ => self.r.below(8) as i64 };
        let n = if !k.starts_with('U') && self.r.chance(20) { -n } else { n };
        if k == "I64" { n.to_string() } else { format!("{k}({n})") }
    }

    /// Un valor nuevo de tipo `t`.
    fn expr(&mut self, t: &T, deep: usize) -> String {
        let copy = self.copy(t);
        if !copy && self.r.chance(50) {
            let found: Vec<_> = (0..self.vars.len()).filter(|i| { let v = &self.vars[*i]; v.alive && v.own && v.lock == 0 && v.depth == self.depth && v.ty == *t }).collect();
            if !found.is_empty() { let i = *self.r.pick(&found); self.vars[i].alive = false; return format!("move {}", self.vars[i].name); }
        }
        if copy && self.r.chance(35) && let Some(p) = self.read(t) { return p; }
        if deep > 0 && self.r.chance(25) {
            let found: Vec<_> = (0..self.funs.len()).filter(|i| self.funs[*i].ret == *t && !self.funs[*i].yields).collect();
            if !found.is_empty() { let i = *self.r.pick(&found); if let Some(c) = self.call(i, deep - 1) { return c; } }
        }
        if deep > 0 && copy && self.r.chance(8) { let c = self.expr(&T::Bool, 0); let (a, b) = (self.expr(t, deep - 1), self.expr(t, deep - 1)); return format!("(if {c} then {a} else {b})"); }
        if deep > 0 && copy && self.r.chance(8) && let Some(xs) = self.read(&T::Arr(t.clone().into())) {
            let v = self.lend(&xs); let i = self.expr(&I64, deep - 1); if let Some(v) = v { self.vars[v].lock -= 1; }
            let d = self.expr(t, deep - 1);
            return format!("Si({xs}.Get({i}), {d})");
        }
        match t {
            T::Int(k) => {
                if deep == 0 { return self.lit(k); }
                match self.r.below(20) {
                    0..=4 => self.lit(k),
                    5..=8 => { let op = *self.r.pick(&["Add", "Sub", "Mul"]); let how = *self.r.pick(&["Wrapping", "Saturating"]); let (a, b) = (self.expr(t, deep - 1), self.expr(t, deep - 1)); format!("({a}).{how}{op}({b})") }
                    9 => { let op = *self.r.pick(&["+", "-", "*", "/", "%"]); let (a, b) = (self.expr(t, deep - 1), self.expr(t, deep - 1)); format!("({a} {op} {b})") }
                    10 => { let op = *self.r.pick(&["Add", "Sub", "Mul"]); let (a, b, c) = (self.expr(t, deep - 1), self.expr(t, deep - 1), self.lit(k)); format!("Bien(({a}).Try{op}({b}), {c})") }
                    // Se queda con los bits bajos, así que no falla. Los bits, solo sin signo.
                    15 => { let from = *self.r.pick(&["I64", "I32", "U8", "U64", "I8"]); let how = *self.r.pick(&["Wrapping", "Saturating"]); let e = self.typed(&T::Int(from), deep - 1); format!("({e}).{how}{k}()") }
                    16 if k.starts_with('U') => { let op = *self.r.pick(&["BitAnd", "BitOr", "BitXor"]); let (a, b) = (self.typed(t, deep - 1), self.expr(t, deep - 1)); format!("({a}).{op}({b})") }
                    17 if k.starts_with('U') => { let (op, n) = (*self.r.pick(&["ShiftLeft", "ShiftRight", "RotateLeft", "RotateRight"]), self.r.below(8)); let a = self.typed(t, deep - 1); format!("({a}).{op}({n}).BitNot()") }
                    18 => { let (from, d) = (*self.r.pick(&["I64", "U64", "I8"]), self.lit(k)); let e = self.typed(&T::Int(from), deep - 1); format!("Bien(({e}).Try{k}(), {d})") }
                    11 if *k == "I64" => { let e = self.ty(1); match self.read(&T::Arr(e.into())) { Some(p) => format!("Len({p})"), None => self.lit(k) } }
                    12 if *k == "I64" => { let s = self.expr(&T::Str, deep - 1); format!("({s}).ByteLen()") }
                    13 if *k == "I64" => { let e = self.expr(&T::Int("U8"), deep - 1); format!("I64({e})") }
                    14 => { let (a, b) = (self.expr(t, deep - 1), self.expr(t, deep - 1)); format!("Max({a}, {b})") }
                    _ => self.lit(k),
                }
            }
            T::Bool => {
                if deep == 0 { return self.r.pick(&["true", "false"]).to_string(); }
                match self.r.below(5) {
                    0 => { let (a, b) = (self.expr(t, deep - 1), self.expr(t, deep - 1)); let op = *self.r.pick(&["and", "or"]); format!("({a} {op} {b})") }
                    1 => format!("(not {})", self.expr(t, deep - 1)),
                    _ => { let mut u = self.ty(1); if !self.copy(&u) { u = T::Str; } let (a, b) = (self.typed(&u, deep - 1), self.expr(&u, deep - 1)); let op = *self.r.pick(&["==", "!=", "<", ">="]); format!("({a} {op} {b})") }
                }
            }
            T::Str => {
                if deep == 0 { return format!("{:?}", self.r.pick(&["", "a", "ñu", "largo de verdad"])); }
                match self.r.below(4) {
                    0 => { let mut u = self.ty(1); if !self.copy(&u) { u = I64; } let e = self.typed(&u, deep - 1); let v = self.expr(&I64, 0); if e.contains('"') { format!("\"{{{v}}}!\"") } else { format!("\"<{{{e}}}{{{v}}}>\"") } }
                    1 => { let s = self.expr(t, deep - 1); format!("({s}).ToUpper()") }
                    _ => self.expr(t, 0),
                }
            }
            T::Arr(e) => {
                if copy && deep > 0 && self.r.chance(15) && let Some(p) = self.read(t) { return format!("{p}[0..<Min(Len({p}), {})]", self.r.below(4)); }
                let n = self.r.below(3) + 1;
                let xs: Vec<_> = (0..n).map(|_| self.expr(e, deep.saturating_sub(1))).collect();
                format!("[{}]", xs.join(", "))
            }
            T::Opt(e) => if self.r.chance(25) { format!("Nada<{}>()", self.name(e)) } else { format!("Some({})", self.expr(e, deep.saturating_sub(1))) },
            T::Struct(i) => {
                let i = *i;
                if deep > 0 && copy && self.r.chance(20) { let (a, b) = (self.expr(t, deep - 1), self.expr(t, deep - 1)); return format!("({a} + {b})"); }
                let fields = self.structs[i].fields.clone();
                let xs: Vec<_> = fields.iter().map(|f| self.expr(f, deep.saturating_sub(1))).collect();
                format!("S{i}({})", xs.join(", "))
            }
            T::Enum(i) => {
                let k = self.r.below(self.enums[*i].len());
                let xs: Vec<_> = self.enums[*i][k].clone().iter().map(|f| self.expr(f, deep.saturating_sub(1))).collect();
                if xs.is_empty() { format!("E{i}.V{k}") } else { format!("E{i}.V{k}({})", xs.join(", ")) }
            }
        }
    }
    /// Igual, pero el tipo se deduce sin ayuda del entorno.
    fn typed(&mut self, t: &T, deep: usize) -> String { self.expr(t, deep) }

    fn call(&mut self, i: usize, deep: usize) -> Option<String> {
        let params = self.funs[i].params.clone();
        let (mut locked, mut lent, mut args) = (vec![], vec![], vec![]);
        // Lo que se presta para cambiar no puede aparecer en otro argumento.
        let mut edit = vec![None; params.len()];
        for (k, (m, t)) in params.iter().enumerate() {
            if *m == Mode::Edit {
                let Some(v) = self.edits(|x| x == t) else { for v in locked { self.vars[v as usize].lock -= 100; } return None };
                self.vars[v].lock += 100; locked.push(v as u32); edit[k] = Some(v);
            }
        }
        for (k, (m, t)) in params.iter().enumerate() {
            let arg = match m {
                Mode::Edit => format!("edit {}", self.vars[edit[k].unwrap()].name),
                Mode::View => match self.read(t) { Some(p) if self.r.chance(60) || !self.copy(t) => p, _ => self.expr(t, deep) },
                Mode::Move => self.expr(t, deep),
            };
            // Lo que se presta para leer no lo pueden cambiar ni mover los argumentos que van detrás.
            if *m == Mode::View { lent.extend(self.lend(&arg)); }
            args.push(arg);
        }
        for v in lent { self.vars[v].lock -= 1; }
        for v in locked { self.vars[v as usize].lock -= 100; }
        Some(format!("{}({})", self.funs[i].name, args.join(", ")))
    }

    fn show(&mut self, v: &str, t: &T) {
        if self.quiet { return; }
        if self.copy(t) { self.line(format!("Print({v});")); }
        else if let T::Struct(i) = t { for (k, f) in self.structs[*i].fields.clone().iter().enumerate() { if self.copy(f) { self.line(format!("Print({v}.c{k});")); } } }
        else if let T::Arr(_) = t { self.line(format!("Print(Len({v}));")); }
    }

    fn open(&mut self, head: String, body: impl FnOnce(&mut Self)) {
        self.line(format!("{head} {{"));
        let (n, block) = (self.vars.len(), self.block);
        self.n += 1; self.block = self.n; self.tab += 1;
        body(self);
        self.tab -= 1; self.block = block; self.vars.truncate(n);
        self.line("}");
    }
    fn looped(&mut self, head: String, body: impl FnOnce(&mut Self)) { self.depth += 1; self.open(head, |g| { body(g) }); self.depth -= 1; }

    fn stmts(&mut self, n: usize) { for _ in 0..n { if self.fuel == 0 { return; } self.fuel -= 1; self.stmt(); } }

    fn stmt(&mut self) {
        match self.r.below(20) {
            0..=4 => {
                let t = self.ty(2); let var = self.r.chance(60); let v = self.fresh("v");
                let e = if matches!(t, T::Arr(_)) && self.r.chance(15) { "[]".into() } else { self.expr(&t, 2) };
                self.line(format!("{} {v}: {} = {e};", if var { "var" } else { "let" }, self.name(&t)));
                self.add(v, t, var, true);
            }
            5 | 6 => {
                // Asignar: también llena de nuevo lo que se entregó en este mismo bloque.
                let found: Vec<_> = (0..self.vars.len()).filter(|i| { let v = &self.vars[*i]; v.var && v.lock == 0 && (v.alive || v.own && v.block == self.block) }).collect();
                if found.is_empty() { return; }
                let i = *self.r.pick(&found); let (name, t, alive) = (self.vars[i].name.clone(), self.vars[i].ty.clone(), self.vars[i].alive);
                if alive && let T::Struct(s) = &t && self.r.chance(50) {
                    let k = self.r.below(self.structs[*s].fields.len()); let f = self.structs[*s].fields[k].clone();
                    self.vars[i].lock += 1; let e = self.expr(&f, 2); self.vars[i].lock -= 1;
                    return self.line(format!("{name}.c{k} = {e};"));
                }
                if alive && t == I64 && self.r.chance(50) { let e = self.expr(&t, 1); return self.line(format!("{name} = {name}.WrappingAdd({e});")); }
                self.vars[i].lock += 1; let e = self.expr(&t, 2); self.vars[i].lock -= 1;
                self.line(format!("{name} = {e};")); self.vars[i].alive = true;
            }
            7 | 8 => { let live: Vec<_> = self.vars.iter().filter(|v| v.alive && v.lock < 100).map(|v| (v.name.clone(), v.ty.clone())).collect(); if !live.is_empty() { let (v, t) = self.r.pick(&live).clone(); self.show(&v, &t); } }
            9 => { let c = self.expr(&T::Bool, 2); let n = 1 + self.r.below(3); self.open(format!("if {c}"), |g| g.stmts(n)); if self.r.chance(50) { self.out.pop(); self.out.push(' '); let tab = std::mem::take(&mut self.tab); self.line("else {"); self.tab = tab + 1; let (v, b) = (self.vars.len(), self.block); self.n += 1; self.block = self.n; self.stmts(2); self.vars.truncate(v); self.block = b; self.tab = tab; self.line("}"); } }
            10 => { let i = self.fresh("i"); let n = self.r.below(4); let k = 1 + self.r.below(3); self.looped(format!("for {i} in 0..<{n}"), |g| { g.add(i, I64, false, true); g.stmts(k); g.jump(); }); }
            11 => {
                let Some(i) = self.edits(|t| matches!(t, T::Arr(_))) else { return };
                let (xs, T::Arr(t)) = (self.vars[i].name.clone(), self.vars[i].ty.clone()) else { unreachable!() };
                let x = self.fresh("x"); let edit = self.r.chance(50); let k = 1 + self.r.below(2);
                self.vars[i].lock += if edit { 100 } else { 1 };
                self.looped(format!("for {}{x} in {xs}", if edit { "edit " } else { "" }), |g| { g.add(x.clone(), *t.clone(), edit, false); g.show(&x, &t); g.stmts(k); g.jump(); });
                self.vars[i].lock -= if edit { 100 } else { 1 };
            }
            12 | 13 => {
                let Some(i) = self.edits(|t| matches!(t, T::Arr(_))) else { return };
                let (xs, T::Arr(t)) = (self.vars[i].name.clone(), self.vars[i].ty.clone()) else { unreachable!() };
                if self.r.chance(65) { self.vars[i].lock += 100; let e = self.expr(&t, 2); self.vars[i].lock -= 100; self.line(format!("Push(edit {xs}, {e});")); }
                else { let v = self.fresh("p"); self.line(format!("let {v} = Pop(edit {xs});")); self.add(v, T::Opt(t), false, true); }
            }
            14 => {
                let found: Vec<_> = (0..self.funs.len()).filter(|i| !self.funs[*i].yields).collect();
                if found.is_empty() { return; }
                let i = *self.r.pick(&found); if let Some(c) = self.call(i, 1) { let v = self.fresh("r"); self.line(format!("let {v} = {c};")); let t = self.funs[i].ret.clone(); self.show(&v, &t); self.add(v, t, false, true); }
            }
            15 => {
                let found: Vec<_> = (0..self.funs.len()).filter(|i| self.funs[*i].yields).collect();
                if found.is_empty() { return; }
                let i = *self.r.pick(&found); let Some(c) = self.call(i, 1) else { return };
                let (x, t, k) = (self.fresh("y"), self.funs[i].ret.clone(), 1 + self.r.below(2));
                self.looped(format!("for {x} in {c}"), |g| { g.add(x.clone(), t.clone(), false, true); g.show(&x, &t); g.stmts(k); g.jump(); });
            }
            16 | 17 => self.matches(),
            18 => {
                // Una closure que presta o se lleva una variable.
                let caught: Vec<_> = (0..self.vars.len()).filter(|i| { let v = &self.vars[*i]; v.alive && v.lock == 0 && v.own && self.copy(&v.ty) }).collect();
                if caught.is_empty() { return; }
                let i = *self.r.pick(&caught); let (v, t) = (self.vars[i].name.clone(), self.vars[i].ty.clone());
                self.vars[i].lock += 1; let f = self.fresh("f"); let a = self.expr(&I64, 1); self.vars[i].lock -= 1; let how = *self.r.pick(&["", " [move v]", " [v]"]);
                if how == " [move v]" { let c = self.fresh("m"); self.line(format!("let {c} = {v};")); self.line(format!("let {f} = fn [move {c}](k: view I64) -> {} {{ if k == 1 {{ return {c}; }} return {c}; }};", self.name(&t))); }
                else { self.line(format!("let {f} = fn(k: view I64) -> {} {{ if k == 1 {{ return {v}; }} return {v}; }};", self.name(&t))); }
                self.line(format!("Print({f}({a}));")); self.line(format!("Drop({f});"));
            }
            _ => {
                let Some(i) = self.edits(|_| true) else { return }; let (v, t) = (self.vars[i].name.clone(), self.vars[i].ty.clone());
                self.vars[i].lock += 100; let e = self.expr(&t, 1); self.vars[i].lock -= 100; let o = self.fresh("o");
                self.line(format!("let {o} = Replace(edit {v}, {e});")); self.show(&o, &t); self.add(o, t, false, true);
            }
        }
    }

    fn jump(&mut self) {
        if self.r.chance(15) { let c = self.expr(&T::Bool, 1); let w = *self.r.pick(&["break", "continue"]); self.line(format!("if {c} {{ {w}; }}")); }
        else if self.r.chance(8) && let Some(t) = self.ret.clone() { let d = std::mem::replace(&mut self.depth, usize::MAX); let e = self.expr(&t, 1); self.depth = d; let c = self.r.chance(50); self.line(format!("if {c} {{ return {e}; }}")); }
    }

    fn matches(&mut self) {
        let found: Vec<_> = (0..self.vars.len()).filter(|i| { let v = &self.vars[*i]; v.alive && v.lock == 0 && matches!(v.ty, T::Opt(_) | T::Enum(_)) }).collect();
        if found.is_empty() { return; }
        let i = *self.r.pick(&found); let v = self.vars[i].clone();
        let mode = match self.r.below(3) { 0 if v.own && v.depth == self.depth => Mode::Move, 1 if v.var => Mode::Edit, _ => Mode::View };
        let word = match mode { Mode::Move => "move ", Mode::Edit => "edit ", Mode::View => "" };
        match mode { Mode::Move => self.vars[i].alive = false, Mode::Edit => self.vars[i].lock += 100, Mode::View => self.vars[i].lock += 1 }
        let arms: Vec<(String, Vec<T>)> = match &v.ty { T::Opt(t) => vec![("Some".into(), vec![(**t).clone()]), ("None".into(), vec![])], T::Enum(e) => self.enums[*e].iter().enumerate().map(|(k, f)| (format!("E{e}.V{k}"), f.clone())).collect(), _ => unreachable!() };
        self.line(format!("match {word}{} {{", v.name)); self.tab += 1;
        let before: Vec<_> = self.vars.iter().map(|v| v.alive).collect(); let mut dead = vec![false; before.len()];
        // A veces varios casos comparten el mismo: con un dato del mismo tipo de cada uno, si lo tienen, o sin ninguno.
        let mut groups: Vec<Vec<(String, Vec<T>)>> = vec![];
        for a in arms { if !groups.is_empty() && self.r.chance(35) { groups.last_mut().unwrap().push(a); } else { groups.push(vec![a]); } }
        for group in groups {
            let shared: Vec<T> = if group.len() > 1 { group[0].1.iter().find(|t| group.iter().all(|g| g.1.contains(t)) && self.r.chance(80)).cloned().into_iter().collect() } else { group[0].1.clone() };
            let names: Vec<_> = shared.iter().map(|_| self.fresh("b")).collect();
            let pattern = group.iter().map(|(head, fields)| {
                let mut parts: Vec<String> = if group.len() > 1 { vec!["_".into(); fields.len()] } else { names.iter().map(|n| format!("{word}{n}")).collect() };
                if group.len() > 1 && let Some(t) = shared.first() { let all: Vec<_> = (0..fields.len()).filter(|k| fields[*k] == *t).collect(); let k = *self.r.pick(&all); parts[k] = format!("{word}{}", names[0]); }
                if parts.is_empty() { head.clone() } else { format!("{head}({})", parts.join(", ")) }
            }).collect::<Vec<_>>().join(" or ");
            let fields = shared;
            self.open(format!("{pattern} =>"), |g| { for (n, t) in names.iter().zip(&fields) { g.add(n.clone(), t.clone(), mode == Mode::Edit, mode == Mode::Move); g.show(n, t); } g.stmts(2); });
            self.out.pop(); self.out.push_str(",\n");
            for (k, a) in before.iter().enumerate() { dead[k] |= *a && !self.vars[k].alive; self.vars[k].alive = *a; }
        }
        for (k, d) in dead.iter().enumerate() { if *d { self.vars[k].alive = false; } }
        self.tab -= 1; self.line("}");
        match mode { Mode::Move => {}, Mode::Edit => self.vars[i].lock -= 100, Mode::View => self.vars[i].lock -= 1 }
    }

    pub fn program(seed: u64) -> String {
        let mut g = Gen { r: Rng::new(seed), out: String::new(), tab: 0, n: 0, fuel: 90, vars: vec![], structs: vec![], enums: vec![], funs: vec![], depth: 0, block: 0, ret: None, quiet: false };
        g.line("fn Nada<T>() -> Option<T> { return None; }");
        g.line("fn Si<T>(o: move Option<T>, d: move T) -> T { match move o { Some(move x) => { return move x; }, None => { return move d; } } }");
        g.line("fn Bien<T>(o: move Result<T, I64>, d: move T) -> T { match move o { Ok(move x) => { return move x; }, Err(_) => { return move d; } } }");
        g.line("fn Max<T: Order and Copy>(a: view T, b: view T) -> T { return if a < b then b else a; }");
        g.line("fn Min<T: Order and Copy>(a: view T, b: view T) -> T { return if b < a then b else a; }");
        g.line("trait Peso { type Salida: Format; fn Dar(self: view) -> Self.Salida; fn Dos(self: view) -> String { return \"{self.Dar()}+{self.Dar()}\"; } }");
        g.line("fn Pesar<T: Peso>(x: view T) -> String { return x.Dos(); }");
        for i in 0..2 + g.r.below(3) {
            let n = 1 + g.r.below(3); let mut fields: Vec<_> = (0..n).map(|_| g.ty(1)).collect();
            let close = g.r.chance(35); if close { fields[0] = I64; }
            g.structs.push(Struct { fields: fields.clone(), close });
            let me = T::Struct(i); let copy = g.copy(&me);
            let text: String = fields.iter().enumerate().map(|(k, t)| format!("c{k}: {}; ", g.name(t))).collect();
            if copy { let custom = g.r.chance(25); g.line(format!("@derive({}PartialEq, Order, Hash)", if custom { "" } else { "Format, " })); if custom { g.line(format!("struct S{i} {{ {text}}}")); g.line(format!("impl Format for S{i} {{ fn Format(self: view) -> String {{ return \"~{{self.c0}}\"; }} }}")); } else { g.line(format!("struct S{i} {{ {text}}}")); } }
            else { g.line(format!("struct S{i} {{ {text}}}")); }
            if close { g.line(format!("impl Resource for S{i} {{ fn Close(self: edit) {{ Print(\"cierra S{i} {{self.c0}}\"); }} }}")); }
            if copy {
                let k = g.r.below(n);
                g.line(format!("impl Add<S{i}> for S{i} {{ type Output = S{i}; fn Add(self: view, o: view S{i}) -> S{i} {{ var r = self; r.c{k} = o.c{k}; return r; }} }}"));
                g.line(format!("impl Peso for S{i} {{ type Salida = {}; fn Dar(self: view) -> {} {{ return self.c{k}; }} }}", g.name(&fields[k]), g.name(&fields[k])));
            }
        }
        for i in 0..1 + g.r.below(2) {
            let vs: Vec<Vec<T>> = (0..2 + g.r.below(2)).map(|_| (0..g.r.below(3)).map(|_| g.ty(1)).collect()).collect();
            g.enums.push(vs.clone());
            if g.copy(&T::Enum(i)) { g.line("@derive(Format, PartialEq, Order, Hash)"); }
            let text: Vec<_> = vs.iter().enumerate().map(|(k, f)| if f.is_empty() { format!("V{k}") } else { format!("V{k}({})", f.iter().map(|t| g.name(t)).collect::<Vec<_>>().join(", ")) }).collect();
            g.line(format!("enum E{i} {{ {} }}", text.join(", ")));
        }
        for i in 0..2 + g.r.below(4) {
            let yields = g.r.chance(30);
            let params: Vec<_> = (0..g.r.below(4)).map(|_| (if yields { Mode::Move } else { *g.r.pick(&[Mode::View, Mode::View, Mode::Edit, Mode::Move]) }, g.ty(2))).collect();
            let ret = g.ty(2); g.vars.clear(); g.ret = (!yields).then(|| ret.clone());
            let text: Vec<_> = params.iter().enumerate().map(|(k, (m, t))| { g.add(format!("a{k}"), t.clone(), *m == Mode::Edit, *m == Mode::Move); format!("a{k}: {}{}", match m { Mode::View => "view ", Mode::Edit => "edit ", Mode::Move => "move " }, g.name(t)) }).collect();
            g.fuel = 14;
            let head = format!("{}fn F{i}({}) -> {}", if yields { "gen " } else { "" }, text.join(", "), g.name(&ret));
            g.open(head, |g| {
                if yields { for _ in 0..1 + g.r.below(3) { let n = g.r.below(3); g.stmts(n); let e = g.expr(&ret, 2); g.line(format!("yield {e};")); } }
                else { let n = 2 + g.r.below(5); g.stmts(n); let e = g.expr(&ret, 2); g.line(format!("return {e};")); }
            });
            g.funs.push(Fun { name: format!("F{i}"), params, ret, yields });
        }
        g.vars.clear(); g.fuel = 60; g.ret = None;
        g.open("fn Main()".into(), |g| {
            for i in 0..g.structs.len() { if g.copy(&T::Struct(i)) { let e = g.expr(&T::Struct(i), 1); g.line(format!("Print(Pesar({e}));")); } }
            g.stmts(30); g.line("Print(\"fin\");");
        });
        g.out
    }
}
