//! Funciones de librerías de C: qué puede cruzar la frontera y con qué forma.
//!
//! | Nexo                         | C                                          |
//! |------------------------------|--------------------------------------------|
//! | números, `Bool`              | el mismo tipo; con `edit`, un puntero      |
//! | struct de números            | `view`/`edit`: puntero; `move`: por valor  |
//! | `struct Nodo;`               | puntero opaco                              |
//! | `String`                     | `const char*` UTF-8 acabado en cero        |
//! | `List<número o struct>`     | puntero al primer elemento                 |
//! | `Option<puntero o String>`   | lo mismo, y `None` es NULL                 |
//! | closure                      | función y `void*`, que C devuelve al final |
use crate::ast::{AdtBody, Calls, FnDecl, Mode};
use crate::check::{Checker, PSig, RBound, mode_name};
use crate::diag::R;
use crate::ir::{Arg, Foreign, Inst, L, T};
use crate::types::*;

/// A qué llama una función sin cuerpo.
pub enum External { Std(String), C(u32) }
impl External {
    pub fn call(self, to: L, args: Vec<Arg>) -> Inst {
        match self { Self::Std(n) => Inst::CallExt(to, n, args), Self::C(i) => Inst::CallC(to, i, args) }
    }
}

/// Va tal cual al código generado.
pub fn c_name(n: &str) -> bool { !n.is_empty() && !n.starts_with(|c: char| c.is_ascii_digit()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') }

impl Checker {
    /// `None` si la función tiene cuerpo.
    pub fn external(&mut self, f: usize, args: &[T]) -> Option<External> {
        let d = self.fns[f].decl.clone();
        let symbol = d.external.clone()?;
        if !self.modules[self.fns[f].module].foreign { return Some(External::Std(symbol)); }
        let (sig, o) = (self.fns[f].sig.clone(), self.fns[f].owner);
        let full: Vec<_> = args.iter().map(|t| Some(*t)).collect();
        let params: Vec<_> = sig.params.iter().map(|p| (p.mode, self.subst(p.ty, o, &full).unwrap())).collect();
        // Dentro de una función genérica aún no hay tipos: esa versión no se genera.
        if params.iter().any(|p| self.types.has_param(p.1)) { return Some(External::C(u32::MAX)); }
        let new = Foreign { symbol, params, ret: sig.ret, free: d.free.clone(), mask: crate::own::mask(d.with.as_ref()) };
        let i = self.foreign.iter().position(|x| *x == new).unwrap_or_else(|| { self.foreign.push(new); self.foreign.len() - 1 });
        Some(External::C(i as u32))
    }

    /// Puntero de C: ¿se cierra solo?
    fn handle(&self, t: T) -> Option<bool> {
        let Ty::Adt(a, _) = self.types.get(t) else { return None };
        match &self.adts[*a].decl.body { AdtBody::Handle(close) => Some(close.is_some()), _ => None }
    }
    fn option_of(&self, t: T) -> Option<T> {
        match self.types.get(t) { Ty::Adt(a, args) if *a == self.option => Some(args[0]), _ => None }
    }
    /// Tiene en C exactamente la misma forma que en Nexo.
    fn plain(&mut self, t: T) -> bool {
        if t == NEVER || t == UNIT { return false; }
        if self.types.scalar(t) || self.handle(t) == Some(false) { return true; }
        let Ty::Adt(a, args) = self.types.get(t).clone() else { return false };
        if self.items(t).is_some() { return false; }
        if self.closes(t) || !matches!(self.adts[a].decl.body, AdtBody::Struct(_)) { return false; }
        let fields = self.parts(a, &args, 0);
        !fields.is_empty() && fields.into_iter().all(|t| self.plain(t))
    }
    fn crosses(&mut self, mode: Mode, t: T) -> bool {
        if self.plain(t) || self.handle(t).is_some() { return true; }
        if t == STRING { return mode == Mode::View; }
        if let Ty::List(e) = *self.types.get(t) { return mode != Mode::Move && self.plain(e); }
        match self.option_of(t) {
            Some(STRING) => mode == Mode::View,
            Some(t) => self.handle(t).is_some(),
            None => false,
        }
    }
    fn returns(&mut self, t: T) -> bool {
        let inner = self.option_of(t).unwrap_or(t);
        t == UNIT || self.plain(t) || inner == STRING || self.handle(inner).is_some()
    }

    pub fn check_foreign(&mut self, m: usize, d: &FnDecl, params: &[PSig], ret: T) -> R<()> {
        if self.modules[m].name.starts_with("std.") { return Ok(()); }
        if !self.modules[m].foreign {
            return Err(self.diag(m, d.name.span, "NX-E1601", "las funciones de C se declaran en un módulo aparte, marcado como no comprobado")
                .help("pon la función en otro archivo, `nombre.n`, y aquí `@link(\"librería\") unsafe mod nombre;`"));
        }
        for n in d.external.iter().chain(&d.free) {
            if !c_name(n) { return Err(self.diag(m, d.name.span, "NX-E1602", format!("`{n}` no es el nombre de una función de C"))); }
        }
        for (i, p) in params.iter().enumerate() {
            let s = d.params[i].ty.as_ref().map_or(d.params[i].name.span, |t| t.span);
            let ok = if let Ty::Param(o, k) = *self.types.get(p.ty) {
                let Some(RBound::Call { params, ret, calls, .. }) = self.call_bound(o, k) else {
                    return Err(self.diag(m, s, "NX-E1602", "una función de C solo es genérica para recibir closures").help("`fn F<A: Call(view I32) -> ()>(accion: move A);`"));
                };
                if calls == Calls::Once { return Err(self.diag(m, s, "NX-E1602", "una librería de C puede llamar a esta función más de una vez, y una `CallOnce` solo vale para una").help("pídela con `Call`, o con `CallMut` si va a cambiar lo que captura")); }
                for (mode, t) in params {
                    let option = self.option_of(t).is_some_and(|t| self.handle(t).is_some());
                    if !(self.plain(t) || mode == Mode::View && (t == STRING || self.handle(t).is_some() || option)) {
                        return Err(self.diag(m, s, "NX-E1602", format!("C no puede pasarle `{} {}` a una closure", mode_name(mode), self.tname(t))));
                    }
                }
                if ret != UNIT && !self.plain(ret) { return Err(self.diag(m, s, "NX-E1602", format!("una closure no puede devolver `{}` a C", self.tname(ret)))); }
                true
            } else { self.crosses(p.mode, p.ty) };
            if !ok {
                let e = self.diag(m, s, "NX-E1602", format!("`{} {}` no puede pasar a una función de C", mode_name(p.mode), self.tname(p.ty)));
                return Err(e.help("pasan números, `Bool`, `view String`, listas de números, structs de números, punteros de C, `Option` de puntero y closures"));
            }
        }
        if !self.returns(ret) {
            let s = d.ret.as_ref().map_or(d.name.span, |t| t.span);
            return Err(self.diag(m, s, "NX-E1602", format!("una función de C no puede devolver `{}`", self.tname(ret))));
        }
        if d.free.is_some() && self.option_of(ret).unwrap_or(ret) != STRING { return Err(self.diag(m, d.name.span, "NX-E1602", "`@free` libera el texto que devuelve la función: solo va con `String`")); }
        if d.is_async { return Err(self.diag(m, d.name.span, "NX-E1602", "una función de C no es `async`")); }
        if d.is_gen { return Err(self.diag(m, d.name.span, "NX-E1602", "una función de C no es un generador")); }
        Ok(())
    }
}
