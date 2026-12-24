//! `@derive(JsonEncode, JsonDecode)`: escribe el `impl` que se escribiría a mano, en Nexo. Pasa por
//! el mismo análisis que el resto del programa, y lo que falle señala al campo que lo causa.
//! `nexo check --expand` lo enseña.
use crate::ast::*;
use crate::diag::{Diag, R, json_list, quote};
use crate::lex::{Tok, Token, lex};

/// Nombre de `std.json` dentro del módulo del tipo; no se puede escribir en un programa.
const JSON: &str = "std.json";
/// Cómo se escribe ese nombre en el texto de aquí.
const J: &str = "json__";
/// Los que se resuelven aquí; los demás los da el lenguaje campo a campo.
pub const HERE: [&str; 2] = ["JsonEncode", "JsonDecode"];

/// Lo que ha escrito un `@derive`.
pub struct Expansion { pub file: u32, /** El nombre en el `@derive`. */ pub at: Span, pub name: String, pub ty: String, pub code: String }

pub fn render(files: &[(String, String)], seen: &[Expansion]) -> String {
    seen.iter().map(|x| {
        let (name, text) = &files[x.file as usize];
        format!("// {name}:{}: @derive({}) de {}\n{}\n", crate::diag::position(text, x.at.start).0, x.name, x.ty, x.code)
    }).collect()
}
pub fn json(files: &[(String, String)], failed: Option<&(Vec<(String, String)>, Vec<Diag>)>, seen: &[Expansion]) -> String {
    let all: Vec<_> = seen.iter().map(|x| {
        let (name, text) = &files[x.file as usize];
        let (line, column, _) = crate::diag::position(text, x.at.start);
        format!("{{\"file\":{},\"line\":{line},\"column\":{column},\"derive\":{},\"type\":{},\"code\":{}}}", quote(name), quote(&x.name), quote(&x.ty), quote(&x.code))
    }).collect();
    format!("{{\"errors\":{},\"derived\":[{}]}}", failed.map_or("[]".into(), |e| json_list(&e.0, &e.1)), all.join(","))
}

/// Código nuevo: cada trozo, y el sitio del programa del que sale. Como mucho una llamada a un método por sitio,
/// porque el comprobador recuerda por él qué método eligió.
#[derive(Default)]
struct Code(Vec<(String, Span)>);
impl Code { fn put(&mut self, s: impl Into<String>, at: Span) { self.0.push((s.into(), at)); } }

/// Añade lo que pide cada `@derive`. `text` da el archivo de un módulo y su texto.
pub fn expand(decls: &mut Vec<(usize, Decl)>, text: impl Fn(usize) -> (u32, String)) -> R<Vec<Expansion>> {
    let mut seen = vec![];
    let mut new = vec![];
    let mut ready = std::collections::HashSet::new();
    for (m, d) in decls.iter_mut() {
        let Decl::Adt(a) = d else { continue };
        // Un puntero de C no tiene nada que escribir: el comprobador dirá que no se puede.
        if matches!(a.body, AdtBody::Handle(_)) { continue; }
        fields(a).map_err(|e| Diag::new(text(*m).0, e.0.start, e.0.end, e.1, e.2).help(e.3))?;
        a.decoded = a.derives.iter().any(|x| x.name == "JsonDecode");
        for what in HERE {
            let Some(at) = a.derives.iter().position(|x| x.name == what) else { continue };
            let span = a.derives.remove(at).span;
            if ready.insert(*m) { new.push((*m, Decl::Use { public: false, items: vec![UseItem { path: ["std", "json"].map(|n| id(n, span)).to_vec(), alias: id(JSON, span) }] })); }
            let (file, src) = text(*m);
            let mut toks: Vec<Token> = vec![];
            let code = write(a, what, span, &src).0;
            seen.push(Expansion { file, at: span, name: what.into(), ty: a.name.name.clone(), code: shown(&code) });
            for (s, at) in code {
                for mut t in lex(file, &s)? {
                    if t.tok == Tok::Eof { continue; }
                    if t.tok == Tok::Name(J.into()) { t.tok = Tok::Name(JSON.into()); }
                    // Un `<` pegado a lo anterior abre argumentos de tipo; aquí no hay comparaciones.
                    (t.start, t.end) = (if t.tok == Tok::Sym("<") { at.end } else { at.start }, at.end);
                    toks.push(t);
                }
            }
            toks.push(Token { tok: Tok::Eof, start: span.end, end: span.end, nl: true });
            new.extend(crate::parse::parse(file, toks)?.into_iter().map(|d| (*m, d)));
        }
    }
    decls.extend(new);
    Ok(seen)
}
/// Lo que `@json` no puede pedir: el sitio, el código, qué pasa y cómo se arregla.
fn fields(a: &AdtDecl) -> Result<(), (Span, &'static str, String, String)> {
    let AdtBody::Struct(fs) = &a.body else { return Ok(()) };
    if let Some(j) = fs.iter().find_map(|f| f.json.as_ref()) && !a.derives.iter().any(|x| HERE.contains(&x.name.as_str())) {
        return Err((j.span, "NX-E1404", format!("`@json` no hace nada aquí: `{}` no deriva JSON", a.name.name), format!("pon `@derive(JsonEncode, JsonDecode)` delante de `{}`; en un `impl` escrito a mano, el nombre se pone ahí", a.name.name)));
    }
    for (i, f) in fs.iter().enumerate() {
        let Some(n) = f.in_json() else { continue };
        let Some(other) = fs[..i].iter().find(|o| o.in_json() == Some(n)) else { continue };
        // Se señala el nombre que se escribió a propósito, si es uno solo.
        let at = [f, other].into_iter().find_map(|x| x.json.as_ref()?.name.as_ref()).map_or(f.name.span, |n| n.span);
        return Err((at, "NX-E0104", format!("`{}` y `{}` se llaman igual en JSON: {}", other.name.name, f.name.name, text(n)), "dale otro nombre a uno con `@json(name: \"…\")`, o déjalo fuera con `@json(skip)`".into()));
    }
    Ok(())
}
fn id(n: &str, span: Span) -> Ident { Ident { name: n.to_owned(), span } }

/// Con la forma de `nexo fmt`, y `json` donde el programa no puede nombrar el módulo oculto.
fn shown(code: &[(String, Span)]) -> String {
    // Solo donde nombra el módulo: un campo puede llamarse así en JSON.
    let plain = |s: &str| {
        let mut out = s.to_owned();
        for t in lex(0, s).unwrap_or_default().iter().rev().filter(|t| t.tok == Tok::Name(J.into())) { out.replace_range(t.start as usize..t.end as usize, "json"); }
        out
    };
    let s: String = code.iter().map(|x| plain(&x.0) + if x.0.ends_with(['{', '}', ';', ',']) { "\n" } else { " " }).collect();
    crate::fmt::format(0, &s).map_or(s, |f| f.text)
}

/// Un texto como se escribe en un programa.
fn text(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\n' => out += "\\n",
            '\r' => out += "\\r",
            '\t' => out += "\\t",
            '"' | '\\' => out.extend(['\\', c]),
            '{' | '}' => out.extend([c, c]),
            _ => out.push(c),
        }
    }
    out + "\""
}

/// ¿Se usa el parámetro de tipo `g` solo en campos que no van en el JSON? Entonces no se le pide nada.
fn left_out(a: &AdtDecl, g: &str, src: &str) -> bool {
    let AdtBody::Struct(fs) = &a.body else { return false };
    let uses = |f: &Field| lex(0, &src[f.ty.span.start as usize..f.ty.span.end as usize]).is_ok_and(|t| t.iter().any(|t| t.tok == Tok::Name(g.into())));
    fs.iter().any(uses) && fs.iter().all(|f| f.in_json().is_none() || !uses(f))
}

fn write(a: &AdtDecl, what: &str, span: Span, src: &str) -> Code {
    let mut o = Code::default();
    let slice = |s: Span| &src[s.start as usize..s.end as usize];
    let gs: Vec<String> = a.generics.iter().map(|g| {
        let mut b: Vec<String> = g.bounds.iter().map(|b| match b { Bound::Trait(t) => slice(t.span), Bound::Call { span, .. } => slice(*span) }.to_owned()).collect();
        // `tamano: I64` es un valor, no un tipo.
        if !(b.len() == 1 && crate::check::builtin(&b[0]).is_some()) && !left_out(a, &g.name.name, src) { b.push(format!("{J}.{what}")); }
        if b.is_empty() { g.name.name.clone() } else { format!("{}: {}", g.name.name, b.join(" and ")) }
    }).collect();
    let names: Vec<&str> = a.generics.iter().map(|g| g.name.name.as_str()).collect();
    let me = &a.name.name;
    let angle = |v: String| if v.is_empty() { v } else { format!("<{v}>") };
    let of = angle(names.join(", "));
    o.put(format!("impl{} {J}.{what} for {me}{of} {{", angle(gs.join(", "))), span);
    if what == "JsonEncode" { encode(&mut o, a, span); } else { decode(&mut o, a, &of, span, &slice); }
    o.put("}", span);
    o
}

/// `Punto` → "Punto"; `Radio(5)` → {"Radio":5}; `Lado(2, 3)` → {"Lado":[2,3]}.
fn encode(o: &mut Code, a: &AdtDecl, span: Span) {
    o.put(format!("fn ToJson(self: view) -> {J}.Json {{"), span);
    match &a.body {
        AdtBody::Struct(fs) => {
            o.put(format!("return {J}.Json.Object(["), span);
            for (i, (f, n)) in fs.iter().filter_map(|f| Some((f, f.in_json()?))).enumerate() { o.put(format!("{}{J}.Field({}, self.{})", if i == 0 { "" } else { ", " }, text(n), f.name.name), f.ty.span); }
            o.put("]);", span);
        }
        AdtBody::Enum(vs) => {
            o.put("match self {", span);
            for v in vs {
                let (n, k) = (&v.name.name, v.payload.len());
                let xs: Vec<_> = (0..k).map(|i| format!("x{i}")).collect();
                o.put(format!("{}.{n}{} => {{ return", a.name.name, if k == 0 { String::new() } else { format!("({})", xs.join(", ")) }), span);
                match k {
                    0 => o.put(format!("{J}.Json.Text(\"{n}\")"), span),
                    1 => o.put(format!("{J}.Json.Object([{J}.Field(\"{n}\", x0)])"), v.payload[0].span),
                    _ => {
                        o.put(format!("{J}.Json.Object([{J}.Field(\"{n}\", {J}.Json.List(["), span);
                        for (i, (x, t)) in xs.iter().zip(&v.payload).enumerate() { o.put(format!("{}{x}.ToJson()", if i == 0 { "" } else { ", " }), t.span); }
                        o.put("]))])", span);
                    }
                }
                o.put("; },", span);
            }
            o.put("}", span);
        }
        AdtBody::Handle(_) => unreachable!(),
    }
    o.put("}", span);
}

/// Lo mismo al revés. Los campos que sobran no molestan; uno que falta es un error, si no es `Option`.
fn decode<'a>(o: &mut Code, a: &AdtDecl, of: &str, span: Span, slice: &impl Fn(Span) -> &'a str) {
    let me = &a.name.name;
    o.put(format!("fn FromJson(value: view {J}.Json) -> Result<{me}{of}, {J}.DecodeError> {{"), span);
    match &a.body {
        AdtBody::Struct(fs) => {
            o.put(format!("{J}.CheckObject(value)?;"), span);
            for (i, f) in fs.iter().enumerate() {
                o.put(match f.in_json() {
                    Some(n) => format!("let x{i} = {J}.Take<{}>(value, {})?;", slice(f.ty.span), text(n)),
                    // El comprobador ya ha visto que es un `Option` (`check::rebuilt`).
                    None => format!("let x{i}: {} = None;", slice(f.ty.span)),
                }, f.ty.span);
            }
            let xs: Vec<_> = (0..fs.len()).map(|i| format!("move x{i}")).collect();
            o.put(format!("return Ok({me}({}));", xs.join(", ")), span);
        }
        AdtBody::Enum(vs) => {
            o.put(format!("match {J}.Variant(value)? {{"), span);
            for v in vs {
                let (n, k) = (&v.name.name, v.payload.len());
                o.put(format!("\"{n}\" => {{ {J}.CheckData(value, \"{n}\", {k})?;"), span);
                for (i, t) in v.payload.iter().enumerate() { o.put(format!("let x{i} = {J}.TakeData<{}>(value, {i}, {k})?;", slice(t.span)), t.span); }
                let xs: Vec<_> = (0..k).map(|i| format!("move x{i}")).collect();
                o.put(format!("return Ok({me}.{n}{}); }},", if k == 0 { String::new() } else { format!("({})", xs.join(", ")) }), span);
            }
            let all: Vec<_> = vs.iter().map(|v| v.name.name.as_str()).collect();
            o.put(format!("other => {{ return Err({J}.UnknownVariant(other, \"{}\")); }},", all.join(", ")), span);
            o.put("}", span);
        }
        AdtBody::Handle(_) => unreachable!(),
    }
    o.put("}", span);
}

/// Cómo se llama la función que prepara lo que necesita la prueba `test` y la llama. No se puede escribir.
pub fn fixture_wrapper(test: &str) -> String { format!("{test}·preparada") }

/// `nexo test` con pruebas `async` o que reciben parámetros: por cada una de `wanted` (su nombre con su módulo, como
/// `red.TestEnviar`), una función sin parámetros que prepara cada uno con `test.Fixture` y llama a la prueba, con
/// `task.Run` si es `async`.
/// `prefix` da el módulo de un módulo del programa (`""` o `"red."`), y nada para los demás.
pub fn fixtures(decls: &mut Vec<(usize, Decl)>, wanted: &[String], text: impl Fn(usize) -> (u32, String), prefix: impl Fn(usize) -> Option<String>) -> R<()> {
    const T: &str = "test__";
    const K: &str = "task__";
    const W: &str = "nexo__preparada";
    let mut new = vec![];
    let mut ready = std::collections::HashSet::new();
    let mut tasks = std::collections::HashSet::new();
    for (m, d) in decls.iter() {
        let Decl::Fn(f) = d else { continue };
        let Some(p) = prefix(*m) else { continue };
        if !wanted.contains(&format!("{p}{}", f.name.name)) { continue; }
        let span = f.name.span;
        if ready.insert(*m) { new.push((*m, Decl::Use { public: false, items: vec![UseItem { path: ["std", "test"].map(|n| id(n, span)).to_vec(), alias: id("std.test", span) }] })); }
        if f.is_async && tasks.insert(*m) { new.push((*m, Decl::Use { public: false, items: vec![UseItem { path: ["std", "task"].map(|n| id(n, span)).to_vec(), alias: id("std.task", span) }] })); }
        let (file, src) = text(*m);
        let slice = |s: Span| src[s.start as usize..s.end as usize].to_owned();
        let mut code = Code::default();
        let ret = f.ret.as_ref().map_or(String::new(), |t| format!(" -> {}", slice(t.span)));
        code.put(format!("fn {W}(){ret} {{"), span);
        let mut args = vec![];
        for (i, x) in f.params.iter().enumerate() {
            let Some(ty) = &x.ty else { continue };
            code.put(format!("var p{i} = {T}.Prepared<{}>(\"{}\");", slice(ty.span), x.name.name), ty.span);
            args.push(format!("{}p{i}", match x.mode { Mode::View => "", Mode::Edit => "edit ", Mode::Move => "move " }));
        }
        let call = format!("{}({})", f.name.name, args.join(", "));
        code.put(if f.is_async { format!("return {K}.Run({call});") } else { format!("return {call};") }, span);
        code.put("}", span);
        let mut toks: Vec<Token> = vec![];
        for (s, at) in code.0 {
            for mut t in lex(file, &s)? {
                if t.tok == Tok::Eof { continue; }
                if t.tok == Tok::Name(T.into()) { t.tok = Tok::Name("std.test".into()); }
                if t.tok == Tok::Name(K.into()) { t.tok = Tok::Name("std.task".into()); }
                if t.tok == Tok::Name(W.into()) { t.tok = Tok::Name(fixture_wrapper(&f.name.name)); }
                (t.start, t.end) = (if t.tok == Tok::Sym("<") { at.end } else { at.start }, at.end);
                toks.push(t);
            }
        }
        toks.push(Token { tok: Tok::Eof, start: span.end, end: span.end, nl: true });
        new.extend(crate::parse::parse(file, toks)?.into_iter().map(|d| (*m, d)));
    }
    decls.extend(new);
    Ok(())
}
