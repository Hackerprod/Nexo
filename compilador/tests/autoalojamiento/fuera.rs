//! `rt/nx_vm.h`: cómo llama el intérprete escrito en Nexo a lo de fuera, por su nombre. Lo que declara `std/` con `@extern` sale de ahí,
//! y esto lo escribe o comprueba que está al día. Cada argumento va en un hueco de ocho bytes: lo que cabe, entero; lo demás, dónde está.
use nexo::ast::{Decl, FnDecl, Mode, Type, TypeKind};
use std::collections::BTreeMap;
use std::path::Path;

const FROM: &str = "/* De `std/`: lo escribe `tests/autoalojamiento/fuera.rs` */\n";
const TO: &str = "/* Hasta aquí */\n";

fn name(t: &Type) -> &str { match &t.kind { TypeKind::Path(p, _) => &p.last().unwrap().name, _ => "" } }
fn scalar(t: &str) -> Option<&'static str> {
    Some(match t { "I64" => "int64_t", "Bool" => "bool", "U64" => "uint64_t", "U32" => "uint32_t", "U8" => "uint8_t", "F64" => "double", "F32" => "float", _ => return None })
}
/// Las del intérprete no se llaman a sí mismas, y las de memoria y las que paran una tarea son instrucciones.
fn skipped(n: &str) -> bool {
    ["mem_", "atomic_", "region_", "spot_", "list_", "float_unsign", "shared_"].iter().any(|x| n.starts_with(x)) || ["task_keep", "task_fetch", "task_advance", "task_finish", "task_pause", "task_hire"].contains(&n)
}
fn call(f: &FnDecl, n: &str) -> String {
    let args: Vec<String> = f.params.iter().enumerate().map(|(k, p)| {
        let t = p.ty.as_ref().map_or("String", name);
        match scalar(t) {
            Some(c) if p.mode != Mode::Edit => format!("*({c}*)(a+{k})"),
            _ if t == "Slice" => format!("**(nx_part**)(a+{k})"),
            _ => format!("*(void**)(a+{k})"),
        }
    }).collect();
    let call = format!("nx_{n}({})", args.join(","));
    match f.ret.as_ref().map(name) {
        None => call,
        Some("String") => format!("*(nx_str*)to={call}"),
        Some(t) => match scalar(t) { Some(c) => format!("*({c}*)to={call}"), None => format!("__typeof__({call}) r={call};memcpy(to,&r,sizeof r)") },
    }
}
fn collect(ds: &[Decl], out: &mut BTreeMap<String, String>) {
    for d in ds {
        let fns: Vec<&FnDecl> = match d { Decl::Fn(f) => vec![f], Decl::Extend { methods, .. } => methods.iter().collect(), _ => vec![] };
        for f in fns { if let Some(n) = &f.external && !skipped(n) { out.insert(n.clone(), call(f, n)); } }
    }
}
fn between(text: &str, new: &str) -> String {
    let at = text.find(FROM).expect("la marca de lo escrito") + FROM.len();
    let end = at + text[at..].find(TO).expect("la marca del final");
    format!("{}{new}{}", &text[..at], &text[end..])
}

pub fn check(root: &Path) {
    let mut all = BTreeMap::new();
    let mut files: Vec<_> = std::fs::read_dir(root.join("std")).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    for f in files { collect(&nexo::parse::parse_all(0, nexo::lex::lex_all(0, &std::fs::read_to_string(f).unwrap()).unwrap()).0, &mut all); }
    let path = root.join("rt/nx_vm.h");
    let was = std::fs::read_to_string(&path).unwrap();
    let bodies: String = all.iter().map(|(n, c)| format!("static void nx_vm_{n}(void* to,int64_t* a){{(void)to;(void)a;{c};}}\n")).collect();
    let names: String = all.keys().map(|n| format!("NX_VM({n})\n")).collect();
    let second = was.rfind(FROM).unwrap();
    let now = between(&was[..second], &bodies) + &between(&was[second..], &names);
    if std::env::var_os("NEXO_ESCRIBE").is_some() { std::fs::write(&path, &now).unwrap(); }
    assert!(now == was, "`rt/nx_vm.h` no está al día con lo que declara `std/`: repite la prueba con NEXO_ESCRIBE=1");
}
