//! Convertir un valor a `dyn`, prestarlo como tal, y llamar a lo que lleva.
use super::*;
use crate::dynamic::What;

impl Lower<'_> {
    /// El valor como un `t`. Donde se espera un `dyn` entra cualquier tipo que lo cumpla.
    pub(super) fn fit(&mut self, v: Val, t: T, s: Span) -> Out<Val> {
        // Una lista vale donde se espera una vista de ella.
        if self.c.is_slice(t) && v.ty != t && self.c.items(v.ty) == self.c.items(t) { return Ok(match self.see(v, None, false, s)? { Some(v) => self.val(t, v.at), None => self.never() }); }
        if v.ty == t || v.ty == NEVER || !self.c.is_dyn(t) {
            self.expect(&v, t, s)?;
            // Desde aquí, de un trabajo solo se sabe lo que dice su contrato.
            if v.ty != t && let Ty::Future(_, _, Some(_)) = self.c.types.get(t) && let VK::Tmp(l) = v.k {
                self.locals[l as usize].ty = t;
                self.futures.remove(&l);
                return Ok(Val { ty: t, ..v });
            }
            return Ok(v);
        }
        self.suits(&v, t, s)?;
        let ty = v.ty;
        if self.c.has_refs(ty) { return self.err(s, "NX-E1104", format!("esto mira algo que es de otro, y un `{}` puede durar más", self.n(t))).help2("en una closure, captura con `copy` o `move`; de una vista, guarda una copia; o préstalo a una función que reciba `view dyn …`"); }
        if self.c.region_in(ty, &|_| true).is_some() { return self.err(s, "NX-E1104", format!("`{}` vive en una región, y un `{}` puede durar más que ella", self.n(ty), self.n(t))).help2("saca una copia con `ToList()`"); }
        let o = self.own(v, s)?;
        self.release(&o);
        let k = self.variant(t, ty, s);
        self.at = s;
        let l = self.owned_tmp(t);
        self.emit(Inst::MakeEnum(l, k, vec![o]));
        Ok(self.val(t, l))
    }
    /// Un `view dyn …` sobre un valor que sigue donde estaba: ni se copia ni se reserva nada.
    pub(super) fn lend_dyn(&mut self, mut p: Place, ty: T, t: T, s: Span) -> Place {
        if self.row_at(&p) {
            let l = self.local(ty, true, None);
            self.emit(Inst::Gather(l, vec![p]));
            p = Place::local(l);
        }
        let k = self.variant(t, ty, s);
        let l = self.local(t, true, None);
        self.at = s;
        self.emit(Inst::Wrap(l, k, p));
        self.wrapped.push((l, ty));
        self.brief.push((l, self.nest));
        Place::local(l)
    }
    /// ¿Cumple `v` lo que pide el `dyn`?
    pub(super) fn suits(&mut self, v: &Val, t: T, s: Span) -> Out<()> {
        for b in self.c.bounds_of(t) {
            let help = if let RBound::Trait(tr, ..) = &b { format!("aquí se espera un `{}`: escribe `impl {} for {}`, o entrega otro valor", self.n(t), self.c.traits[*tr].name, self.n(v.ty)) } else { String::new() };
            self.meets(v.ty, &b, s).map_err(|d| if d.help.is_none() && d.code == "NX-E1501" { d.help(help) } else { d })?;
        }
        Ok(())
    }
    /// Con los tipos sin resolver no se sabe cuál es: se contará al usar la función.
    fn variant(&mut self, d: T, t: T, s: Span) -> u32 {
        let at = Loc { file: self.file, start: s.start, end: s.end };
        if self.env.open { 0 } else { self.c.variant(d, t, at) }
    }
    /// La función que llama a `n` en lo que lleve un `t`, si es un `dyn` que lo promete.
    pub(super) fn dyn_method(&mut self, f: usize, ts: &[T]) -> Option<F> {
        let t = *ts.first()?;
        if !self.c.is_dyn(t) { return None; }
        let tr = self.c.trait_of(f)?;
        if !self.c.dyn_gives(t, tr, &ts[1..]) { return None; }
        let n = self.c.fns[f].decl.name.name.clone();
        Some(if self.env.open { 0 } else { self.c.dispatch(t, What::Method(tr, ts[1..].to_vec(), n)) })
    }
    pub(super) fn dyn_call(&mut self, t: T) -> F { if self.env.open || !self.c.is_dyn(t) { 0 } else { self.c.dispatch(t, What::Call) } }
    /// Cómo es la función que se espera, si se espera un `dyn (Call(…))`.
    pub(super) fn dyn_sig(&mut self, t: T) -> Option<ExpectedSig> {
        if !self.c.is_dyn(t) { return None; }
        let (params, ret, _) = self.c.callable(t)?;
        Some(ExpectedSig { params: params.iter().map(|(m, t)| (*m, Some(*t))).collect(), ret: Some(ret) })
    }
    /// Un trait del programa que cumplen los dos: con él podrían ir en la misma lista.
    pub(super) fn common(&mut self, a: T, b: T) -> Option<String> {
        (0..self.c.traits.len()).filter(|t| self.c.modules[self.c.traits[*t].module].name.starts_with("package") && self.c.traits[*t].assoc.is_empty() && self.c.owners[self.c.traits[*t].owner as usize].names.len() == 1).collect::<Vec<_>>().into_iter()
            .find(|t| self.c.conforms(a, *t, &[]).is_some() && self.c.conforms(b, *t, &[]).is_some()).map(|t| self.c.traits[t].name.clone())
    }
}
