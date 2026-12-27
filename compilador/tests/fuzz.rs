//! Programas al azar, siempre bien tipados: el comprobador los acepta y el intérprete y el
//! ejecutable hacen lo mismo, sin optimizar y optimizado. Y programas del corpus estropeados al azar: el comprobador nunca
//! se cae, y lo que acepte se comporta igual en los dos.
//!
//! `NEXO_FUZZ=N` cambia cuántos, `NEXO_SEMILLA=N` por dónde empieza. Con `NEXO_CC` apuntando a
//! un guion que añada `-fsanitize=address,undefined` se vigila además la memoria. Con `NEXO_SOLO_INTERPRETE=1` no se construye
//! ningún ejecutable, y caben muchos más.
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng { Rng(seed.wrapping_mul(0x9e3779b97f4a7c15) ^ 0x1234567) }
    fn next(&mut self) -> u64 { self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15); let mut z = self.0; z = (z ^ z >> 30).wrapping_mul(0xbf58476d1ce4e5b9); z = (z ^ z >> 27).wrapping_mul(0x94d049bb133111eb); z ^ z >> 31 }
    fn below(&mut self, n: usize) -> usize { (self.next() % n.max(1) as u64) as usize }
    fn chance(&mut self, percent: usize) -> bool { self.below(100) < percent }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T { &xs[self.below(xs.len())] }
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

struct Gen {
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

    fn program(seed: u64) -> String {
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

/// Parte un programa en trozos que se pueden barajar.
fn pieces(s: &str) -> Vec<&str> {
    let mut out = vec![]; let mut start = 0; let mut kind = 0;
    for (i, c) in s.char_indices() { let k = if c.is_alphanumeric() || c == '_' { 1 } else if c.is_whitespace() { 2 } else { 3 }; if i > start && (k != kind || k == 3) { out.push(&s[start..i]); start = i; } kind = k; }
    out.push(&s[start..]); out
}
fn spoil(r: &mut Rng, s: &str) -> String {
    let mut p: Vec<String> = pieces(s).into_iter().map(str::to_owned).collect();
    for _ in 0..1 + r.below(3) {
        let solid: Vec<_> = (0..p.len()).filter(|i| !p[*i].trim().is_empty()).collect(); if solid.is_empty() { break; }
        let (a, b) = (*r.pick(&solid), *r.pick(&solid));
        match r.below(7) {
            0 => { p.remove(a); } 1 => { let x = p[b].clone(); p.insert(a, x); } 2 => p.swap(a, b), 3 | 4 => p[a] = p[b].clone(),
            5 => p[a] = r.pick(&["edit", "move", "view", "", "1", "[]", "{", "}", "(", ")", "return", "self", "T", "0..<3", "?", "\"{", "None", "comptime", "Drop"]).to_string(),
            // Mover una línea entera de sitio: así salen los usos fuera de orden.
            _ => { let text = p.concat(); let mut l: Vec<_> = text.split_inclusive(';').map(str::to_owned).collect(); let (a, b) = (r.below(l.len()), r.below(l.len())); if r.chance(50) { l.swap(a, b); } else { let x = l[a].clone(); l.insert(b, x); } p = pieces(&l.concat()).into_iter().map(str::to_owned).collect(); }
        }
    }
    p.concat()
}

/// Salida, errores y código; `None` si no acaba a tiempo.
fn run(program: &mut Command, tmp: &Path, tag: &str) -> Option<(String, String, Option<i32>)> {
    let (o, e) = (tmp.join(format!("{tag}.out")), tmp.join(format!("{tag}.err")));
    let mut child = program.stdin(Stdio::null()).stdout(std::fs::File::create(&o).unwrap()).stderr(std::fs::File::create(&e).unwrap()).spawn().unwrap();
    let start = Instant::now();
    let code = loop {
        if let Some(s) = child.try_wait().unwrap() { break s.code(); }
        if start.elapsed() > Duration::from_secs(5) || std::fs::metadata(&o).is_ok_and(|m| m.len() > 1 << 24) { let _ = child.kill(); let _ = child.wait(); return None; }
        std::thread::sleep(Duration::from_millis(1));
    };
    let read = |p: &Path| String::from_utf8_lossy(&std::fs::read(p).unwrap()).replace('\r', "");
    // Con ASan la pila del programa le parece rara y lo avisa; no es un fallo.
    let e: String = read(&e).split_inclusive('\n').filter(|l| !["WARNING: ASan is ignoring", "False positive error", "For details see"].iter().any(|w| l.contains(w))).collect();
    Some((read(&o), e, code))
}

fn both(src: &str, tmp: &Path, tag: &str, modes: &[&str]) -> Result<bool, String> {
    let file = tmp.join(format!("{tag}.n")); std::fs::write(&file, src).unwrap();
    let Some(a) = run(Command::new(NEXO).arg("run").arg(&file), tmp, tag) else { return Ok(false) };
    if a.2.is_none() || a.2 == Some(70) || a.1.contains("panicked") { return Err(format!("el intérprete se cae: {a:?}")); }
    // Cada motor tiene su pila: lo escrito antes de agotarla no tiene por qué ser lo mismo.
    if a.1.contains("se agotó la pila de llamadas") { return Ok(false); }
    // Solo con el intérprete caben muchas más semillas en el mismo rato.
    if std::env::var_os("NEXO_SOLO_INTERPRETE").is_some() { return Ok(a.2 == Some(0)); }
    let exe = tmp.join(tag).with_extension("exe");
    let (p, r) = nexo::cost::compile(&file.to_string_lossy(), src, true);
    let (p, r) = (p.map_err(|_| "ya no compila")?, r.ok_or("sin costes")?);
    for how in modes {
        let debug = *how != "optimizado";
        let o = nexo::toolchain::Options { output: exe.clone(), debug, unit: Some(2000), cache: Some("no".into()), ..Default::default() };
        let made = if debug && !tag.ends_with(['1', '3', '5', '7', '9']) {
            // El ejecutable comprueba además lo que `nexo check --costs` dice de cada instrucción.
            nexo::toolchain::build(&nexo::cgen::generate_audited(&p, &r.marks), &o)
        } else {
            // Sin optimizar, en varias partes, como un programa grande.
            nexo::toolchain::build_program(&p, &o)
        };
        if let Err(e) = made { return Err(format!("no se construye {how}: {}", e.chars().take(2000).collect::<String>())); }
        let b = run(&mut Command::new(&exe), tmp, tag).ok_or("el ejecutable no acaba")?;
        // Uno estropeado puede depender del reloj, como lo que cabe en un tiempo límite: ni el intérprete repite lo que dio.
        if a != b && run(Command::new(NEXO).arg("run").arg(&file), tmp, tag).as_ref() != Some(&a) { return Ok(false); }
        if a != b { return Err(format!("{how}: intérprete {:?} {:?}\nejecutable {:?} {:?}\nsalidas {}", a.2, a.1, b.2, b.1.chars().take(3000).collect::<String>(), if a.0 == b.0 { "iguales".into() } else { let k = a.0.lines().zip(b.0.lines()).position(|(x, y)| x != y); format!("distintas desde la línea {k:?}: {:?} / {:?}", k.and_then(|k| a.0.lines().nth(k)), k.and_then(|k| b.0.lines().nth(k))) })); }
    }
    Ok(a.2 == Some(0))
}

fn many(what: &str, count: u64, job: impl Fn(u64, &Path) -> Result<bool, String> + Sync) {
    let number = |n: &str, d| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (first, count) = (number("NEXO_SEMILLA", 1), number("NEXO_FUZZ", count));
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("fuzz-{what}")); std::fs::create_dir_all(&tmp).unwrap();
    let (next, bad, good) = (AtomicU64::new(first), Mutex::new(vec![]), AtomicU64::new(0));
    std::thread::scope(|s| for _ in 0..4 { std::thread::Builder::new().stack_size(1 << 28).spawn_scoped(s, || loop {
        let seed = next.fetch_add(1, Ordering::Relaxed); if seed >= first + count || bad.lock().unwrap().len() > 20 { return; }
        match job(seed, &tmp) { Ok(g) => { good.fetch_add(g as u64, Ordering::Relaxed); } Err(e) => bad.lock().unwrap().push(format!("{what} {seed}: {e}")) }
        for x in ["exe", "out", "err"] { let _ = std::fs::remove_file(tmp.join(format!("{seed}.{x}"))); }
    }).unwrap(); });
    let bad = bad.into_inner().unwrap();
    eprintln!("{what}: {count} programas, {} terminan bien", good.into_inner());
    assert!(bad.is_empty(), "en {}:\n{}", tmp.display(), bad.join("\n\n"));
}

#[test]
fn random_programs_agree() {
    many("generados", 60, |seed, tmp| {
        let src = Gen::program(seed);
        if let Err((files, errors)) = nexo::check::compile("p.n", &src, true) { std::fs::write(tmp.join(format!("{seed}.n")), &src).unwrap(); return Err(format!("se rechaza: {}", nexo::diag::render(&files, &errors[0]))); }
        // Se ejecuta con la forma de `nexo fmt`, que no cambia el árbol y a la segunda no cambia nada.
        let Ok(new) = nexo::fmt::format(0, &src) else { return Err("`fmt` no sabe escribirlo".into()) };
        let again = nexo::fmt::format(0, &new.text).ok().map(|n| n.text);
        if again.as_ref() != Some(&new.text) { return Err("`fmt` lo cambia dos veces".into()); }
        both(&new.text, tmp, &seed.to_string(), &["sin optimizar", "optimizado"])
    });
}

#[test]
fn spoiled_programs_are_handled() {
    let mut corpus = vec![];
    for folder in ["contrato/valido", "contrato/invalido", "tests/programas"] { for e in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(folder)).unwrap() { let p = e.unwrap().path(); if p.extension().is_some_and(|x| x == "n") { corpus.push(p); } } }
    corpus.sort();
    let corpus: Vec<_> = corpus.iter().map(|p| std::fs::read_to_string(p).unwrap()).filter(|s| s.len() < 4000 && !s.contains("@link")).collect();
    many("estropeados", 400, |seed, tmp| {
        let mut r = Rng::new(seed); let src = if r.chance(40) { Gen::program(seed) } else { r.pick(&corpus).clone() }; let src = spoil(&mut r, &src);
        let seen = std::panic::catch_unwind(|| nexo::check::compile("p.n", &src, true).is_ok());
        match seen {
            Err(_) => { std::fs::write(tmp.join(format!("{seed}.n")), &src).unwrap(); Err("el comprobador se cae".into()) }
            Ok(false) => Ok(false),
            // Lo que toca archivos, red o la hora no se ejecuta.
            Ok(true) if ["std.fs", "std.net", "std.http", "std.time", "std.random", "std.process", "std.env"].iter().any(|m| src.contains(m)) => Ok(false),
            Ok(true) => both(&src, tmp, &seed.to_string(), &["sin optimizar"]),
        }
    });
}

// ---- Préstamos ----

/// Lo que comparten los casos. `mk` y `Cuenta` se acuerdan de lo que había al prestar: si cambia mientras lo tienen, el programa para.
const LENT: &str = "use std.task;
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
struct Lend { r: Rng, out: String, tab: usize, n: usize, fuel: usize, vars: Vec<(String, Is)>, waits: bool, loops: usize, slices: bool }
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
    fn case(seed: u64) -> String {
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
    fn call(seed: u64, waits: bool) -> String { let c = format!("Caso{seed}(edit p, [1, 2], {})", seed % 7); format!("    {{ Print(\"caso {seed}\"); var p = [3, 4]; {}; Print(Suma(p)); }}\n", if waits { format!("task.Run({c})") } else { c }) }
}

/// Lo que el comprobador acepta no deja ningún préstamo suelto. Con `NEXO_CC` vigilando la memoria, además se ve.
#[test]
fn nothing_borrowed_outlives_its_owner() {
    // De cada tanda, los que se aceptan van juntos en un programa: construirlo es lo que más tarda.
    let seen = [AtomicU64::new(0), AtomicU64::new(0)];
    many("prestamos", 24, |seed, tmp| {
        let (mut all, mut calls) = (LENT.to_owned(), String::new());
        for k in seed * 60..seed * 60 + 60 {
            let case = Lend::case(k);
            let call = Lend::call(k, case.starts_with("async"));
            let one = format!("{LENT}{case}fn Main() {{\n{call}}}\n");
            seen[0].fetch_add(1, Ordering::Relaxed);
            match std::panic::catch_unwind(|| nexo::check::compile("p.n", &one, true).map(|_| ()).map_err(|e| e.1[0].clone())) {
                Err(_) => { std::fs::write(tmp.join(format!("{seed}.n")), &one).unwrap(); return Err(format!("el comprobador se cae en el caso {k}")); }
                // Solo se rechaza por lo prestado o por lo ya entregado: lo demás es un fallo de este generador, o del comprobador.
                Ok(Err(e)) => if !["NX-E1104", "NX-E1105", "NX-E1204", "NX-E1205", "NX-E1318", "NX-E0202"].contains(&e.code) { std::fs::write(tmp.join(format!("{seed}.n")), &one).unwrap(); return Err(format!("caso {k}: {} {}", e.code, e.msg)); },
                Ok(Ok(())) => { seen[1].fetch_add(1, Ordering::Relaxed); all += &case; calls += &call; }
            }
        }
        both(&format!("{all}fn Main() {{\n{calls}}}\n"), tmp, &seed.to_string(), &["sin optimizar"])
    });
    let [all, good] = seen.map(AtomicU64::into_inner);
    eprintln!("prestamos: {good} de {all} se aceptan");
    assert!(good * 12 > all, "se aceptan {good} de {all}: el generador ya no prueba nada");
}
