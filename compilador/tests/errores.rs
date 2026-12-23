//! Programas incorrectos: el código del error y un trozo de su mensaje. Y al final,
//! programas correctos que se parecen a ellos.
use nexo::check::compile;

fn errors(src: &str) -> Vec<(String, String)> {
    match compile("prueba.n", src, true) {
        Ok(_) => vec![],
        Err((_, e)) => e.into_iter().map(|d| (d.code.to_owned(), d.msg)).collect(),
    }
}

const BAD: &[(&str, &str, &str)] = &[
    // Opciones de una prueba.
    ("NX-E0002", "solo hace falta para pedir algo más", "@test fn TestA(){} fn Main(){}"),
    ("NX-E0002", "solo hace falta para pedir algo más", "@test() fn TestA(){} fn Main(){}"),
    ("NX-E0002", "`Suma` no lo es", "@test(fails: \"a\") fn Suma(){} fn Main(){}"),
    ("NX-E0002", "no puede ser una prueba: lleva parámetros", "@test(timeout: 1) fn TestA(n:view I64){} fn Main(){}"),
    ("NX-E0002", "no puede ser una prueba: devuelve otra cosa", "@test(timeout: 1) fn TestA()->I64{return 1;} fn Main(){}"),
    ("NX-E0002", "`fn` después de `@test`", "@test(timeout: 1) struct TestA{x:I64;} fn Main(){}"),
    ("NX-E0002", "no de un método", "struct S{x:I64;} extend S{@test(timeout: 1) fn TestA(self:view){}} fn Main(){}"),
    ("NX-E0002", "una parte del motivo", "@test(fails: \"\") fn TestA(){} fn Main(){}"),
    ("NX-E0002", "segundos mayor que cero", "@test(timeout: 0) fn TestA(){} fn Main(){}"),
    ("NX-E0002", "entero de megabytes", "@test(memory: 1.5) fn TestA(){} fn Main(){}"),
    ("NX-E0002", "no tiene la opción `red`", "@test(red: true) fn TestA(){} fn Main(){}"),
    ("NX-E0104", "`timeout` repetido", "@test(timeout: 1, timeout: 2) fn TestA(){} fn Main(){}"),
    ("NX-E0104", "`test` repetido", "@test(timeout: 1) @test(memory: 2) fn TestA(){} fn Main(){}"),
    // Nombres y tipos.
    ("NX-E0101", "no existe `y`", "fn Main(){Print(y);}"),
    ("NX-E0102", "se esperaba `I64` y hay `Bool`", "fn Main(){let x:I64=true;}"),
    ("NX-E0102", "se esperaba `I64` y hay `String`", "fn F(x:view I64){} fn Main(){F(\"a\");}"),
    ("NX-E0102", "se esperaba `I64` y hay `Bool`", "fn Main(){let a=[1,true];}"),
    ("NX-E1501", "no tiene el operador", "fn Main(){let a=\"a\"+\"b\";}"),
    ("NX-E0102", "se esperaba `U8` y hay `I64`", "fn Main(){let a:U8=1;let b=2;Print(a+b);}"),
    ("NX-E0103", "de qué tipo es este `[]`", "fn Main(){var a=[];}"),
    ("NX-E0113", "Option", "fn Main(){let a=None;}"),
    ("NX-E0113", "`E`", "fn Main(){let a=Ok(1);}"),
    ("NX-E0107", "no cabe en `I64`", "fn Main(){Print(9223372036854775808);}"),
    ("NX-E0107", "no cabe en `U8`", "fn Main(){let a:U8=256;}"),
    ("NX-E0107", "no cabe en `U8`", "fn Main(){Print(U8(-1));}"),
    ("NX-E1317", "falta `return`", "fn F(b:view Bool)->I64{if b{return 1;}} fn Main(){Print(F(true));}"),
    ("NX-E1317", "falta `return`", "fn F()->I64{while true{break;}} fn Main(){Print(F());}"),
    ("NX-E0114", "Result", "fn F()->Result<I64,I64>{return Ok(1);} fn Main(){F();}"),
    ("NX-E0112", "Main", "fn F(){}"),
    ("NX-E0112", "Main", "fn Main()->I64{return 1;}"),
    ("NX-E0104", "ya está declarado", "fn F(){} fn F(){} fn Main(){}"),
    ("NX-E0111", "falta el argumento `b`", "fn F(a:view I64,b:view I64){} fn Main(){F(1);}"),
    ("NX-E0111", "ningún parámetro `c`", "fn F(a:view I64){} fn Main(){F(c:1);}"),
    ("NX-E0111", "se da dos veces", "fn F(a:view I64,b:view I64){} fn Main(){F(1,a:2);}"),
    ("NX-E0111", "sobran", "fn F(){} fn Main(){F(1);}"),
    ("NX-E0005", "falta `;`", "fn Main(){let a=1 let b=2;}"),
    ("NX-E0005", "falta `;`", "fn Main(){return}"),
    ("NX-E0006", "todavía no", "async fn F(){} fn Main(){}"),
    ("NX-E1501", "`()` no implementa `JsonEncode`", "use std.json; @derive(JsonEncode) struct S{x:()} fn Main(){}"),
    ("NX-E1502", "no coincide", "trait A{fn F(self:view)->I64;} impl<T> A for Array<T>{fn F(self:view)->T{return self[0];}} fn Main(){}"),
    // Propiedad.
    ("NX-E0202", "ya se entregó", "fn Main(){let r=MockOpen(1);Drop(r);Inspect(r);}"),
    ("NX-E0202", "ya se entregó", "fn F(r:move MockResource){} fn Main(){let r=MockOpen(1);if true{F(move r);}Inspect(r);}"),
    ("NX-E0202", "bucle", "fn F(r:move MockResource){} fn Main(){let r=MockOpen(1);while true{F(move r);}}"),
    ("NX-E0201", "no se puede copiar", "fn Main(){let r=MockOpen(1);let s=r;}"),
    ("NX-E0201", "no se puede copiar", "fn Main(){let a=[MockOpen(1)];let r=a[0];}"),
    ("NX-E0201", "no se puede copiar", "struct S{r:MockResource} fn F(s:view S)->MockResource{return s.r;} fn Main(){}"),
    ("NX-E0201", "no se puede copiar", "fn D<T>(x:view T)->T{return x;} fn Main(){let r=MockOpen(1);let s=D(r);}"),
    ("NX-E1105", "view", "fn F(a:view Array<I64>)->Array<I64>{return move a;} fn Main(){}"),
    ("NX-E1105", "edit", "fn F(a:edit Array<I64>)->Array<I64>{return move a;} fn Main(){}"),
    ("NX-E1105", "solo mira", "fn Main(){let o=Some([1]);match o{Some(move x)=>{},None=>{}}}"),
    ("NX-E0105", "no se puede modificar", "fn Main(){let x=1;x=2;}"),
    ("NX-E0105", "no se puede modificar", "fn Main(){let x=1;x+=2;}"),
    ("NX-E0105", "no se puede modificar", "fn F(a:view Array<I64>){a[0]=1;} fn Main(){}"),
    ("NX-E0105", "no se puede modificar", "fn Main(){let a=[1];Push(edit a,2);}"),
    ("NX-E0105", "no se puede modificar", "fn Main(){for x in [1]{x=2;}}"),
    ("NX-E1105", "otra vez", "fn F(a:edit Array<I64>,b:view Array<I64>){} fn Main(){var a=[1];F(edit a,a);}"),
    ("NX-E1105", "modificar", "fn F(a:edit Array<I64>,b:edit Array<I64>){} fn Main(){var a=[1];F(edit a,edit a);}"),
    ("NX-E1105", "for", "fn Main(){var a=[1];for x in a{Push(edit a,x);}}"),
    ("NX-E1105", "for", "fn Main(){var a=[[1]];for x in a{a=[];}}"),
    ("NX-E1105", "for", "fn Main(){var a=[1];for edit x in a{Print(Len(a));}}"),
    ("NX-E1105", "match", "fn Main(){var o=Some([1]);match o{Some(x)=>{o=None;Print(x);},None=>{}}}"),
    ("NX-E1105", "match", "fn Main(){var o=Some([1]);match edit o{Some(edit x)=>{Print(o);},None=>{}}}"),
    ("NX-E1105", "closure", "fn Main(){var a=[1];let f=fn(){Print(a);};Push(edit a,1);f();}"),
    ("NX-E1105", "closure", "fn Main(){var n=1;var f=fn [edit n](){n+=1;};Print(n);edit f();}"),
    ("NX-E1105", "argumento", "fn G(a:edit Array<I64>)->I64{return 1;} fn F(a:view Array<I64>,n:view I64){} fn Main(){var a=[1];F(a,G(edit a));}"),
    ("NX-E1105", "argumento", "fn F(a:view Array<I64>,b:move Array<I64>){} fn Main(){let a=[1];F(a,move a);}"),
    ("NX-E0111", "modifica", "fn F(a:edit I64){} fn Main(){var x=1;F(x);}"),
    ("NX-E1107", "edit", "struct S{x:I64} extend S{fn M(self:edit){self.x=1;}} fn Main(){var s=S(1);s.M();}"),
    ("NX-E1107", "edit", "fn Main(){var n=1;var f=fn [edit n](){n+=1;};f();}"),
    ("NX-E1104", "closure", "fn F()->I64{var a=[1];let f=fn(){Print(a);};let g=[f];return 1;} fn Main(){}"),
    ("NX-E1110", "generador", "gen fn G(a:view Array<I64>)->I64{yield 1;} fn Main(){}"),
    ("NX-E1101", "no lo captura", "fn Main(){let a=1;let b=2;let f=fn [copy a]()->I64{return a+b;};}"),
    // Tipos propios, genéricos y traits.
    ("NX-E1402", "no tiene un campo", "struct S{x:I64} fn Main(){let s=S(1);Print(s.y);}"),
    ("NX-E1403", "mostrar", "struct S{x:I64} fn Main(){Print(S(1));}"),
    ("NX-E1403", "comparar", "struct S{x:I64} fn Main(){Print(S(1)==S(1));}"),
    ("NX-E1403", "derivar", "@derive(Format)struct S{r:MockResource} fn Main(){}"),
    ("NX-E1403", "comparar", "fn F<T>(a:view T,b:view T)->Bool{return a==b;} fn Main(){}"),
    ("NX-E1403", "comparar", "struct S{x:I64} fn Main(){Print([S(1)].Contains(S(1)));}"),
    ("NX-E1502", "falta el método", "trait A{fn M(self:view);} struct S{} impl A for S{} fn Main(){}"),
    ("NX-E1501", "no implementa", "trait A{fn M(self:view);} fn F<T:A>(x:view T){} fn Main(){F(1);}"),
    ("NX-E1502", "no coincide", "trait A{fn M(self:view)->I64;} struct S{} impl A for S{fn M(self:view){}} fn Main(){}"),
    ("NX-E1322", "ya tiene un método", "struct S{} extend S{fn M(self:view){}} extend S{fn M(self:view){}} fn Main(){}"),
    ("NX-E1323", "tamaño infinito", "struct S{s:Option<S>} fn Main(){}"),
    ("NX-E1323", "cada vez más grandes", "struct L<T>{x:Array<L<L<T>>>} fn Main(){}"),
    ("NX-E0003", "demasiado grande", "fn F<T:Copy>(x:view T,n:view I64){if n>0{F([x],n-1);}} fn Main(){F(1,2);}"),
    ("NX-E1105", "solo mira", "struct S{o:Option<Array<I64>>} fn Main(){let s=S(Some([1]));match (s.o){Some(move x)=>{},None=>{}}}"),
    ("NX-E1110", "generador", "gen fn G<F:Call()->I64>(f:move F)->I64{yield f();} fn Main(){var a=[1];for x in G(fn(){return a[0];}){Print(x);}}"),
    ("NX-E1323", "ella misma", "const a:I64=comptime a+1; fn Main(){Print(a);}"),
    ("NX-E1304", "None", "fn Main(){let o=Some(1);match o{Some(x)=>{}}}"),
    ("NX-E1304", "Some(Some(false))", "fn Main(){let o=Some(Some(true));match o{None=>{},Some(None)=>{},Some(Some(true))=>{}}}"),
    ("NX-E1304", "_", "fn Main(){match 3{1=>{},2=>{}}}"),
    ("NX-E1304", "Some", "fn Main(){let o=Some(1);match o{Some(x) if x>1=>{},None=>{}}}"),
    ("NX-E1325", "datos", "enum E{A(I64,I64)} fn Main(){match E.A(1,2){E.A(x)=>{}}}"),
    ("NX-E1302", "entregar un valor", "fn Main(){let x=if true then {Print(1);} else 2;}"),
    ("NX-E0102", "errores", "fn F()->Result<I64,String>{return Ok(1);} fn Main()->Result<(),I64>{F()?;return Ok(());}"),
    ("NX-E0115", "devolver", "fn F()->Option<I64>{return None;} fn Main(){F()?;}"),
    ("NX-E0415", "no_io", "fn F() with no_io {Print(1);} fn Main(){F();}"),
    ("NX-E0412", "no_alloc", "fn G()->String{return \"{1}\";} fn F() with no_alloc {Print(G());} fn Main(){F();}"),
    ("NX-E1308", "privado", "use std.fs; fn Main(){fs.Done(1);}"),
    ("NX-E0104", "dos veces", "enum E{A(I64,I64)} fn Main(){match E.A(1,2){E.A(x,x)=>{}}}"),
    // De la revisión.
    ("NX-E1105", "closure", "fn P(n:view I64){let r=MockOpen(n);let f=fn[view r](){Inspect(r);};if n==0{Drop(f);}else{Drop(r);f();}} fn Main(){P(1);}"),
    ("NX-E1105", "closure", "fn P(n:view I64){var a=[1];let f=fn[view a](){Print(a);};while n>9{Drop(f);break;}Push(edit a,2);f();} fn Main(){P(1);}"),
    ("NX-E1105", "match", "fn Main(){var o=Some(\"a\");match o{Some(x)=>{o=None;Print(x);},None=>{}}}"),
    ("NX-E1105", "otra vez|otro argumento", "struct S{a:Array<I64>} fn F(a:edit Array<I64>,b:edit S){} fn Main(){var s=S([1]);F(edit s.a,edit s);}"),
    ("NX-E0003", "demasiado grande", "struct Par<A,B>{a:A;b:B} fn F<T:Copy>(x:view T,n:view I64){if n>0{F(Par(x,x),n-1);}} fn Main(){F(1,3);}"),
    ("NX-E0105", "constante", "const L:Array<I64>=comptime [1];fn Main(){edit L.Push(2);}"),
    ("NX-E1502", "no coincide", "trait A{fn M(self:view)->I64;} struct C<T>{x:T} impl<T> A for C<T>{fn M(self:view)->Bool{return true;}} fn Main(){}"),
    ("NX-E0104", "ya está declarada", "fn Main(){let x=1;let x=2;Print(x);}"),
    ("NX-E1403", "porque lleva dentro `P`", "struct P{x:I64} fn Main(){Print([P(1)]);}"),
    ("NX-E1304", "no contempla", "fn Main(){let x=\"a\";match x{\"a\"=>{},\"b\"=>{}}}"),
    ("NX-E0415", "no_io", "fn G(r:move MockResource) with no_io {} fn Main(){G(MockOpen(2));}"),
];

const GOOD: &[&str] = &[
    "fn Main(){let y=1;{let y=2;Print(y);}Print(y);let _=1;let _=2;}",
    "enum E{A,B} struct M{e:E} extend M{fn P(self:edit){match self.e{E.A=>{self.e=E.B;},E.B=>{self.e=E.A;}}}} fn Main(){}",
    "fn F(r:move MockResource){} fn Main(){let r=MockOpen(1);while true{F(move r);break;}}",
    "fn F(r:move MockResource){} fn Main(){var r=MockOpen(1);for i in 0..<3{F(move r);r=MockOpen(i);}}",
    "fn F(b:view Bool)->I64{if b{return 1;}else{return 2;}} fn Main(){Print(F(true));}",
    "fn F()->I64{while true{} } fn Main(){}",
    "fn Main(){var a=[1];Push(edit a,Len(a));a[0]+=a[1];a[Len(a)-1]=a[0]+Len(a);var x=1;x+=x;}",
    "struct S{a:Array<I64>;b:Array<I64>} fn F(a:edit Array<I64>,b:view Array<I64>){} fn Main(){var s=S([1],[2]);F(edit s.a,s.b);}",
    "fn Main(){var a=[1];{let f=fn(){Print(a);};f();}Push(edit a,1);}",
    "fn Main(){var a=[1];let f=fn(){Print(a);};f();Drop(f);Push(edit a,1);}",
    "fn F()->Array<I64>{var a=[1];return a;} fn Main(){Print(F());}",
    "fn F()->MockResource{let r=MockOpen(1);return r;} fn Main(){Inspect(F());}",
    "fn F(n:view I64)->I64{return match n{0=>{return 5;},_=>{value:1;}};} fn Main(){Print(F(0));}",
    "@derive(PartialEq)struct S{x:I64} fn Main(){Print([S(1)].Contains(S(1)));}",
    "struct Nodo{hijos:Array<Nodo>} fn Main(){let n=Nodo([Nodo([])]);Print(Len(n.hijos));}",
    "fn F() with no_alloc,no_io {var x=1;x+=1;} fn Main(){F();}",
    "fn F(a:view I64=3,b:view I64=4)->I64{return a*b;} fn Main(){Print(F(b:2));}",
    "fn Main()->Result<(),String>{return Err(\"x\");}",
    // Un contrato en un programa con un generador que guarda un recurso y un texto.
    "struct R{n:I64} impl Resource for R{fn Close(self:edit){Print(self.n);}} gen fn T(n:view I64)->I64{let r=R(n);let s=\"v{n}\";yield n;Print(s);} fn A()->I64 with no_io{return 1;} fn Main(){for x in T(A()){Print(x);break;}}",
    "fn move_(){} fn Main(){let view=1;let edit=2;let value=view+edit;Print(value);}",
];

#[test]
fn wrong_programs_are_rejected() {
    let mut out = vec![];
    for (code, part, src) in BAD {
        let e = errors(src);
        if !e.iter().any(|(c, m)| c == code && part.split('|').any(|p| m.contains(p))) { out.push(format!("{src}\n  esperaba {code} {part}\n  hay {e:?}")); }
    }
    assert!(out.is_empty(), "{}", out.join("\n"));
}

#[test]
fn right_programs_are_accepted() {
    let bad: Vec<_> = GOOD.iter().map(|s| (s, errors(s))).filter(|x| !x.1.is_empty()).map(|(s, e)| format!("{s}\n  {e:?}")).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Los programas incorrectos del repositorio se rechazan. `nested_resource.n` dejó de serlo: el
/// prototipo no sabía guardar recursos en un Array; ahora cada uno se cierra una vez, del último
/// al primero (tests/programas/recursos_array.n).
#[test]
fn fail_corpus_is_rejected() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../corpus/fail");
    let mut n = 0;
    for p in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
        let src = std::fs::read_to_string(&p).unwrap();
        assert_eq!(errors(&src).is_empty(), p.ends_with("nested_resource.n"), "{}", p.display());
        n += 1;
    }
    assert_eq!(n, 10);
}

/// La marca de UTF-8 que añade Windows se salta al principio de cada archivo, y las posiciones no cambian.
#[test]
fn utf8_mark_is_skipped() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("marca");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("programa.n");
    let place = |main: &str, module: &str| {
        std::fs::write(dir.join("aparte.n"), module).unwrap();
        compile(path.to_str().unwrap(), main, true).err().map(|(files, e)| nexo::diag::json(&files, &e[0]))
    };
    let main = "mod aparte;\nfn Main(){Print(aparte.Doble(4));}";
    let module = "pub fn Doble(x:view I64)->I64{return x*2;}";
    let mark = |s: &str| format!("\u{feff}{s}");
    assert_eq!(place(&mark(main), &mark(module)), None);
    // Un error en la primera línea, en el programa y en el módulo.
    for (a, b) in [("fn Main(){Print(y);}", module), (main, "pub fn Doble(x:view I64)->I64{return y;}")] {
        let plain = place(a, b);
        assert!(plain.is_some());
        assert_eq!(place(&mark(a), &mark(b)), plain);
    }
    // En otro sitio, o repetida, sigue siendo un carácter no válido.
    assert!(place("fn Main(){\u{feff}}", module).unwrap().contains("NX-E0001"));
    assert!(place(&mark(&mark("fn Main(){}")), module).unwrap().contains("NX-E0001"));
}

/// Ningún recorte ni cambio de un programa hace caer al compilador.
#[test]
fn broken_text_never_crashes() {
    let run = |s: String| { std::thread::Builder::new().stack_size(1 << 28).spawn(move || { let _ = compile("x.n", &s, true); }).unwrap().join().is_ok() };
    let mut seed = 7u64;
    let mut next = move |n: usize| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as usize % n.max(1) };
    let bits = ["move ", "edit ", "(", ")", "{", "}", "?", ";", "[", "]", " x ", "1", "None", ".", ",", "match ", "if ", "return ", "\"", "<", "=", " self ", "value: ", "fn(){}"];
    let sources: Vec<String> = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programas")).unwrap().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "n")).map(|p| std::fs::read_to_string(p).unwrap()).chain(GOOD.iter().map(|s| s.to_string())).chain(BAD.iter().map(|s| s.2.to_string())).collect();
    for i in 0..3000 {
        let mut s = sources[if i % 3 == 0 { next(5.min(sources.len())) } else { next(sources.len()) }].clone();
        for _ in 0..1 + next(3) {
            let mut at = next(s.len());
            while !s.is_char_boundary(at) { at -= 1; }
            let mut to = (at + next(12)).min(s.len());
            while !s.is_char_boundary(to) { to += 1; }
            s.replace_range(at..to, if next(3) == 0 { "" } else { bits[next(bits.len())] });
        }
        assert!(run(s.clone()), "el compilador se cae con:\n{s}");
    }
}
