//! Lo que un tipo decide por sí mismo: cómo se cierra, se compara, se ordena, se resume y se
//! muestra. Donde un valor lleva dentro un tipo así, la operación del lenguaje se cambia por
//! una llamada a una función hecha aquí, en IR: ni el intérprete ni el C saben nada de esto,
//! y los efectos se ven como los de cualquier otra llamada.
use crate::ast::AdtBody;
use crate::check::*;
use crate::dynamic::What;
use crate::ir::*;
use crate::own::{At, Node, Promise};
use crate::types::*;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hook { Close, Eq, Cmp, Hash, Format, Print, Copy, /** Un `Shared` compartido pasa a ser una copia propia. */ Unique, /** Añadir copias de lo que mira una vista. */ Extend }

#[derive(Default)]
pub struct Hooks {
    made: HashMap<(Hook, T), Option<F>>,
    /// Funciones hechas aquí: ya están como deben.
    done: HashSet<F>,
}

/// Función en construcción.
pub struct Build { locals: Vec<Local>, code: Vec<Inst>, params: u32, ret: T }
impl Build {
    pub fn new(params: u32, t: T, ret: T) -> Self {
        Self { locals: (0..params).map(|_| Local { ty: t, is_ref: true, name: None }).collect(), code: vec![], params, ret }
    }
    /// Otro parámetro, antes que ningún local.
    pub fn param(&mut self, ty: T, is_ref: bool) { self.locals.push(Local { ty, is_ref, name: None }); self.params += 1; }
    pub fn local(&mut self, ty: T) -> L { self.locals.push(Local { ty, is_ref: false, name: None }); self.locals.len() as L - 1 }
    pub fn emit(&mut self, i: Inst) -> usize { self.code.push(i); self.code.len() - 1 }
    fn here(&self) -> u32 { self.code.len() as u32 }
    /// Salta si `o` es falso; devuelve dónde ajustar el destino.
    pub fn unless(&mut self, o: L) -> usize { let h = self.here() + 1; self.emit(Inst::Br(Opnd::Local(o), h, u32::MAX)) }
    pub fn land(&mut self, at: usize) {
        let h = self.here();
        match &mut self.code[at] { Inst::Br(_, _, n) => *n = h, Inst::Jump(t) => *t = h, _ => unreachable!() }
    }
    pub fn ret(&mut self, o: Opnd) { self.emit(Inst::Ret(o)); }
    fn int(&mut self, v: i128) -> L { let l = self.local(I64); self.emit(Inst::Const(l, Const::Int(v))); l }
    fn text(&mut self, s: &str) -> Place { let l = self.local(STRING); self.emit(Inst::Const(l, Const::Str(s.into()))); Place::local(l) }
    pub fn finish(self, name: String) -> Func {
        Func { name, params: self.params, ret: self.ret, locs: vec![Loc::default(); self.code.len()], locals: self.locals, code: self.code, generator: None, task: None }
    }
}
pub fn part(p: &Place, x: Proj) -> Place { let mut p = p.clone(); p.proj.push(x); p }
pub fn num(l: L) -> Opnd { Opnd::Local(l) }
fn konst(v: i128) -> Opnd { Opnd::Const(Const::Int(v)) }

impl Hooks { pub fn done(&mut self, f: F) { self.done.insert(f); } }

impl Checker {
    /// Cambia en `f` las operaciones que un tipo decide por su cuenta.
    pub fn apply_hooks(&mut self, f: usize) {
        if self.hooks.done.contains(&(f as F)) { return; }
        let Some(func) = &mut self.funcs[f] else { return };
        // El resto de la función sigue a la vista: un generador recursivo se contiene a sí mismo.
        let (mut code, mut locals) = (std::mem::take(&mut func.code), func.locals.clone());
        for inst in &mut code {
            let (h, l, args) = match &*inst {
                Inst::Drop(p) => (Hook::Close, None, vec![p.clone()]),
                Inst::Copy(l, p) => (Hook::Copy, Some(*l), vec![p.clone()]),
                Inst::Unique(p) => (Hook::Unique, None, vec![p.clone()]),
                Inst::Eq(l, p, q) => (Hook::Eq, Some(*l), vec![p.clone(), q.clone()]),
                Inst::Cmp(l, p, q) => (Hook::Cmp, Some(*l), vec![p.clone(), q.clone()]),
                Inst::Hash(l, p) => (Hook::Hash, Some(*l), vec![p.clone()]),
                Inst::Format(l, p) => (Hook::Format, Some(*l), vec![p.clone()]),
                Inst::Print(p) => (Hook::Print, None, vec![p.clone()]),
                Inst::Extend(p, q) => {
                    let (t, part, q) = (self.place_ty(&locals, p), self.place_ty(&locals, q), q.clone());
                    let e = self.items(part).expect("elementos");
                    let Some(g) = self.extend_with(t, part, e) else { continue };
                    let p = p.clone();
                    locals.push(Local { ty: UNIT, is_ref: false, name: None });
                    // La vista está en un local suyo: es un argumento más.
                    debug_assert!(q.proj.is_empty());
                    *inst = Inst::Call(locals.len() as L - 1, g, vec![Arg::Ref(p), Arg::Val(num(q.base))]);
                    continue;
                }
                _ => continue,
            };
            let t = self.place_ty(&locals, &args[0]);
            let Some(g) = self.hook(h, t) else { continue };
            if h == Hook::Copy && g as usize == f && args[0] == Place::local(0) { self.copies_itself(t); }
            let l = l.unwrap_or_else(|| { locals.push(Local { ty: UNIT, is_ref: false, name: None }); locals.len() as L - 1 });
            *inst = Inst::Call(l, g, args.into_iter().map(Arg::Ref).collect());
        }
        let func = self.funcs[f].as_mut().unwrap();
        (func.code, func.locals) = (code, locals);
    }
    /// La función que cierra un `t`, si su tipo la escribió.
    pub fn closer(&mut self, t: T) -> Option<Node> {
        if let Ty::Adt(a, _) = self.types.get(t) && let Some(x) = self.adts[*a].storage { return Some(Node::Fn(x.drop)); }
        match self.conforms(t, self.lang.resource, &[]) { Some(Conf::Impl(i, _)) => self.methods[i].fns.get("Close").map(|f| Node::Fn(*f)), _ => None }
    }

    pub fn place_ty(&mut self, locals: &[Local], p: &Place) -> T {
        p.proj.iter().fold(locals[p.base as usize].ty, |t, x| self.inside_ty(t, x))
    }
    /// El tipo de una parte de un `t`.
    pub fn inside_ty(&mut self, t: T, x: &Proj) -> T {
        match (x, self.types.get(t).clone()) {
            (Proj::Index(_) | Proj::At(_), _) if let Some(e) = self.items(t) => e,
            (Proj::Index(_) | Proj::At(_), Ty::Adt(a, args)) if Some(a) == self.special.raw => args[0],
            (Proj::Field(i), Ty::Adt(a, args)) => self.parts(a, &args, 0)[*i as usize],
            (Proj::Payload(v, _), Ty::Dyn(_)) => self.variants(t)[*v as usize],
            (Proj::Payload(v, i), Ty::Adt(a, args)) => self.parts(a, &args, *v as usize)[*i as usize],
            (Proj::Field(i), Ty::Closure(c)) => self.closures[c].caps[*i as usize].2,
            (Proj::Field(0), Ty::Held(t)) => t,
            (Proj::Field(i), Ty::Gen(f, _)) => self.funcs[f as usize].as_ref().map_or(UNIT, |f| f.locals[*i as usize].ty),
            (x, t) => unreachable!("proyección {x:?} de {t:?}"),
        }
    }

    /// El trait que manda en `h` para `t`, si el tipo lo escribió a mano.
    fn direct(&mut self, h: Hook, t: T) -> Option<F> {
        let Ty::Adt(a, _) = *self.types.get(t) else { return None };
        let (tr, cap) = match h {
            Hook::Copy => return self.storage_hook(t, true),
            Hook::Unique | Hook::Extend => return None,
            Hook::Close if self.adts[a].storage.is_some() => return self.storage_hook(t, false),
            Hook::Close => (self.lang.resource, None),
            Hook::Eq => (self.cap_trait(Cap::PartialEq), Some(Cap::PartialEq)),
            Hook::Cmp => (self.cap_trait(Cap::Order), Some(Cap::Order)),
            Hook::Hash => (self.cap_trait(Cap::Hash), Some(Cap::Hash)),
            Hook::Format | Hook::Print => (self.cap_trait(Cap::Format), Some(Cap::Format)),
        };
        if cap.is_some_and(|c| self.adts[a].derives.contains(&c)) { return None; }
        let Some(Conf::Impl(..)) = self.conforms(t, tr, &[]) else { return None };
        let n = self.traits[tr].methods.keys().next().unwrap().clone();
        let (f, sol) = self.trait_fn(t, tr, &[], &n)?;
        Some(self.instance(f, sol.into_iter().map(Option::unwrap).collect()))
    }
    pub fn closes(&mut self, t: T) -> bool {
        let r = self.lang.resource;
        if matches!(self.types.get(t), Ty::Adt(a, _) if self.adts[*a].storage.is_some()) { return true; }
        matches!(self.types.get(t), Ty::Adt(..)) && matches!(self.conforms(t, r, &[]), Some(Conf::Impl(..)))
    }

    fn is_group(&self, t: T) -> bool { matches!(self.types.get(t), Ty::Adt(a, _) if Some(*a) == self.special.group) }
    /// Hace para cada función `async` lo que suelta su marco si se deja a medias. Dice si faltaba alguna.
    pub fn make_closers(&mut self) -> bool {
        let mut new = false;
        for f in 0..self.funcs.len() {
            if !self.funcs[f].as_ref().is_some_and(|x| x.task.is_some_and(|t| t.closer.is_none())) { continue; }
            new = true;
            let t = self.types.add(Ty::Gen(f as F, UNIT));
            let name = format!("{}.soltar", self.funcs[f].as_ref().unwrap().name);
            let b = self.make_close(t);
            let id = self.funcs.len() as F;
            self.hooks.done.insert(id);
            self.funcs.push(Some(b.finish(name)));
            for (w, m) in self.late.remove(&(f as F)).unwrap_or_default() { self.promises.push(Promise { who: Node::Made(id), mask: crate::own::mask(Some(&w)), at: At::With(m, w) }); }
            self.funcs[f].as_mut().unwrap().task.as_mut().unwrap().closer = Some(id);
        }
        new
    }

    /// Una entrada que pasa a texto el error de `Main` y lo cierra: así se muestra como su tipo diga.
    pub fn wrap_main(&mut self, main: F) -> Option<F> {
        let ret = self.funcs[main as usize].as_ref()?.ret;
        let Ty::Adt(_, args) = self.types.get(ret).clone() else { return None };
        if args[1] == I64 || args[1] == STRING { return None; }
        let out = self.types.add(Ty::Adt(self.result, vec![UNIT, STRING]));
        let mut b = Build::new(0, UNIT, out);
        let (r, tag, c, s, o) = (b.local(ret), b.local(I64), b.local(BOOL), b.local(STRING), b.local(out));
        b.emit(Inst::Call(r, main, vec![]));
        b.emit(Inst::Tag(tag, Place::local(r)));
        b.emit(Inst::Bin(c, Bin::Eq, num(tag), konst(1), I64));
        let fine = b.unless(c);
        b.emit(Inst::Format(s, part(&Place::local(r), Proj::Payload(1, 0))));
        b.emit(Inst::Drop(Place::local(r)));
        b.emit(Inst::MakeEnum(o, 1, vec![num(s)]));
        b.ret(num(o));
        b.land(fine);
        b.emit(Inst::MakeEnum(o, 0, vec![Opnd::Const(Const::Unit)]));
        b.ret(num(o));
        self.funcs.push(Some(b.finish("Main.texto".into())));
        Some(self.funcs.len() as F - 1)
    }

    /// Función que recibe un valor de tipo `t`, lo suelta y da su texto.
    pub fn text_of(&mut self, t: T) -> F {
        let mut b = Build::new(1, t, STRING);
        b.locals[0].is_ref = false;
        let s = b.local(STRING);
        b.emit(Inst::Format(s, Place::local(0)));
        b.emit(Inst::Drop(Place::local(0)));
        b.ret(num(s));
        self.funcs.push(Some(b.finish("Error.texto".into())));
        self.funcs.len() as F - 1
    }

    /// Las partes de un valor que `h` recorre: por variante, con su lugar.
    fn pieces(&mut self, h: Hook, t: T) -> Vec<Vec<(Proj, T)>> {
        match self.types.get(t).clone() {
            Ty::Adt(a, args) => (0..self.adts[a].parts.len()).map(|v| {
                let e = self.adts[a].is_enum();
                self.parts(a, &args, v).into_iter().enumerate().map(|(i, t)| (if e { Proj::Payload(v as u32, i as u32) } else { Proj::Field(i as u32) }, t)).collect()
            }).collect(),
            // Solo se cierra o se muestra, y eso lo hace `dynamic.rs`.
            Ty::Dyn(_) => self.variants(t).into_iter().enumerate().map(|(v, x)| vec![(Proj::Payload(v as u32, 0), x)]).collect(),
            Ty::Closure(c) if matches!(h, Hook::Close | Hook::Copy) => vec![self.closures[c].caps.iter().enumerate().filter(|(_, c)| c.1 == CapMode::Own).map(|(i, c)| (Proj::Field(i as u32), c.2)).collect()],
            Ty::Gen(f, _) if h == Hook::Close => vec![self.funcs.get(f as usize).and_then(Option::as_ref).map_or(vec![], |f| f.locals.iter().enumerate().filter(|(_, l)| !l.is_ref).map(|(i, l)| (Proj::Field(i as u32), l.ty)).collect())],
            _ => vec![],
        }
    }
    fn custom(&mut self, h: Hook, t: T, seen: &mut HashSet<T>) -> bool {
        // Solo un `@storage` se copia a su manera.
        if h == Hook::Copy && (!self.adts.iter().any(|a| a.storage.is_some()) || self.types.scalar(t) || matches!(self.types.get(t), Ty::Adt(a, _) if [self.special.shared, self.special.common].contains(&Some(*a)))) { return false; }
        if h == Hook::Unique { let e = self.inside_ty(t, &Proj::Field(0)); return self.custom(Hook::Copy, e, seen); }
        if self.is_dyn(t) { return matches!(h, Hook::Close | Hook::Format | Hook::Print) || h == Hook::Copy && self.copyable(t); }
        // Lo que lleve dentro lo suelta quien lo hizo: `Drop` sabe encontrarlo.
        if let Ty::Future(..) = self.types.get(t) { return h == Hook::Close; }
        if !seen.insert(t) { return false; }
        if h == Hook::Close && self.is_slice(t) { return false; }
        if self.direct(h, t).is_some() { return true; }
        if let Some(e) = self.items(t) { return self.custom(h, e, seen); }
        self.pieces(h, t).into_iter().flatten().any(|p| self.custom(h, p.1, seen))
    }

    /// La función que hace `h` sobre `t`, o `None` si basta con la del lenguaje.
    pub fn hook(&mut self, h: Hook, t: T) -> Option<F> {
        if self.is_dyn(t) && h == Hook::Copy && !self.custom(h, t, &mut HashSet::new()) { return None; }
        if self.is_dyn(t) && h != Hook::Print { return Some(self.dispatch(t, What::Hook(h))); }
        if let Ty::Future(..) = self.types.get(t) { return None; }
        if let Some(f) = self.hooks.made.get(&(h, t)) { return *f; }
        if !self.custom(h, t, &mut HashSet::new()) { self.hooks.made.insert((h, t), None); return None; }
        if !matches!(h, Hook::Close | Hook::Print) && let Some(f) = self.direct(h, t) { self.hooks.made.insert((h, t), Some(f)); return Some(f); }
        let id = self.funcs.len() as F;
        self.funcs.push(None);
        self.hooks.made.insert((h, t), Some(id));
        self.hooks.done.insert(id);
        let b = match h {
            Hook::Close => self.make_close(t),
            Hook::Eq => self.make_eq(t),
            Hook::Cmp => self.make_cmp(t),
            Hook::Hash => self.make_hash(t),
            Hook::Format => self.make_format(t),
            Hook::Copy => self.make_copy(t),
            Hook::Unique => self.make_unique(t),
            Hook::Extend => unreachable!("la hace `extend_with`"),
            Hook::Print => {
                let mut b = Build::new(1, t, UNIT);
                let s = b.local(STRING);
                self.format_piece(&mut b, s, Place::local(0), t);
                b.emit(Inst::Print(Place::local(s)));
                b.emit(Inst::Drop(Place::local(s)));
                b.ret(Opnd::Const(Const::Unit));
                b
            }
        };
        let name = format!("{h:?}<{}>", self.tname(t));
        self.funcs[id as usize] = Some(b.finish(name));
        Some(id)
    }

    pub fn close_piece(&mut self, b: &mut Build, p: Place, t: T) {
        match self.hook(Hook::Close, t) {
            Some(f) => { let u = b.local(UNIT); b.emit(Inst::Call(u, f, vec![Arg::Ref(p)])); }
            None => if !self.types.scalar(t) { b.emit(Inst::Drop(p)); },
        }
    }
    /// Recorre una lista de `from` hacia el final; `body` recibe el índice.
    fn each(&mut self, b: &mut Build, n: L, body: impl FnOnce(&mut Self, &mut Build, L)) {
        let i = b.int(0);
        let c = b.local(BOOL);
        let top = b.here();
        b.emit(Inst::Bin(c, Bin::Lt, num(i), num(n), I64));
        let out = b.unless(c);
        body(self, b, i);
        b.emit(Inst::Bin(i, Bin::Add, num(i), konst(1), I64));
        b.emit(Inst::Jump(top));
        b.land(out);
    }

    /// `Extend` cuando copiar un elemento es llamar a una función: uno a uno.
    fn extend_with(&mut self, t: T, part_ty: T, e: T) -> Option<F> {
        self.hook(Hook::Copy, e)?;
        if let Some(f) = self.hooks.made.get(&(Hook::Extend, t)) { return *f; }
        let id = self.funcs.len() as F;
        self.funcs.push(None);
        self.hooks.made.insert((Hook::Extend, t), Some(id));
        self.hooks.done.insert(id);
        let mut b = Build::new(1, t, UNIT);
        b.param(part_ty, false);
        let n = b.local(I64);
        b.emit(Inst::Len(n, Place::local(1)));
        self.each(&mut b, n, |s, b, i| {
            let x = s.copy_piece(b, part(&Place::local(1), Proj::Index(num(i))), e);
            b.emit(Inst::Push(Place::local(0), num(x)));
        });
        b.ret(Opnd::Const(Const::Unit));
        let name = format!("Extend<{}>", self.tname(t));
        self.funcs[id as usize] = Some(b.finish(name));
        Some(id)
    }
    /// Copia en `to` lo que hay en `p`.
    fn copy_piece(&mut self, b: &mut Build, p: Place, t: T) -> L {
        let to = b.local(t);
        b.emit(match self.hook(Hook::Copy, t) { Some(f) => Inst::Call(to, f, vec![Arg::Ref(p)]), None => Inst::Copy(to, p) });
        to
    }
    /// Un valor nuevo con una copia de cada parte.
    pub fn make_copy(&mut self, t: T) -> Build {
        let mut b = Build::new(1, t, t);
        let (me, out) = (Place::local(0), b.local(t));
        if let Some(e) = self.items(t) {
            let list = matches!(self.types.get(t), Ty::List(_));
            b.emit(if list { Inst::MakeList(out, vec![]) } else { Inst::MakeStruct(out, vec![]) });
            let n = b.local(I64);
            b.emit(Inst::Len(n, me.clone()));
            self.each(&mut b, n, |s, b, i| {
                let x = s.copy_piece(b, part(&me, Proj::Index(num(i))), e);
                b.emit(if list { Inst::Push(Place::local(out), num(x)) } else { Inst::Store(part(&Place::local(out), Proj::Index(num(i))), num(x)) });
            });
        } else {
            let several = self.is_dyn(t) || matches!(self.types.get(t), Ty::Adt(a, _) if self.adts[*a].is_enum());
            if several && self.pieces(Hook::Copy, t).is_empty() { b.emit(Inst::Fault(Opnd::Const(Const::Str("nadie crea un valor de este `dyn`".into())))); return b; }
            let closure = matches!(self.types.get(t), Ty::Closure(_));
            self.by_variant(&mut b, t, Hook::Copy, |s, b, v, ps| {
                let xs: Vec<Opnd> = ps.into_iter().map(|(x, t)| num(s.copy_piece(b, part(&Place::local(0), x), t))).collect();
                b.emit(if several { Inst::MakeEnum(out, v as u32, xs) } else if closure { Inst::MakeClosure(out, xs.into_iter().map(Arg::Val).collect()) } else { Inst::MakeStruct(out, xs) });
            });
        }
        b.ret(num(out));
        b
    }
    fn make_unique(&mut self, t: T) -> Build {
        let mut b = Build::new(1, t, UNIT);
        let (me, c) = (Place::local(0), b.local(BOOL));
        b.emit(Inst::Alone(c, me.clone()));
        b.emit(Inst::Un(c, Un::Not, num(c), BOOL));
        let alone = b.unless(c);
        let inner = part(&me, Proj::Field(0));
        let e = self.inside_ty(t, &Proj::Field(0));
        let (x, new) = (self.copy_piece(&mut b, inner, e), b.local(t));
        b.emit(Inst::MakeStruct(new, vec![num(x)]));
        self.close_piece(&mut b, me.clone(), t);
        b.emit(Inst::Store(me, num(new)));
        b.land(alone);
        b.ret(Opnd::Const(Const::Unit));
        b
    }

    pub fn make_close(&mut self, t: T) -> Build {
        let mut b = Build::new(1, t, UNIT);
        let me = Place::local(0);
        let c = b.local(BOOL);
        b.emit(Inst::Live(c, me.clone()));
        let dead = b.unless(c);
        // Lo que tienen varios lo cierra el último.
        if let Ty::Adt(a, _) = self.types.get(t) && [self.special.common, self.special.shared].contains(&Some(*a)) { b.emit(Inst::Last(c, me.clone())); let more = b.unless(c); let e = self.inside_ty(t, &Proj::Field(0)); self.close_piece(&mut b, part(&me, Proj::Field(0)), e); b.emit(Inst::Drop(me)); b.land(more); b.land(dead); b.ret(Opnd::Const(Const::Unit)); return b; }
        if let Some(f) = self.direct(Hook::Close, t) { let u = b.local(UNIT); b.emit(Inst::Call(u, f, vec![Arg::Ref(me.clone())])); }
        // Una lista de región cierra sus elementos, y su memoria se queda en la región.
        let list = match self.types.get(t) { _ if let Some(e) = self.items(t) => Some((e, me.clone())), Ty::Adt(a, x) if Some(*a) == self.special.regional => Some((x[0], part(&me, Proj::Field(0)))), _ => None };
        if let Some((e, items)) = list {
            let n = b.local(I64);
            b.emit(Inst::Len(n, items.clone()));
            let top = b.here();
            b.emit(Inst::Bin(c, Bin::Gt, num(n), konst(0), I64));
            let out = b.unless(c);
            b.emit(Inst::Bin(n, Bin::Sub, num(n), konst(1), I64));
            self.close_piece(&mut b, part(&items, Proj::Index(num(n))), e);
            b.emit(Inst::Jump(top));
            b.land(out);
        } else if let Some(e) = self.raw_of(t) {
            // Un bloque cierra lo que tenga, del último sitio al primero.
            let n = b.local(I64);
            b.emit(Inst::Raw(n, RawOp::Capacity, Some(me.clone()), vec![]));
            let top = b.here();
            b.emit(Inst::Bin(c, Bin::Gt, num(n), konst(0), I64));
            let out = b.unless(c);
            b.emit(Inst::Bin(n, Bin::Sub, num(n), konst(1), I64));
            b.emit(Inst::Raw(c, RawOp::IsLive, Some(me.clone()), vec![num(n)]));
            let none = b.unless(c);
            self.close_piece(&mut b, part(&me, Proj::At(num(n))), e);
            b.land(none);
            b.emit(Inst::Jump(top));
            b.land(out);
        } else { self.by_variant(&mut b, t, Hook::Close, |s, b, _, ps| {
            // En el marco de una función `async`, primero las tareas: usan lo demás.
            let (tasks, rest): (Vec<_>, Vec<_>) = ps.into_iter().partition(|p| s.is_group(p.1));
            for (x, t) in tasks.into_iter().rev().chain(rest.into_iter().rev()) { s.close_piece(b, part(&Place::local(0), x), t); }
        }); }
        b.emit(Inst::Drop(me));
        b.land(dead);
        b.ret(Opnd::Const(Const::Unit));
        b
    }
    /// Ejecuta `body` para la variante que tenga el primer parámetro (o para el struct).
    fn by_variant(&mut self, b: &mut Build, t: T, h: Hook, mut body: impl FnMut(&mut Self, &mut Build, usize, Vec<(Proj, T)>)) {
        let ps = self.pieces(h, t);
        if !matches!(self.types.get(t), Ty::Adt(a, _) if self.adts[*a].is_enum()) && !self.is_dyn(t) { for p in ps { body(self, b, 0, p); } return; }
        let (tag, c) = (b.local(I64), b.local(BOOL));
        b.emit(Inst::Tag(tag, Place::local(0)));
        let mut ends = vec![];
        for (v, p) in ps.into_iter().enumerate() {
            b.emit(Inst::Bin(c, Bin::Eq, num(tag), konst(v as i128), I64));
            let next = b.unless(c);
            body(self, b, v, p);
            ends.push(b.emit(Inst::Jump(0)));
            b.land(next);
        }
        for e in ends { b.land(e); }
    }

    fn piece2(&mut self, b: &mut Build, h: Hook, to: L, p: Place, q: Place, t: T) {
        let i = match self.hook(h, t) { Some(f) => Inst::Call(to, f, vec![Arg::Ref(p), Arg::Ref(q)]), None if h == Hook::Eq => Inst::Eq(to, p, q), None => Inst::Cmp(to, p, q) };
        b.emit(i);
    }
    fn make_eq(&mut self, t: T) -> Build {
        let mut b = Build::new(2, t, BOOL);
        let (x, y) = (Place::local(0), Place::local(1));
        let no = Opnd::Const(Const::Bool(false));
        let r = b.local(BOOL);
        let test = |b: &mut Build, r: L| { let go = b.here() + 2; b.emit(Inst::Br(num(r), go, go - 1)); b.ret(no.clone()); };
        if let Some(e) = self.items(t) {
            let (n, m) = (b.local(I64), b.local(I64));
            b.emit(Inst::Len(n, x.clone()));
            b.emit(Inst::Len(m, y.clone()));
            b.emit(Inst::Bin(r, Bin::Eq, num(n), num(m), I64));
            test(&mut b, r);
            self.each(&mut b, n, |s, b, i| {
                s.piece2(b, Hook::Eq, r, part(&x, Proj::Index(num(i))), part(&y, Proj::Index(num(i))), e);
                test(b, r);
            });
        } else {
            if matches!(self.types.get(t), Ty::Adt(a, _) if self.adts[*a].is_enum()) {
                let (n, m) = (b.local(I64), b.local(I64));
                b.emit(Inst::Tag(n, x.clone()));
                b.emit(Inst::Tag(m, y.clone()));
                b.emit(Inst::Bin(r, Bin::Eq, num(n), num(m), I64));
                test(&mut b, r);
            }
            self.by_variant(&mut b, t, Hook::Eq, |s, b, _, ps| for (p, t) in ps {
                s.piece2(b, Hook::Eq, r, part(&x, p.clone()), part(&y, p), t);
                test(b, r);
            });
        }
        b.ret(Opnd::Const(Const::Bool(true)));
        b
    }
    fn make_cmp(&mut self, t: T) -> Build {
        let mut b = Build::new(2, t, I64);
        let (x, y) = (Place::local(0), Place::local(1));
        let (r, c) = (b.local(I64), b.local(BOOL));
        let test = |b: &mut Build| {
            b.emit(Inst::Bin(c, Bin::Eq, num(r), konst(0), I64));
            let go = b.here() + 2;
            b.emit(Inst::Br(num(c), go, go - 1));
            b.ret(num(r));
        };
        // -1, 0 o 1 según dos enteros.
        let order = |b: &mut Build, n: L, m: L| { b.emit(Inst::Cmp(r, Place::local(n), Place::local(m))); };
        if let Some(e) = self.items(t) {
            let (n, m, least) = (b.local(I64), b.local(I64), b.local(I64));
            b.emit(Inst::Len(n, x.clone()));
            b.emit(Inst::Len(m, y.clone()));
            b.emit(Inst::Copy(least, Place::local(n)));
            b.emit(Inst::Bin(c, Bin::Lt, num(m), num(n), I64));
            let s = b.unless(c);
            b.emit(Inst::Copy(least, Place::local(m)));
            b.land(s);
            self.each(&mut b, least, |s, b, i| {
                s.piece2(b, Hook::Cmp, r, part(&x, Proj::Index(num(i))), part(&y, Proj::Index(num(i))), e);
                test(b);
            });
            order(&mut b, n, m);
            b.ret(num(r));
            return b;
        }
        if matches!(self.types.get(t), Ty::Adt(a, _) if self.adts[*a].is_enum()) {
            let (n, m) = (b.local(I64), b.local(I64));
            b.emit(Inst::Tag(n, x.clone()));
            b.emit(Inst::Tag(m, y.clone()));
            order(&mut b, n, m);
            test(&mut b);
        }
        self.by_variant(&mut b, t, Hook::Cmp, |s, b, _, ps| for (p, t) in ps {
            s.piece2(b, Hook::Cmp, r, part(&x, p.clone()), part(&y, p), t);
            test(b);
        });
        b.ret(konst(0));
        b
    }
    /// El hash de las partes, en una lista, y el hash de esa lista.
    fn make_hash(&mut self, t: T) -> Build {
        let mut b = Build::new(1, t, U64);
        let me = Place::local(0);
        let list = self.list(U64);
        let (l, h) = (b.local(list), b.local(U64));
        b.emit(Inst::MakeList(l, vec![]));
        let add = |s: &mut Self, b: &mut Build, p: Place, t: T| {
            let i = match s.hook(Hook::Hash, t) { Some(f) => Inst::Call(h, f, vec![Arg::Ref(p)]), None => Inst::Hash(h, p) };
            b.emit(i);
            b.emit(Inst::Push(Place::local(l), num(h)));
        };
        if let Some(e) = self.items(t) {
            let n = b.local(I64);
            b.emit(Inst::Len(n, me.clone()));
            self.each(&mut b, n, |s, b, i| add(s, b, part(&me, Proj::Index(num(i))), e));
        } else {
            self.by_variant(&mut b, t, Hook::Hash, |s, b, v, ps| {
                b.emit(Inst::Const(h, Const::Int(v as i128)));
                b.emit(Inst::Push(Place::local(l), num(h)));
                for (p, t) in ps { add(s, b, part(&me, p), t); }
            });
        }
        b.emit(Inst::Hash(h, Place::local(l)));
        b.emit(Inst::Drop(Place::local(l)));
        b.ret(num(h));
        b
    }

    pub fn format_piece(&mut self, b: &mut Build, to: L, p: Place, t: T) {
        let i = match self.hook(Hook::Format, t) { Some(f) => Inst::Call(to, f, vec![Arg::Ref(p)]), None => Inst::Format(to, p) };
        b.emit(i);
    }
    fn make_format(&mut self, t: T) -> Build {
        let mut b = Build::new(1, t, STRING);
        let me = Place::local(0);
        let out = b.local(STRING);
        if let Some(e) = self.items(t) {
            b.emit(Inst::Const(out, Const::Str("[".into())));
            let n = b.local(I64);
            b.emit(Inst::Len(n, me.clone()));
            let sep = b.text(", ");
            let (piece, joined, c) = (b.local(STRING), b.local(STRING), b.local(BOOL));
            let put = |b: &mut Build, x: Place| {
                b.emit(Inst::Concat(joined, vec![Place::local(out), x]));
                b.emit(Inst::Drop(Place::local(out)));
                b.emit(Inst::Store(Place::local(out), num(joined)));
            };
            self.each(&mut b, n, |s, b, i| {
                b.emit(Inst::Bin(c, Bin::Gt, num(i), konst(0), I64));
                let first = b.unless(c);
                put(b, sep.clone());
                b.land(first);
                s.format_piece(b, piece, part(&me, Proj::Index(num(i))), e);
                put(b, Place::local(piece));
                b.emit(Inst::Drop(Place::local(piece)));
            });
            let end = b.text("]");
            put(&mut b, end.clone());
            for p in [sep, end] { b.emit(Inst::Drop(p)); }
            b.ret(num(out));
            return b;
        }
        let Ty::Adt(a, _) = *self.types.get(t) else { unreachable!("formato") };
        let d = self.adts[a].decl.clone();
        self.by_variant(&mut b, t, Hook::Format, |s, b, v, ps| {
            let short = &d.name.name;
            let (head, names) = match &d.body {
                AdtBody::Struct(fs) => (format!("{short}("), fs.iter().map(|f| format!("{}: ", f.name.name)).collect::<Vec<_>>()),
                AdtBody::Enum(vs) => (format!("{}{}{}", if a == s.option || a == s.result || Some(a) == s.special.outcome { String::new() } else { format!("{short}.") }, vs[v].name.name, if ps.is_empty() { "" } else { "(" }), vec![String::new(); ps.len()]),
                AdtBody::Handle(_) => unreachable!("formato"),
            };
            let close = !ps.is_empty() || !s.adts[a].is_enum();
            let mut list = vec![b.text(&head)];
            for (i, (p, t)) in ps.into_iter().enumerate() {
                let label = format!("{}{}", if i > 0 { ", " } else { "" }, names[i]);
                if !label.is_empty() { list.push(b.text(&label)); }
                let l = b.local(STRING);
                s.format_piece(b, l, part(&Place::local(0), p), t);
                list.push(Place::local(l));
            }
            if close { list.push(b.text(")")); }
            b.emit(Inst::Concat(out, list.clone()));
            for p in list { b.emit(Inst::Drop(p)); }
        });
        b.ret(num(out));
        b
    }
}

/// Quita los `Drop` de variables que por ningún camino tienen ya un valor. No cambia nada al
/// ejecutar, pero así una función que entrega un recurso no parece cerrarlo.
pub fn prune(c: &mut Checker, f: &mut Func) {
    let mut ids = HashMap::new();
    for i in &f.code { if let Inst::Drop(p) = i && p.proj.is_empty() { let n = ids.len(); ids.entry(p.base).or_insert(n); } }
    if ids.is_empty() { return; }
    let words = ids.len().div_ceil(64);
    let owns: Vec<bool> = f.locals.iter().map(|l| !l.is_ref && !c.types.scalar(l.ty)).collect();
    // Sacar el único dato de una variante deja el enum sin nada: `f()?`, `Some(move x)`.
    let last: Vec<bool> = f.code.iter().map(|i| {
        let Inst::Take(_, Place { base, proj }) = i else { return false };
        let ([Proj::Payload(v, 0)], Local { ty, is_ref: false, .. }) = (proj.as_slice(), &f.locals[*base as usize]) else { return false };
        matches!(c.types.get(*ty), Ty::Adt(a, _) if c.adts[*a].parts[*v as usize].len() == 1) && !c.closes(*ty)
    }).collect();
    // Por el camino de una variante que no guarda nada, como `None`, el enum ya no tiene qué soltar: el sí y el no de
    // cada pregunta por la variante.
    let mut plain: HashMap<usize, (L, bool, bool)> = HashMap::new();
    for (at, w) in f.code.windows(3).enumerate() {
        let [Inst::Tag(t, Place { base, proj }), Inst::Bin(b, Bin::Eq, Opnd::Local(x), Opnd::Const(Const::Int(v)), _), Inst::Br(Opnd::Local(y), ..)] = w else { continue };
        if !proj.is_empty() || t != x || b != y || !ids.contains_key(base) || !owns[*base as usize] { continue; }
        let ty = f.locals[*base as usize].ty;
        let Ty::Adt(a, args) = c.types.get(ty).clone() else { continue };
        if c.closes(ty) { continue; }
        let full: Vec<bool> = (0..c.adts[a].parts.len()).map(|k| c.parts(a, &args, k).iter().any(|t| !c.types.scalar(*t))).collect();
        plain.insert(at + 2, (*base, !full[*v as usize], !full.iter().enumerate().any(|(k, f)| *f && k != *v as usize)));
    }
    let mut start = vec![0u64; words];
    for (l, k) in &ids { if *l < f.params { start[k / 64] |= 1 << (k % 64); } }
    // «Puede tener valor» a la entrada de cada instrucción.
    let mut at: Vec<Option<Vec<u64>>> = vec![None; f.code.len()];
    at[0] = Some(start);
    let mut work = vec![0usize];
    while let Some(pc) = work.pop() {
        let mut s = at[pc].clone().unwrap();
        let i = &f.code[pc];
        let set = |s: &mut Vec<u64>, l: L, on: bool| if let Some(k) = ids.get(&l) { if on { s[k / 64] |= 1 << (k % 64) } else { s[k / 64] &= !(1 << (k % 64)) } };
        i.moves(&mut |l| if owns[l as usize] { set(&mut s, l, false); });
        match i {
            Inst::Drop(p) | Inst::Take(_, p) | Inst::Finish(_, p) | Inst::Raw(_, RawOp::Release, Some(p), _) if p.proj.is_empty() && owns[p.base as usize] => set(&mut s, p.base, false),
            _ => {}
        }
        if last[pc] && let Inst::Take(_, p) = i { set(&mut s, p.base, false); }
        if let Some(l) = i.dst() { set(&mut s, l, true); }
        let next: &[usize] = match i {
            Inst::Jump(t) => &[*t as usize],
            Inst::Br(_, a, b) => &[*a as usize, *b as usize],
            Inst::Ret(_) | Inst::Fault(_) => &[],
            _ => &[pc + 1],
        };
        for (way, &n) in next.iter().enumerate() {
            if n >= at.len() { continue; }
            let mut s = s.clone();
            if let Some((l, yes, no)) = plain.get(&pc) && [*yes, *no][way] { let k = ids[l]; s[k / 64] &= !(1 << (k % 64)); }
            match &mut at[n] {
                None => { at[n] = Some(s.clone()); work.push(n); }
                Some(e) => {
                    let mut changed = false;
                    for (a, b) in e.iter_mut().zip(&s) { changed |= *b & !*a != 0; *a |= b; }
                    if changed { work.push(n); }
                }
            }
        }
    }
    let gone: Vec<bool> = f.code.iter().zip(&at).map(|(i, s)| matches!(i, Inst::Drop(p) if p.proj.is_empty() && s.as_ref().is_some_and(|s| { let k = ids[&p.base]; s[k / 64] >> (k % 64) & 1 == 0 }))).collect();
    if !gone.contains(&true) { return; }
    let mut to = Vec::with_capacity(f.code.len() + 1);
    let mut n = 0u32;
    for g in &gone { to.push(n); n += u32::from(!g); }
    to.push(n);
    let mut keep = gone.iter();
    f.code.retain(|_| !*keep.next().unwrap());
    let mut keep = gone.iter();
    f.locs.retain(|_| !*keep.next().unwrap());
    for i in &mut f.code { match i { Inst::Jump(t) => *t = to[*t as usize], Inst::Br(_, a, b) => { *a = to[*a as usize]; *b = to[*b as usize]; } _ => {} } }
}
