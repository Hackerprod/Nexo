//! Llamadas a librerías de C y vuelta: declaraciones, conversión de cada argumento y la
//! función de C que recibe el aviso y llama a la closure.
use super::*;
use crate::ast::Mode;

impl Gen<'_> {
    fn handle(&self, t: T) -> bool { matches!(self.def(t), TyDef::Handle { .. }) }
    fn closes(&self, t: T) -> bool { self.handle(t) && self.droppable(t) }
    /// Contenido de un `Option`.
    fn inner(&self, t: T) -> Option<T> {
        match self.def(t) { TyDef::Enum { name, variants, .. } if short_name(name) == "Option" && variants.len() == 2 => variants[1].1.first().copied(), _ => None }
    }
    fn c_type(&self, mode: Mode, t: T) -> String {
        match self.def(t) {
            TyDef::Unit => "void".into(),
            TyDef::String => "const char*".into(),
            TyDef::Handle { .. } => "void*".into(),
            TyDef::List(e) => format!("{}*", self.c(*e)),
            TyDef::Closure { .. } => "void*,void*".into(),
            TyDef::Enum { .. } => match (mode, self.inner(t)) {
                (Mode::Edit, _) => "void**".into(),
                (_, Some(t)) => self.c_type(Mode::View, t),
                _ => unreachable!("tipo de C"),
            },
            TyDef::Struct { .. } if mode == Mode::View => format!("{}*", self.c(t)),
            _ if mode == Mode::Edit => format!("{}*", self.c(t)),
            _ => self.c(t).into(),
        }
    }

    /// Las funciones de C que nombra el código, con su nombre de verdad.
    pub(super) fn symbols(&self) -> Vec<(String, String)> {
        let mut out = vec![];
        for (i, f) in self.p.foreign.iter().enumerate() {
            out.push((format!("nxc_{i}"), f.symbol.clone()));
            if let Some(free) = &f.free { out.push((format!("nxf_{i}"), free.clone())); }
        }
        for (t, ty) in self.p.types.iter().enumerate() { if let TyDef::Handle { close: Some(close), .. } = ty { out.push((format!("nxd_{t}"), close.clone())); } }
        out
    }
    /// Declaraciones de C que usa el programa. Las funciones que llaman a sus closures van con las suyas.
    pub(super) fn foreign_code(&mut self, funcs: &mut Vec<Function>) -> Vec<(String, String)> {
        let mut out = vec![];
        let p = self.p;
        let mut declare = |name: String, symbol: &str, ret: &str, params: &str| {
            // Con otro nombre no choca con lo que ya declaran las cabeceras del sistema.
            let text = format!("extern {ret} {name}({params}) NX_SYMBOL({});\n#ifdef NX_CL\n#pragma comment(linker,\"/alternatename:{name}={symbol}\")\n#endif\n", c_string(symbol));
            out.push((name, text));
        };
        for (i, f) in p.foreign.iter().enumerate() {
            let params: Vec<_> = f.params.iter().map(|(m, t)| self.c_type(*m, *t)).collect();
            let params = if params.is_empty() { "void".into() } else { params.join(",") };
            declare(format!("nxc_{i}"), &f.symbol, &self.c_type(Mode::Move, f.ret), &params);
            if let Some(free) = &f.free { declare(format!("nxf_{i}"), free, "void", "void*"); }
        }
        for (t, ty) in p.types.iter().enumerate() {
            if let TyDef::Handle { close: Some(close), .. } = ty { declare(format!("nxd_{t}"), close, "void", "void*"); }
        }
        let mut closures = HashSet::new();
        for (_, t) in p.foreign.iter().flat_map(|f| &f.params) {
            if closures.insert(*t) && let TyDef::Closure { func, .. } = self.def(*t) { funcs.push(self.callback(*t, *func)); }
        }
        out
    }

    /// `R nxt_T(argumentos…, void* closure)`.
    fn callback(&self, t: T, func: F) -> Function {
        let f = &self.p.funcs[func as usize];
        let (mut params, mut before, mut list, mut after) = (String::new(), String::new(), format!("({}*)u", self.c(t)), String::new());
        for (i, l) in f.locals[..f.params as usize].iter().enumerate().skip(1) {
            let mode = if l.is_ref { Mode::Edit } else { Mode::Move };
            match self.def(l.ty) {
                TyDef::String => {
                    let _ = write!(before, "nx_str z{i}=nx_c_string(a{i});");
                    let _ = write!(after, "nx_str_drop(&z{i});");
                    let _ = write!(params, "const char* a{i},");
                    let _ = write!(list, ",&z{i}");
                }
                TyDef::Enum { .. } => {
                    let _ = write!(before, "{} z{i};z{i}.tag=a{i}!=0;z{i}.u.v1.f0=a{i};", self.c(l.ty));
                    let _ = write!(params, "void* a{i},");
                    let _ = write!(list, ",&z{i}");
                }
                TyDef::Handle { .. } => {
                    let _ = write!(params, "void* a{i},");
                    let _ = write!(list, ",{}a{i}", if l.is_ref { "&" } else { "" });
                }
                _ => {
                    let _ = write!(params, "{} a{i},", self.c_type(mode, l.ty));
                    let _ = write!(list, ",a{i}");
                }
            }
        }
        let ret = self.c_type(Mode::Move, f.ret);
        let (take, give) = if ret == "void" { (String::new(), "") } else { (format!("{ret} r="), "return r;") };
        Function { name: format!("nxt_{t}"), signature: format!("{ret} nxt_{t}({params}void* u)"), body: format!("{{nx_c_back();{before}{take}{}({list});{after}{give}}}\n", self.fname(func)) }
    }

    pub(super) fn call_c(&mut self, l: L, i: u32, args: &[Arg], at: &str) -> String {
        let f = &self.p.foreign[i as usize];
        let d = self.base(l);
        let (mut before, mut list, mut after, mut owner) = (String::new(), vec![], String::new(), None);
        // Dueño de lo que C se guarde: el recurso que crea la función o, si no crea, el que recibe.
        let mut made = self.closes(self.inner(f.ret).unwrap_or(f.ret)).then(|| "r".to_owned());
        let mut kept = vec![];
        for (k, (arg, (mode, t))) in args.iter().zip(&f.params).enumerate() {
            // `x`: el lugar, o el valor si se entrega.
            let x = match arg {
                Arg::Val(o) => { let v = self.val(o, *t); after += &self.emptied(&v); v.text }
                Arg::Ref(p) => self.place(p, at).0,
            };
            let by_ref = matches!(arg, Arg::Ref(_));
            if self.closes(*t) && owner.is_none() && *mode != Mode::Move { owner = Some(x.clone()); }
            list.push(match self.def(*t) {
                TyDef::Closure { .. } => {
                    let u = if by_ref { format!("(void*)&{x}") } else {
                        let c = self.c(*t);
                        let _ = write!(before, "{c}* k{k}=({c}*)nx_alloc(sizeof({c}));*k{k}={x};");
                        let drop = if self.droppable(*t) { format!("(void(*)(void*)){}", self.helper(Helper::Drop, *t)) } else { "0".into() };
                        kept.push(format!("k{k},{drop}"));
                        format!("k{k}")
                    };
                    format!("(void*)nxt_{t},{u}")
                }
                TyDef::String => {
                    let _ = write!(before, "char* k{k}=nx_c_text({at},&{x});");
                    let _ = write!(after, "nx_free(k{k});");
                    format!("k{k}")
                }
                TyDef::Enum { .. } => {
                    let some = format!("{x}.u.v1.f0");
                    match self.def(self.inner(*t).unwrap()) {
                        TyDef::String => {
                            let _ = write!(before, "char* k{k}={x}.tag==1?nx_c_text({at},&{some}):0;");
                            let _ = write!(after, "nx_free(k{k});");
                            format!("k{k}")
                        }
                        _ if *mode == Mode::Edit => {
                            if self.closes(self.inner(*t).unwrap()) && made.is_none() { made = Some(format!("k{k}")); }
                            let _ = write!(before, "void* k{k}={x}.tag==1?{some}:0;");
                            let _ = write!(after, "{x}.tag=k{k}!=0;{some}=k{k};");
                            format!("&k{k}")
                        }
                        _ => format!("({x}.tag==1?{some}:0)"),
                    }
                }
                TyDef::List(_) => format!("{x}.p"),
                TyDef::Handle { .. } => x,
                _ if by_ref => format!("&{x}"),
                _ => x,
            });
        }
        let call = format!("nxc_{i}({})", list.join(","));
        let free = if f.free.is_some() { format!("nxf_{i}((void*)r);") } else { String::new() };
        let null = format!("nx_fail({at},{})", c_string(&format!("`{}` devolvió un puntero nulo; si puede hacerlo, declara el resultado como `Option<…>`", f.symbol)));
        let result = match self.def(f.ret) {
            TyDef::Unit => format!("{call};{d}=0;"),
            TyDef::String => format!("const char* r={call};if(!r){null};{d}=nx_c_string(r);{free}"),
            TyDef::Handle { .. } => format!("void* r={call};if(!r){null};{d}=r;"),
            TyDef::Enum { .. } if matches!(self.def(self.inner(f.ret).unwrap()), TyDef::String) => {
                format!("const char* r={call};{d}.tag=r!=0;if(r){{{d}.u.v1.f0=nx_c_string(r);{free}}}")
            }
            TyDef::Enum { .. } => format!("void* r={call};{d}.tag=r!=0;{d}.u.v1.f0=r;"),
            _ => format!("{d}={call};"),
        };
        let owner = made.or(owner).unwrap_or_else(|| "0".into());
        let kept: String = kept.iter().map(|k| format!("nx_c_keep({owner},{k});")).collect();
        format!("nx_here={at};nx_c_go();{{{before}{result}{kept}{after}}}")
    }
}
