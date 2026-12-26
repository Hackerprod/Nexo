//! `dyn (…)`: un valor de cualquier tipo que cumpla unas cotas (D08).
//!
//! Aquí el programa se conoce entero, así que no hace falta ni tabla de despacho ni memoria
//! aparte: un `dyn` es un enum cerrado con una variante por cada tipo que el programa convierte
//! a él, y ocupa lo que el mayor. Llamar a un método, llamar a una función guardada, cerrar y
//! mostrar pasan por una función hecha aquí, que mira la variante. Se hacen al final, cuando ya
//! no aparecen tipos nuevos, y ni el intérprete ni el C saben nada de esto.
//!
//! Lo que hace una llamada así se dice sin mirar qué tipos hay: lo que el trait no promete, puede
//! pasar. Si no, añadir un tipo en un sitio rompería una promesa en otro.
use crate::ast::{Calls, Mode, Span};
use crate::check::*;
use crate::diag::R;
use crate::hooks::{Build, Hook, num, part};
use crate::ir::*;
use crate::own::{ALL, ALLOC, BLOCK, IO, mask};
use crate::types::*;
use std::collections::{HashMap, HashSet};

/// Lo que se le hace a un `dyn` sin saber qué lleva.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// El método `n` del trait, con sus argumentos.
    Method(usize, Vec<T>, String),
    /// El trabajo que prepara ese método, si es `async`. Nadie llama a esta función: dice qué puede hacer al esperarlo.
    Work(usize, String),
    /// Llamar a la función que lleva.
    Call,
    Hook(Hook),
}
/// Una función que mira qué lleva un `dyn` y sigue por ahí.
pub struct Dispatch { pub func: F, ty: T, what: What, /** Con cuántos tipos se hizo. */ seen: Option<usize>, /** Lo que puede hacer, según lo que promete. */ pub bits: u8, pub why: String }

struct Variant { ty: Option<T>, key: String, at: Loc }
/// Cada `dyn` y sus tipos, dichos de forma que valga de un programa al siguiente de una sesión.
pub type Order = HashMap<String, Vec<String>>;

#[derive(Default)]
pub struct Dyns {
    /// Los tipos que se convierten a cada `dyn`, por orden, y dónde.
    variants: HashMap<T, Vec<Variant>>,
    /// En la consola: el orden que ya tenían. Un valor vivo sabe su número, no su tipo.
    pub order: Order,
    pub made: Vec<Dispatch>,
    /// Usos de `dyn` por comprobar, mientras no se conocen todos los métodos.
    pending: Vec<(Vec<RBound>, usize, Span)>,
    /// Ya se conocen.
    pub ready: bool,
}

impl Checker {
    /// `dyn` con estas cotas. El orden en que se escriben no importa.
    pub fn mk_dyn(&mut self, mut bs: Vec<RBound>) -> T {
        for b in &mut bs { if let RBound::Trait(_, _, eqs) = b { eqs.sort_by_key(|e| e.0); } }
        bs.sort_by_key(|b| match b { RBound::Trait(t, ..) => (0, *t), RBound::Call { .. } => (1, 0), RBound::Cap(c) => (2, *c as usize) });
        let mut one: Vec<RBound> = vec![];
        for b in bs { if !one.contains(&b) { one.push(b); } }
        self.types.add(Ty::Dyn(one))
    }
    pub fn is_dyn(&self, t: T) -> bool { matches!(self.types.get(t), Ty::Dyn(_)) }
    /// ¿Lleva un `dyn` a la vista?
    pub fn has_dyn(&self, t: T) -> bool {
        match self.types.get(t) { Ty::Dyn(_) => true, Ty::List(e) | Ty::Gen(_, e) | Ty::Future(e, ..) => self.has_dyn(*e), Ty::Adt(_, a) => a.iter().any(|x| self.has_dyn(*x)), _ => false }
    }
    pub fn dyn_name(&self, bs: &[RBound]) -> String {
        let list = |v: Vec<String>| if v.is_empty() { String::new() } else { format!("<{}>", v.join(", ")) };
        let one = |b: &RBound| match b {
            RBound::Cap(c) => c.name().to_owned(),
            RBound::Trait(t, a, eqs) => {
                let t = &self.traits[*t];
                format!("{}{}", t.name, list(a.iter().map(|x| self.tname(*x)).chain(eqs.iter().map(|(i, x)| format!("{}: {}", t.assoc[*i as usize].0, self.tname(*x)))).collect()))
            }
            RBound::Call { calls, params, ret, mask, rest, .. } => {
                let p: Vec<_> = params.iter().map(|(m, t)| format!("{} {}", mode_name(*m), self.tname(*t))).collect();
                // Dos que prometen cosas distintas son tipos distintos: que se vea.
                let kept: Vec<_> = [("create", rest.create), ("copy", rest.copy), ("call", *mask), ("drop", rest.drop)].into_iter().filter(|x| x.1 != 0).map(|(op, m)| format!("{op}({})", crate::own::words(!m))).collect();
                format!("{}({}) -> {}{}", calls.name(), p.join(", "), self.tname(*ret), if kept.is_empty() { String::new() } else { format!(" with {{ {} }}", kept.join(", ")) })
            }
        };
        match bs { [b @ (RBound::Trait(..) | RBound::Cap(_))] => format!("dyn {}", one(b)), _ => format!("dyn ({})", bs.iter().map(one).collect::<Vec<_>>().join(" and ")) }
    }

    // ---- Qué traits sirven ----

    /// Apunta que alguien escribió este `dyn`; se comprueba en cuanto se puede.
    pub fn use_dyn(&mut self, bs: Vec<RBound>, m: usize, s: Span) -> R<()> {
        if self.dyns.ready { return self.fit_for_dyn(&bs, m, s); }
        self.dyns.pending.push((bs, m, s));
        Ok(())
    }
    pub fn check_dyns(&mut self) -> R<()> {
        for (bs, m, s) in std::mem::take(&mut self.dyns.pending) { self.fit_for_dyn(&bs, m, s)?; }
        self.dyns.ready = true;
        Ok(())
    }
    /// Solo vale lo que se puede hacer sin saber el tipo.
    fn fit_for_dyn(&mut self, bs: &[RBound], m: usize, s: Span) -> R<()> {
        for b in bs {
            let (tr, args, eqs) = match b {
                RBound::Cap(Cap::Format | Cap::Copy) | RBound::Call { .. } => continue,
                RBound::Cap(c) => return Err(self.diag(m, s, "NX-E1503", format!("`{}` no puede ir en un `dyn`: dos valores pueden ser de tipos distintos", c.name())).help("pon en tu trait un método que dé el dato que quieres comparar")),
                RBound::Trait(tr, a, eqs) => (*tr, a.clone(), eqs.clone()),
            };
            let name = self.traits[tr].name.clone();
            if tr == self.lang.neg || self.lang.ops.contains(&tr) { return Err(self.diag(m, s, "NX-E1503", format!("`{name}` no puede ir en un `dyn`: es un operador")).help("pon en tu trait un método que haga la cuenta")); }
            if [self.special.region, self.special.layout].contains(&Some(tr)) { return Err(self.diag(m, s, "NX-E1503", format!("`{name}` no puede ir en un `dyn`"))); }
            let mut methods: Vec<_> = self.traits[tr].methods.values().copied().collect();
            methods.sort_unstable();
            for f in methods {
                let (d, sig, o) = (self.fns[f].decl.clone(), self.fns[f].sig.clone(), self.fns[f].owner);
                let n = &d.name.name;
                let why = if !d.generics.is_empty() { Some(("tiene parámetros de tipo propios".to_owned(), "su código depende de un tipo que aquí no se sabe; deja ese método en otro trait")) }
                    else if d.is_gen { Some(("es un generador".into(), "devuelve el que lleve dentro cada tipo, que es distinto; deja ese método en otro trait")) }
                    else if d.params.first().is_none_or(|p| p.name.name != "self") { Some(("no actúa sobre un valor".into(), "deja ese método en otro trait")) }
                    else if let Some(p) = sig.params[1..].iter().find(|p| self.says_self(p.ty, o, tr)) { Some((format!("recibe otro `Self` en `{}`", p.name), "dos valores pueden ser de tipos distintos; deja ese método en otro trait")) }
                    else if self.says_self(sig.ret, o, tr) { Some(("devuelve `Self`".into(), "ese tipo no se sabe aquí; haz que devuelva un `dyn`, o deja ese método en otro trait")) }
                    else { None };
                if let Some((why, help)) = why { return Err(self.diag(m, s, "NX-E1503", format!("`{name}` no puede ir en un `dyn`: su método `{n}` {why}")).help(help)); }
            }
            if let Some(i) = (0..self.traits[tr].assoc.len()).find(|i| !eqs.iter().any(|e| e.0 as usize == *i)) {
                let a = self.traits[tr].assoc[i].0.clone();
                return Err(self.diag(m, s, "NX-E1503", format!("falta decir qué es `{a}`: cada tipo elige el suyo")).help(format!("por ejemplo `dyn {name}<{a}: I64>`")));
            }
            // Lo que el trait pide a sus tipos asociados.
            let (o, base) = (self.traits[tr].owner, self.mk_dyn(bs.to_vec()));
            let full: Vec<_> = std::iter::once(base).chain(args).map(Some).collect();
            for (i, t) in eqs {
                let (a, want) = self.traits[tr].assoc[i as usize].clone();
                for b in want {
                    let b = self.subst_bound(&b, o, &full);
                    if !self.types.has_param(t) && !self.satisfies(t, &b) { return Err(self.diag(m, s, "NX-E1501", format!("`{}` no vale para `{a}`: no cumple lo que `{name}` le pide", self.tname(t)))); }
                }
            }
        }
        Ok(())
    }
    /// ¿Nombra el tipo que implementa el trait? Sus tipos asociados no cuentan: están fijados.
    fn says_self(&self, t: T, o: u32, tr: usize) -> bool {
        let any = |ts: &[T]| ts.iter().any(|x| self.says_self(*x, o, tr));
        match self.types.get(t) {
            Ty::Param(p, i) => *p == o && *i == 0,
            Ty::Assoc { base, tr: x, args, .. } => any(args) || !(*x as usize == tr && matches!(self.types.get(*base), Ty::Param(..))) && self.says_self(*base, o, tr),
            Ty::List(e) => self.says_self(*e, o, tr),
            Ty::Adt(_, a) => any(a),
            Ty::Dyn(b) => b.iter().any(|b| any(&b.types())),
            _ => false,
        }
    }

    // ---- Qué lleva dentro ----

    /// El número de `t` entre los tipos que se convierten a `d`.
    pub fn variant(&mut self, d: T, t: T, at: Loc) -> u32 {
        let t = self.erased(t);
        if let Some(i) = self.dyns.variants.get(&d).and_then(|v| v.iter().position(|x| x.ty == Some(t))) { return i as u32; }
        let key = self.key(t);
        if !self.dyns.variants.contains_key(&d) {
            let old = self.dyns.order.get(&self.key(d)).cloned().unwrap_or_default();
            self.dyns.variants.insert(d, old.into_iter().map(|key| Variant { ty: None, key, at }).collect());
        }
        let v = self.dyns.variants.get_mut(&d).unwrap();
        match v.iter().position(|x| x.ty.is_none() && x.key == key) {
            Some(i) => { v[i].ty = Some(t); v[i].at = at; i as u32 }
            None => { v.push(Variant { ty: Some(t), key, at }); v.len() as u32 - 1 }
        }
    }
    pub fn variants(&self, d: T) -> Vec<T> { self.dyns.variants.get(&d).map_or(vec![], |v| v.iter().map(|x| x.ty.unwrap_or(UNIT)).collect()) }
    /// Los `dyn` del programa, con sus tipos por orden.
    pub fn dyn_order(&self) -> Vec<(T, String, Vec<String>)> { self.dyns.variants.iter().map(|(d, v)| (*d, self.key(*d), v.iter().map(|x| x.key.clone()).collect())).collect() }
    /// Un nombre que no comparten dos tipos.
    fn key(&self, t: T) -> String {
        let many = |ts: &[T]| ts.iter().map(|x| self.key(*x)).collect::<Vec<_>>().join(",");
        match self.types.get(t) {
            Ty::List(e) => format!("[{}]", self.key(*e)),
            Ty::Adt(a, x) => format!("{}#{}<{}>", self.adts[*a].decl.name.name, self.adts[*a].module, many(x)),
            Ty::Closure(i) => {
                let c = &self.closures[*i];
                let at = self.funcs.get(c.func as usize).and_then(Option::as_ref).and_then(|f| f.locs.first()).copied().unwrap_or_default();
                format!("fn@{}:{}({})", at.file, at.start, many(&c.caps.iter().map(|c| c.2).collect::<Vec<_>>()))
            }
            Ty::Gen(f, _) => match self.instances.iter().find(|x| x.1 == f) { Some(((f, x), _)) => format!("gen {f}<{}>", many(x)), None => "gen".into() },
            Ty::Dyn(bs) => format!("{}({})", self.dyn_name(bs), bs.iter().map(|b| format!("{}{}", if let RBound::Trait(t, ..) = b { *t } else { 0 }, many(&b.types()))).collect::<Vec<_>>().join(";")),
            _ => self.tname(t),
        }
    }

    /// Un tipo que lleva dentro un `dyn` sin una lista por medio no puede convertirse a él.
    pub fn check_dyn_size(&mut self) {
        fn inside(c: &mut Checker, t: T) -> Vec<T> {
            match c.types.get(t).clone() {
                Ty::Dyn(_) => c.variants(t),
                Ty::Adt(a, _) if c.special.has(a) => vec![],
                Ty::Adt(a, args) => (0..c.adts[a].parts.len()).flat_map(|v| c.parts(a, &args, v)).collect(),
                Ty::Closure(i) => c.closures[i].caps.iter().filter(|x| x.1 == CapMode::Own).map(|x| x.2).collect(),
                _ => vec![],
            }
        }
        // Todo lo que se convirtió sigue escrito en la sesión: aquí no debería faltar nada.
        if let Some(v) = self.dyns.variants.values().flatten().find(|v| v.ty.is_none()) {
            self.errors.push(*crate::diag::Diag::new(v.at.file, v.at.start, v.at.end, "NX-E0006", "la sesión guarda un `dyn` de un tipo que ya no está").help("empieza otra sesión"));
            return;
        }
        let mut all: Vec<(T, T, Loc)> = self.dyns.variants.iter().flat_map(|(d, v)| v.iter().filter_map(|x| Some((*d, x.ty?, x.at)))).collect();
        all.sort_by_key(|x| (x.2.file, x.2.start, x.0, x.1));
        for (d, v, at) in all {
            let (mut seen, mut work) = (HashSet::from([v]), vec![v]);
            while let Some(t) = work.pop() {
                if t == d {
                    let (n, d) = (self.tname(v), self.tname(d));
                    self.errors.push(*crate::diag::Diag::new(at.file, at.start, at.end, "NX-E1323", format!("`{n}` lleva dentro un `{d}`, y aquí pasa a ser uno: tendría tamaño infinito")).help(format!("guarda esa parte en una lista: `List<{d}>`")));
                    break;
                }
                for x in inside(self, t) { if seen.insert(x) { work.push(x); } }
            }
            if !self.errors.is_empty() { return; }
        }
    }

    // ---- Funciones que miran qué hay ----

    /// La función que hace `what` con un `t`.
    pub fn dispatch(&mut self, t: T, what: What) -> F {
        if let Some(d) = self.dyns.made.iter().find(|d| d.ty == t && d.what == what) { return d.func; }
        let func = self.funcs.len() as F;
        self.funcs.push(None);
        self.hooks.done(func);
        let n = self.tname(t);
        let (bits, why) = match &what {
            What::Method(tr, _, m) => {
                let f = self.traits[*tr].methods[m];
                // Llamar a uno `async` solo lo prepara.
                if self.fns[f].decl.is_async { (ALLOC, format!("prepara el trabajo de `{}.{m}`", self.traits[*tr].name)) } else { (ALL & !mask(self.fns[f].decl.with.as_ref()), format!("llama a `{}.{m}`, y ese trait no lo promete: escríbelo en su firma con `with`", self.traits[*tr].name)) }
            }
            What::Work(tr, m) => (ALL & !mask(self.fns[self.traits[*tr].methods[m]].decl.with.as_ref()), format!("espera a `{}.{m}`, y ese trait no lo promete: escríbelo en su firma con `with`", self.traits[*tr].name)),
            What::Call => (ALL & !self.call_mask(t).unwrap_or(0), format!("llama a la función de un `{n}`, que no lo promete: pídelo en su cota con `with {{ call(…) }}`")),
            What::Hook(Hook::Close) => (if self.copyable(t) { 0 } else { (ALLOC | IO | BLOCK) & !self.call_rest(t).drop }, format!("cierra un `{n}`, y no se sabe qué hace al cerrarse: añade `Copy` a sus cotas, o recíbelo con `view`")),
            What::Hook(Hook::Copy) => (ALLOC & !self.call_rest(t).copy, format!("copia un `{n}`, que puede reservar memoria")),
            What::Hook(_) => (ALLOC | IO | BLOCK, format!("muestra un `{n}` con el código de su tipo")),
        };
        self.dyns.made.push(Dispatch { func, ty: t, what, seen: None, bits, why });
        func
    }
    /// Hace, o rehace, las que no conocen todos los tipos. ¿Hubo alguna?
    pub fn build_dispatch(&mut self) -> bool {
        let (mut k, mut any) = (0, false);
        while k < self.dyns.made.len() {
            let (t, what, f) = (self.dyns.made[k].ty, self.dyns.made[k].what.clone(), self.dyns.made[k].func);
            let vs = self.variants(t);
            if self.dyns.made[k].seen != Some(vs.len()) {
                self.dyns.made[k].seen = Some(vs.len());
                any = true;
                let n = self.tname(t);
                let (b, name) = match what {
                    What::Method(tr, a, m) => (self.make_method(t, &vs, tr, &a, &m), format!("{n}.{m}")),
                    What::Work(_, m) => { let mut b = Build::new(0, UNIT, UNIT); b.ret(Opnd::Const(Const::Unit)); (b, format!("el trabajo de {n}.{m}")) }
                    What::Call => (self.make_call(t, &vs), format!("la función de {n}")),
                    What::Hook(Hook::Close) => (self.make_close(t), format!("Close<{n}>")),
                    What::Hook(Hook::Copy) => (self.make_copy(t), format!("Copy<{n}>")),
                    What::Hook(_) => (self.make_show(t, &vs), format!("Format<{n}>")),
                };
                self.funcs[f as usize] = Some(b.finish(name));
            }
            k += 1;
        }
        any
    }
    /// Un caso por cada tipo; `body` acaba con `Ret`.
    fn each_variant(&mut self, b: &mut Build, vs: &[T], mut body: impl FnMut(&mut Self, &mut Build, Place, T)) {
        let me = Place::local(0);
        if vs.is_empty() { b.emit(Inst::Fault(Opnd::Const(Const::Str("nadie crea un valor de este `dyn`".into())))); return; }
        let (tag, c) = (b.local(I64), b.local(BOOL));
        b.emit(Inst::Tag(tag, me.clone()));
        for (v, t) in vs.iter().enumerate() {
            let next = if v + 1 < vs.len() { b.emit(Inst::Bin(c, Bin::Eq, num(tag), Opnd::Const(Const::Int(v as i128)), I64)); Some(b.unless(c)) } else { None };
            body(self, b, part(&me, Proj::Payload(v as u32, 0)), *t);
            if let Some(n) = next { b.land(n); }
        }
    }
    fn make_method(&mut self, t: T, vs: &[T], tr: usize, targs: &[T], n: &str) -> Build {
        let f = self.traits[tr].methods[n];
        let (sig, o) = (self.fns[f].sig.clone(), self.fns[f].owner);
        let full: Vec<_> = std::iter::once(t).chain(targs.iter().copied()).map(Some).collect();
        let ps: Vec<(Mode, T)> = sig.params.iter().map(|p| (p.mode, self.subst(p.ty, o, &full).unwrap())).collect();
        let ret = self.subst(sig.ret, o, &full).unwrap();
        let is_async = self.fns[f].decl.is_async;
        let ret = if is_async { self.types.add(Ty::Future(ret, false, None)) } else { ret };
        let (mut b, rest) = self.header(&ps, ret);
        let mode = ps[0].0;
        self.each_variant(&mut b, vs, |s, b, p, v| {
            let l = b.local(ret);
            if matches!(s.types.get(v), Ty::Gen(..)) { b.emit(Inst::Next(l, p)); b.ret(num(l)); return; }
            let nested = s.is_dyn(v) && s.dyn_gives(v, tr, targs);
            let g = if nested { s.dispatch(v, What::Method(tr, targs.to_vec(), n.to_owned())) } else {
                let (g, sol) = s.trait_fn(v, tr, targs, n).unwrap();
                s.instance(g, sol.into_iter().map(Option::unwrap).collect())
            };
            let me = if crate::lower::by_ref(&s.types, mode, v) { Arg::Ref(p) } else { let x = b.local(v); b.emit(if s.types.scalar(v) { Inst::Copy(x, p) } else { Inst::Take(x, p) }); Arg::Val(num(x)) };
            let args = std::iter::once(me).chain(rest.iter().cloned()).collect();
            b.emit(if is_async && !nested { Inst::MakeFuture(l, g, args, None) } else { Inst::Call(l, g, args) });
            b.ret(num(l));
        });
        b
    }
    fn make_call(&mut self, t: T, vs: &[T]) -> Build {
        let (ps, ret, calls) = self.callable(t).unwrap();
        let ps: Vec<_> = std::iter::once((Mode::View, t)).chain(ps).collect();
        let (mut b, rest) = self.header(&ps, ret);
        self.each_variant(&mut b, vs, |s, b, p, v| {
            let l = b.local(ret);
            let g = match *s.types.get(v) { Ty::Closure(i) => s.closures[i].func, _ => s.dispatch(v, What::Call) };
            b.emit(Inst::Call(l, g, std::iter::once(Arg::Ref(p.clone())).chain(rest.iter().cloned()).collect()));
            // La que se consume al llamarla ya no tiene nada; las demás se sueltan aquí.
            if calls == Calls::Once && s.callable(v).unwrap().2 != Calls::Once { s.close_piece(b, p, v); }
            b.ret(num(l));
        });
        b
    }
    fn make_show(&mut self, t: T, vs: &[T]) -> Build {
        let mut b = Build::new(1, t, STRING);
        self.each_variant(&mut b, vs, |s, b, p, v| { let l = b.local(STRING); s.format_piece(b, l, p, v); b.ret(num(l)); });
        b
    }
    /// Los parámetros, y cómo se pasan los que van detrás del primero.
    fn header(&mut self, ps: &[(Mode, T)], ret: T) -> (Build, Vec<Arg>) {
        let mut b = Build::new(0, UNIT, ret);
        let mut out = vec![];
        for (i, (m, t)) in ps.iter().enumerate() {
            let r = crate::lower::by_ref(&self.types, *m, *t);
            b.param(*t, r);
            out.push(if r { Arg::Ref(Place::local(i as L)) } else { Arg::Val(num(i as L)) });
        }
        out.remove(0);
        (b, out)
    }
    /// ¿Lo da el propio `dyn`, y no un `impl` para cualquier tipo?
    pub fn dyn_gives(&self, t: T, tr: usize, targs: &[T]) -> bool {
        matches!(self.types.get(t), Ty::Dyn(bs) if bs.iter().any(|b| matches!(b, RBound::Trait(x, a, _) if *x == tr && a == targs)))
    }
    /// Lo que puede hacer `f`, si es una de estas, y cómo se dice.
    pub fn dispatched(&self, f: F) -> Option<(u8, &str)> { self.dyns.made.iter().find(|d| d.func == f).map(|d| (d.bits, d.why.as_str())) }
}
