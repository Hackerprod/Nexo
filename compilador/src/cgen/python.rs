//! Módulo de Python: por cada función exportada, la de C que convierte los argumentos, la llama y
//! convierte el resultado. Lo que no depende del programa está en `rt/nx_python.h`.
use super::*;
use crate::python::{Export, Module, inner};

pub(super) const RUNTIME: &str = include_str!("../../rt/nx_python.h");

/// Funciones de conversión ya escritas, por tipo y sentido.
#[derive(Default)]
struct Bridge { done: HashSet<(T, bool)>, code: String }

impl Gen<'_> {
    pub(super) fn python(&mut self, m: &Module) -> String {
        let (mut b, mut out, mut table) = (Bridge::default(), String::new(), String::new());
        for (i, e) in m.exports.iter().enumerate() {
            out += &self.python_function(&mut b, i, e);
            let _ = write!(table, "{{{},(void*)nxp_{i},NX_PY_CALL,{}}},", c_string(&e.name), c_string(&m.text(self.p, e)));
        }
        let doc = if m.doc.is_empty() { "0".into() } else { c_string(&m.doc) };
        format!(
            "{}{out}static nx_py_method nx_py_methods[]={{{table}{{0,0,0,0}}}};\n\
             static nx_py_def nx_py_module={{1,0,0,0,0,{},{doc},0,nx_py_methods,0,0,0,0}};\n\
             NX_PY_EXPORT PyObject* PyInit_{}(void);\nNX_PY_EXPORT PyObject* PyInit_{}(void){{return nx_py_load(&nx_py_module,NX_CALLER());}}\n",
            b.code, c_string(&m.name), m.name, m.name
        )
    }

    fn python_function(&mut self, b: &mut Bridge, i: usize, e: &Export) -> String {
        let f = &self.p.funcs[e.func as usize];
        let n = e.params.len();
        let (ret, name) = (f.ret, self.fname(e.func));
        let good = inner(self.p, ret, "Result");
        let (mut vars, mut take, mut fill, mut list, mut after, mut end) = (String::new(), String::new(), String::new(), vec![], String::new(), String::new());
        for (k, (p, l)) in e.params.iter().zip(&f.locals).enumerate() {
            let x = format!("x{k}");
            let _ = write!(vars, "{} {x}={{0}};", self.c(l.ty));
            let _ = write!(take, "w.name={};if(v[{k}]&&!{})goto end;", c_string(&p.name), self.python_in(b, l.ty, &format!("v[{k}]"), &format!("&{x}"), "&w"));
            if let Some(d) = p.default { let _ = write!(fill, "if(!v[{k}]){x}={}();", self.fname(d)); }
            list.push(if l.is_ref { format!("&{x}") } else { after += &self.clear(l.ty, &x); x.clone() });
            end += &self.drop(l.ty, &x);
        }
        let keys: Vec<_> = e.params.iter().map(|p| c_string(&p.name)).chain(["0".into()]).collect();
        let optional: String = e.params.iter().map(|p| if p.default.is_some() { '1' } else { '0' }).collect();
        // El texto del error se hace aún dentro de Nexo: puede ser código del programa.
        let error = match (self.def(ret), good) {
            (TyDef::Enum { variants, .. }, Some(_)) => {
                let (t, at) = (variants[1].1[0], "r.u.v1.f0");
                match e.error {
                    Some(text) => format!("nx_str s={}({at});r.tag=NX_VACIO;nx_sb_put(&m,nx_str_p(&s),nx_str_n(&s));nx_str_drop(&s);", self.fname(text)),
                    None => self.error_text(t, at, "&m"),
                }
            }
            _ => String::new(),
        };
        let bad = if good.is_some() { format!("if(r.tag==1){{failed=1;{error}}}") } else { String::new() };
        let (value, t) = match good { Some(t) => ("r.u.v0.f0", t), None => ("r", ret) };
        let give = if matches!(self.def(t), TyDef::Unit) { "nx_py_none()".into() } else { self.python_out(b, t, value) };
        end += &self.drop(ret, "r");
        format!(
            "static PyObject* nxp_{i}(PyObject* self,PyObject*const* a,Py_ssize_t n,PyObject* names){{\n \
             static const char*const keys[]={{{}}};PyObject *v[{}]={{0}},*out=0;nx_py_at w={{{},0,0,0}};nx_py_call call;nx_bool failed=0,fine;nx_sb m={{0}};{} r={{0}};{vars}\n \
             if(!nx_py_args(w.fn,keys,\"{optional}\",{n},a,n,names,v))return 0;\n {take}\n \
             nx_py_enter(&call);{fill}r={name}({});{after}{bad}fine=nx_py_leave(&call);\n \
             if(!fine)nx_free(m.b);else if(failed)out=nx_py_raise(&m);else out={give};\n end:{end}return out;\n}}\n",
            keys.join(","), n.max(1), c_string(&e.name), self.c(ret), list.join(",")
        )
    }

    /// Expresión de C: convierte el objeto `o` en el valor al que apunta `to`. 0 si no puede.
    fn python_in(&mut self, b: &mut Bridge, t: T, o: &str, to: &str, w: &str) -> String {
        match self.def(t) {
            TyDef::Bool => format!("nx_py_bool_in({o},{to},{w})"),
            TyDef::F32 => format!("nx_py_f32_in({o},{to},{w})"),
            TyDef::F64 => format!("nx_py_f64_in({o},{to},{w})"),
            TyDef::String => format!("nx_py_text_in({o},{to},{w})"),
            TyDef::List(e) if *self.def(*e) == TyDef::Int(IntKind::U8) => format!("nx_py_bytes_in({o},{to},{w})"),
            _ => { self.python_helper(b, t, true); format!("nxi_{t}({o},{to},{w})") }
        }
    }
    /// Expresión de C: un objeto nuevo con el valor de `x`, o 0 y la excepción puesta.
    fn python_out(&mut self, b: &mut Bridge, t: T, x: &str) -> String {
        match self.def(t) {
            TyDef::Bool => format!("PyBool_FromLong({x})"),
            TyDef::Int(IntKind::U64) => format!("PyLong_FromUnsignedLongLong({x})"),
            TyDef::Int(_) => format!("PyLong_FromLongLong({x})"),
            TyDef::F32 | TyDef::F64 => format!("PyFloat_FromDouble({x})"),
            TyDef::String => format!("nx_py_text_out(&{x})"),
            TyDef::List(e) if *self.def(*e) == TyDef::Int(IntKind::U8) => format!("PyBytes_FromStringAndSize((const char*){x}.p,{x}.n)"),
            _ => { self.python_helper(b, t, false); format!("nxo_{t}(&{x})") }
        }
    }
    fn python_helper(&mut self, b: &mut Bridge, t: T, enters: bool) {
        if !b.done.insert((t, enters)) { return; }
        let c = self.c(t).to_owned();
        let body = if enters { match self.def(t) {
            TyDef::Int(k) => {
                let (low, high) = k.range();
                format!("nx_i64 x;if(!nx_py_int_in(o,{},UINT64_C({high}),&x,w,\"{}\"))return 0;*to=({c})x;return 1;", int_literal(IntKind::I64, low), k.name())
            }
            TyDef::List(e) => {
                let (item, drop, each) = (self.c(*e).to_owned(), self.drop(*e, "x"), self.python_in(b, *e, "i", "&x", "&z"));
                format!(
                    "nx_py_at z={{w->fn,w->name,w,0}};if(!nx_py_is_list(o))return nx_py_wrong(o,w,\"list\",\"; conviértelo con list(x)\");\
                     for(;z.index<PySequence_Size(o);z.index++){{{item} x={{0}};int ok;PyObject* i=PySequence_GetItem(o,z.index);if(!i)return 0;ok={each};Py_DecRef(i);if(!ok){{{drop}return 0;}}\
                     if(to->n==to->c)to->p=({item}*)nx_array_grow(to->p,&to->c,sizeof x);to->p[to->n++]=x;}}return !PyErr_Occurred();"
                )
            }
            _ => { let x = inner(self.p, t, "Option").unwrap(); format!("if(o==nx_py_None){{to->tag=0;return 1;}}to->tag=1;return {};", self.python_in(b, x, "o", "&to->u.v1.f0", "w")) }
        } } else { match self.def(t) {
            TyDef::List(e) => format!("Py_ssize_t i;PyObject* l=PyList_New(x->n);if(!l)return 0;for(i=0;i<x->n;i++){{PyObject* o={};if(!o||PyList_SetItem(l,i,o)){{Py_DecRef(l);return 0;}}}}return l;", self.python_out(b, *e, "x->p[i]")),
            _ => { let y = inner(self.p, t, "Option").unwrap(); format!("return x->tag==1?{}:nx_py_none();", self.python_out(b, y, "x->u.v1.f0")) }
        } };
        // Las que usa ya están escritas: un tipo no se contiene a sí mismo.
        let _ = if enters { writeln!(b.code, "static int nxi_{t}(PyObject* o,{c}* to,nx_py_at* w){{{body}}}") } else { writeln!(b.code, "static PyObject* nxo_{t}(const {c}* x){{{body}}}") };
    }
}
