//! `@storage`: un struct que guarda sus valores en memoria pedida a mano y aun así se copia (D16 §2.2).
//!
//! Sin él, un struct con un bloque no se copia. Con él, quien lo escribe da dos funciones, la que lo copia y la que lo
//! suelta, y el compilador las llama donde haría falta: al escribir `let b = a`, y al acabar la vida del valor. Se copia
//! justo cuando se copia lo que guarda. Es un contrato de confianza, así que solo va en un `unsafe mod`: aquí se miran la
//! forma del struct, las firmas y lo que hacen esas funciones; que copien de verdad lo que hay es cosa de quien las escribe.
use crate::ast::{AdtBody, Mode, StorageAttr};
use crate::check::*;
use crate::diag::R;
use crate::ir::{F, T};
use crate::own::{ALLOC, At, BLOCK, IO, Node, Promise, SUSPEND};
use crate::types::*;
use std::collections::HashSet;

impl Checker {
    /// Resuelve los nombres de un `@storage`. Lo demás se mira cuando ya están las firmas.
    pub fn find_storage(&mut self, x: &StorageAttr, e: &TyEnv) -> R<Storage> {
        let m = e.module;
        if !self.modules[m].foreign && !self.modules[m].name.starts_with("std.") {
            return Err(self.diag(m, x.at, "NX-E1601", "`@storage` solo se puede en un módulo marcado como no comprobado").help("pon ese código en otro archivo, `nombre.n`, y aquí `unsafe mod nombre;`. Lo que ese archivo publique se usa desde cualquier sitio"));
        }
        let element = self.ty(&x.element, e)?;
        let hook = |p: &[crate::ast::Ident], what| match self.resolve_path(m, p)? {
            Item::Fn(f) => Ok(f),
            _ => Err(self.diag(m, p.last().unwrap().span, "NX-E1603", format!("para {what} hace falta una función, y `{}` no lo es", p.last().unwrap().name))),
        };
        Ok(Storage { element, copy: hook(&x.copy, "copiar")?, drop: hook(&x.drop, "soltar")? })
    }

    /// La forma, las dos firmas y lo que pueden hacer.
    pub fn check_storage(&mut self, a: usize) -> R<()> {
        let Some(x) = self.adts[a].storage else { return Ok(()) };
        let (d, m, o) = (self.adts[a].decl.clone(), self.adts[a].module, self.adts[a].owner);
        let (says, AdtBody::Struct(fields)) = (d.storage.as_ref().unwrap(), &d.body) else { return Ok(()) };
        let n = &d.name.name;
        let params: Vec<T> = (0..self.owners[o as usize].names.len()).map(|i| self.types.add(Ty::Param(o, i as u32))).collect();
        let me = self.types.add(Ty::Adt(a, params.clone()));
        let r = self.lang.resource;
        if self.conforms(me, r, &[]).is_some() {
            return Err(self.diag(m, says.at, "NX-E1603", format!("`{n}` ya dice cómo se cierra con `impl Resource`")).help("deja solo la función `drop` de `@storage`: se llama en los mismos sitios"));
        }
        for (f, t) in fields.iter().zip(self.adts[a].parts[0].clone()) {
            let good = match self.types.get(t).clone() {
                Ty::Adt(b, y) if Some(b) == self.special.raw => y[0] == x.element,
                Ty::Adt(b, y) if Some(b) == self.special.loose => self.of_family(y[0], x.element, &mut HashSet::new()),
                _ => self.plain_data(t, &mut HashSet::new()),
            };
            if good { continue; }
            let e = self.tname(x.element);
            return Err(self.diag(m, f.ty.span, "NX-E1603", format!("`{n}` guarda `{e}` con `@storage`, y no puede llevar además un `{}`", self.tname(t)))
                .help(format!("sus campos son bloques de `{e}`, `RawHandle` que lleven a ellos, números y `Bool`. Lo demás va en otro struct, por fuera")));
        }
        for (f, path, mode, ret, what) in [(x.copy, &says.copy, Mode::View, me, "copiar"), (x.drop, &says.drop, Mode::Edit, UNIT, "soltar")] {
            let at = path.last().unwrap().span;
            let (decl, sig, fo) = (self.fns[f].decl.clone(), self.fns[f].sig.clone(), self.fns[f].owner);
            let (mine, theirs) = (self.owners[fo as usize].clone(), self.owners[o as usize].clone());
            let list = if d.generics.is_empty() { String::new() } else { format!("<{}>", theirs.names.join(", ")) };
            let shape = if ret == UNIT { format!("fn {}{list}(x: edit {n}{list})", decl.name.name) } else { let copy = if list.is_empty() { String::new() } else { format!("<{}>", d.generics.iter().map(|g| if params.iter().any(|p| *p == x.element && self.tname(*p) == g.name.name) { format!("{}: Copy", g.name.name) } else { g.name.name.clone() }).collect::<Vec<_>>().join(", ")) }; format!("fn {}{copy}(x: view {n}{list}) -> {n}{list}", decl.name.name) };
            let bad = |c: &Self, why: String| Err(c.diag(m, at, "NX-E1603", format!("`{}` no sirve para {what} un `{n}`: {why}", decl.name.name)).help(format!("tiene que ser `{shape}`")));
            if decl.is_async || decl.is_gen || decl.body.is_none() { return bad(self, "tiene que ser una función normal, escrita aquí".into()); }
            if mine.kinds != theirs.kinds { return bad(self, "no lleva los mismos parámetros de tipo".into()); }
            let full: Vec<_> = params.iter().map(|t| Some(*t)).collect();
            let fits = sig.params.len() == 1 && sig.params[0].mode == mode && self.subst(sig.params[0].ty, fo, &full) == Some(me) && self.subst(sig.ret, fo, &full) == Some(ret);
            if !fits { return bad(self, "no recibe o no devuelve lo que toca".into()); }
            for (i, bs) in mine.bounds.iter().enumerate() {
                for b in bs {
                    if ret != UNIT && *b == RBound::Cap(Cap::Copy) { continue; }
                    let b = self.subst_bound(b, fo, &full);
                    if !theirs.bounds[i].contains(&b) { return bad(self, format!("pide a `{}` algo que `{n}` no pide", mine.names[i])); }
                }
            }
        }
        Ok(())
    }
    /// Solo números y `Bool`, también dentro de un struct o un enum: nada que tenga dueño.
    fn plain_data(&mut self, t: T, seen: &mut HashSet<T>) -> bool {
        if self.types.scalar(t) && !matches!(self.types.get(t), Ty::Param(..) | Ty::Adt(..)) { return true; }
        let Ty::Adt(a, args) = self.types.get(t).clone() else { return false };
        if self.special.has(a) || self.closes(t) || matches!(self.adts[a].decl.body, AdtBody::Handle(_)) { return false; }
        !seen.insert(t) || (0..self.adts[a].parts.len()).all(|v| self.parts(a, &args, v).into_iter().all(|p| self.plain_data(p, seen)))
    }
    /// Lo que puede haber al otro lado de un `RawHandle`: elementos, números y enlaces a más de lo mismo.
    fn of_family(&mut self, t: T, e: T, seen: &mut HashSet<T>) -> bool {
        if t == e || self.plain_data(t, &mut HashSet::new()) || !seen.insert(t) { return true; }
        let Ty::Adt(a, args) = self.types.get(t).clone() else { return false };
        if Some(a) == self.special.raw || Some(a) == self.special.loose { return self.of_family(args[0], e, seen); }
        if self.special.has(a) || self.closes(t) || matches!(self.adts[a].decl.body, AdtBody::Handle(_)) { return false; }
        (0..self.adts[a].parts.len()).all(|v| self.parts(a, &args, v).into_iter().all(|p| self.of_family(p, e, seen)))
    }

    /// Un tipo escrito con los parámetros del struct `a`, con los de verdad.
    pub fn of_storage(&mut self, a: usize, t: T, args: &[T]) -> T {
        let (o, full) = (self.adts[a].owner, args.iter().map(|t| Some(*t)).collect::<Vec<_>>());
        self.subst(t, o, &full).unwrap_or(t)
    }
    /// Se copia si se copia lo que guarda, y todo lo que la función pide que se copie.
    pub fn storage_copies(&mut self, a: usize, x: Storage, args: &[T], seen: &mut HashSet<T>) -> bool {
        let e = self.of_storage(a, x.element, args);
        let o = self.fns[x.copy].owner as usize;
        let more: Vec<T> = self.owners[o].bounds.iter().zip(args).filter(|(b, _)| b.contains(&RBound::Cap(Cap::Copy))).map(|(_, t)| *t).collect();
        std::iter::once(e).chain(more).all(|t| self.cap(t, Cap::Copy, seen))
    }
    /// La función con que un `t` se copia, o se suelta, si es un `@storage`.
    pub fn storage_hook(&mut self, t: T, copy: bool) -> Option<F> {
        let Ty::Adt(a, args) = self.types.get(t).clone() else { return None };
        let x = self.adts[a].storage?;
        let f = self.instance(if copy { x.copy } else { x.drop }, args);
        // Se mira con los tipos ya puestos: antes no se sabe qué hace una función que reciban las que llama.
        let says = self.adts[a].decl.storage.clone().unwrap();
        let at = At::Storage(self.modules[self.adts[a].module].file, if copy { &says.copy } else { &says.drop }.last().unwrap().span, if copy { "una copia ocurre sin escribirla, así que solo puede calcular y reservar memoria" } else { "soltar un valor que se copia no puede hacer nada más que soltarlo" });
        // Quien suelta algo que se copia no espera que eso haga nada más. Lo demás no puede ni esperar.
        let mask = if copy { IO | BLOCK | SUSPEND } else if self.copyable(t) { ALLOC | IO | BLOCK | SUSPEND } else { SUSPEND };
        let who = Node::Made(f);
        if !self.promises.iter().any(|p| p.who == who && matches!(p.at, At::Storage(..))) { self.promises.push(Promise { who, mask, at }); }
        Some(f)
    }
    /// La función que copia un `t` lo copia para copiarlo: no acabaría nunca.
    pub fn copies_itself(&mut self, t: T) {
        let Ty::Adt(a, _) = *self.types.get(t) else { return };
        let Some(x) = &self.adts[a].decl.storage else { return };
        let n = x.copy.last().unwrap();
        let (m, n, s) = (self.adts[a].module, n.name.clone(), n.span);
        if self.errors.iter().any(|e| e.start == s.start && e.code == "NX-E1603") { return; }
        let e = self.diag(m, s, "NX-E1603", format!("`{n}` copia el mismo valor que está copiando, y eso vuelve a llamar a `{n}`")).help("pide un bloque nuevo y copia los elementos uno a uno");
        self.errors.push(*e);
    }
}
