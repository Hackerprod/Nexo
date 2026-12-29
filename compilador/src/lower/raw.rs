//! Memoria sin iniciar: quién la puede tocar y a qué instrucción baja cada función de `std/mem.n`.
use super::*;
use crate::ir::RawOp;
use std::collections::HashSet;

impl Checker {
    /// Lo que guarda un `RawAllocation`, si lo es.
    pub fn raw_of(&self, t: T) -> Option<T> { match self.types.get(t) { Ty::Adt(a, x) if Some(*a) == self.special.raw => Some(x[0]), _ => None } }
    /// ¿Lleva a algo que solo existe en la ejecución que lo dio? Un `RawHandle`, un `Mutex` o un `@storage`.
    pub fn is_loose(&self, t: T) -> bool {
        fn go(c: &Checker, t: T, seen: &mut HashSet<T>) -> bool {
            if !seen.insert(t) { return false; }
            match c.types.get(t) {
                Ty::Adt(a, x) => [c.special.loose, c.special.common].contains(&Some(*a)) || c.adts[*a].storage.is_some() || x.iter().chain(c.adts[*a].parts.iter().flatten()).any(|t| go(c, *t, seen)),
                Ty::List(e) => go(c, *e, seen),
                _ => false,
            }
        }
        go(self, t, &mut HashSet::new())
    }
    /// ¿Es una operación de confianza? Las de `std.mem` que reciben o dan un bloque.
    pub fn is_trusted(&self, f: usize) -> bool {
        let Some(raw) = self.special.raw else { return false };
        fn holds(c: &Checker, t: T, raw: usize) -> bool { matches!(c.types.get(t), Ty::Adt(a, x) if *a == raw || Some(*a) == c.special.loose || x.iter().any(|t| holds(c, *t, raw))) }
        let i = &self.fns[f];
        i.module == self.adts[raw].module && i.sig.params.iter().map(|p| p.ty).chain([i.sig.ret]).any(|t| holds(self, t, raw))
    }
}

impl Lower<'_> {
    pub(super) fn trusted(&self, s: Span, what: &str) -> Out<()> {
        let m = &self.c.modules[self.module];
        if m.foreign || m.name.starts_with("std.") { return Ok(()); }
        self.err(s, "NX-E1601", format!("{what} solo se puede en un módulo marcado como no comprobado")).help2("pon ese código en otro archivo, `nombre.n`, y aquí `unsafe mod nombre;`. Lo que ese archivo publique se usa desde cualquier sitio")
    }
    pub(super) fn confided(&self, f: usize, s: Span) -> Out<()> {
        if !self.c.is_trusted(f) { return Ok(()); }
        self.trusted(s, &format!("`mem.{}`", self.c.fns[f].decl.name.name))
    }
    pub(super) fn raw_op(&mut self, op: RawOp, args: Vec<IArg>, ts: &[T], ret: T, s: Span) -> Out<Val> {
        let mut args = args.into_iter();
        let at = match op {
            RawOp::Empty | RawOp::Fence => None,
            RawOp::Size | RawOp::Align | RawOp::Offset(_) => Some(Place::local(self.local(ts[0], true, None))),
            _ => match args.next() { Some(IArg::Ref(p)) => Some(p), Some(IArg::Val(Opnd::Local(l))) => Some(Place::local(l)),
                // Lo que ya dio un error no tiene valor.
                _ => return Ok(self.cval(ret, Const::Unit)) },
        };
        let mut op = op;
        if let RawOp::Offset(_) = op {
            // El texto ya no hace falta: solo decía el nombre.
            if let Some(IArg::Val(Opnd::Local(l)) | IArg::Ref(Place { base: l, .. })) = args.next() && let Some(Inst::Const(_, c)) = self.code.iter_mut().rev().find(|i| matches!(i, Inst::Const(x, Const::Str(_)) if *x == l)) { *c = Const::Str("".into()); }
            let name = self.wanted_field.take();
            let Some((name, field)) = name else { return self.err(s, "NX-E0102", "el campo se dice con su nombre escrito ahí mismo").help2("`mem.OffsetOf<Punto>(\"x\")`") };
            if self.c.types.has_param(ts[0]) { return Ok(self.cval(ret, Const::Int(0))); }
            op = RawOp::Offset(self.field_number(ts[0], &name, field, s)?);
        }
        let mut at = at;
        if matches!(op, RawOp::AtomLoad | RawOp::AtomStore | RawOp::AtomCas | RawOp::AtomAdd | RawOp::AtomSub) && let Some(p) = &mut at {
            // El entero de un `Mutex`, o el de un sitio de un bloque.
            if { let t = self.c.place_ty(&self.locals, p); self.c.raw_of(t).is_some() } {
                let Some(IArg::Val(i)) = args.next() else { return Ok(self.cval(ret, Const::Unit)) };
                p.proj.push(Proj::Index(i));
            } else { p.proj.push(Proj::Field(0)); }
            if !self.c.types.has_param(ts[0]) && !matches!(self.c.types.get(ts[0]), Ty::Int(crate::ir::IntKind::I32 | crate::ir::IntKind::I64 | crate::ir::IntKind::U32 | crate::ir::IntKind::U64)) {
                return self.err(s, "NX-E0102", format!("un `{}` no puede ser atómico", self.n(ts[0]))).help2("valen `I32`, `I64`, `U32` y `U64`");
            }
        }
        let rest = args.map(|a| match a {
            IArg::Val(o) => o,
            // Un `view T`, que aquí es un entero.
            IArg::Ref(p) => { let l = self.tmp(ts[0]); self.emit(Inst::Copy(l, p)); Opnd::Local(l) }
        }).collect();
        let l = self.owned_tmp(ret);
        self.emit(Inst::Raw(l, op, at, rest));
        Ok(self.val(ret, l))
    }
    /// Qué campo de un struct se llama así, si desde aquí se ve.
    fn field_number(&self, t: T, name: &str, field: Span, s: Span) -> Out<u32> {
        if let Ty::Adt(a, _) = self.c.types.get(t) && let crate::ast::AdtBody::Struct(fields) = &self.c.adts[*a].decl.body {
            return match fields.iter().position(|f| f.name.name == name) {
                Some(i) if self.c.open_to(fields[i].public, self.module, self.c.adts[*a].module) => { self.c.note(self.file, field, Named::Field(*a, i)); Ok(i as u32) }
                Some(_) => self.err(s, "NX-E1308", format!("el campo `{name}` de `{}` es privado", self.n(t))),
                None => self.err(s, "NX-E1402", format!("`{}` no tiene un campo `{name}`", self.n(t))),
            };
        }
        self.err(s, "NX-E0102", format!("`{}` no es un struct, y solo los structs tienen campos", self.n(t)))
    }
}
