//! Memoria sin iniciar: quién la puede tocar y a qué instrucción baja cada función de `std/mem.n`.
use super::*;
use crate::ir::RawOp;

impl Checker {
    /// Lo que guarda un `RawAllocation`, si lo es.
    pub fn raw_of(&self, t: T) -> Option<T> { match self.types.get(t) { Ty::Adt(a, x) if Some(*a) == self.special.raw => Some(x[0]), _ => None } }
    /// ¿Es una operación de confianza? Las de `std.mem` que reciben o dan un bloque.
    pub fn is_trusted(&self, f: usize) -> bool {
        let Some(raw) = self.special.raw else { return false };
        fn holds(c: &Checker, t: T, raw: usize) -> bool { matches!(c.types.get(t), Ty::Adt(a, x) if *a == raw || x.iter().any(|t| holds(c, *t, raw))) }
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
    pub(super) fn raw_op(&mut self, op: RawOp, args: Vec<IArg>, ts: &[T], ret: T) -> Val {
        let mut args = args.into_iter();
        let at = match op {
            RawOp::Empty => None,
            RawOp::Size | RawOp::Align => Some(Place::local(self.local(ts[0], true, None))),
            _ => match args.next() { Some(IArg::Ref(p)) => Some(p), Some(IArg::Val(Opnd::Local(l))) => Some(Place::local(l)),
                // Lo que ya dio un error no tiene valor.
                _ => return self.cval(ret, Const::Unit) },
        };
        let rest = args.map(|a| match a { IArg::Val(o) => o, IArg::Ref(_) => unreachable!("{op:?}") }).collect();
        let l = self.owned_tmp(ret);
        self.emit(Inst::Raw(l, op, at, rest));
        self.val(ret, l)
    }
}
