# Guía corta de Nexo

Nexo es un lenguaje con tipos, sin recolector de basura y con mensajes de error que dicen cómo arreglar el
código. El mismo programa se puede ejecutar al momento o convertir en un ejecutable.

## Empezar

Guarda esto como `hola.n`:

```nexo
fn Main() {
    let nombre = "Ana";
    Print("Hola, {nombre}");
}
```
```salida
Hola, Ana
```

| Orden | Qué hace |
|---|---|
| `nexo run hola.n` | Lo ejecuta. Lo que escribas detrás son los argumentos del programa |
| `nexo check hola.n` | Solo busca errores. Con `--costs` dice también dónde reserva memoria cada función, con `--trust`, en qué se confía sin comprobarlo, y con `--expand`, qué código escribe cada `@derive` |
| `nexo repl` | Abre la consola: escribes código y ves el resultado, como en «Probar cosas en la consola» |
| `nexo fmt hola.n` | Le da la forma oficial, sin cambiar lo que hace |
| `nexo test` | Ejecuta las pruebas de la carpeta, como en «Probar tu código» |
| `nexo doc std.json` | Enseña cómo se usa algo, como en «Leer la documentación» |
| `nexo explain NX-E0105` | Qué significa ese error, un programa que lo da y el mismo arreglado. Sin código, la lista de todos; con `--json`, para otro programa. Es lo que hay en `ERRORES.md` |
| `nexo build hola.n -o hola` | Crea un ejecutable, o con `--python` un módulo para Python. Solo necesita un compilador de C con `--python`, `--cpu` o librerías de C, en un Mac con Intel y, fuera de Linux x86-64, sin `--debug`; en Windows valen las Build Tools de Visual Studio |
| `nexo build hola.n --debug` | Lo mismo sin optimizar: para probar mientras escribes. En un programa grande solo se vuelve a compilar lo que ha cambiado |
| `--times`, con `check` o `build` | Añade cuánto ha tardado cada parte y la memoria usada |

Vale en Linux, Windows y macOS. Las versiones más viejas en que está comprobado están en `CONTRATO.md`, en «Versiones mínimas».

`run` es cómodo para probar. Para trabajos pesados usa `build`: el ejecutable va muchas veces más rápido.

Cada hilo de un ejecutable reserva 256 MB de direcciones para su pila, aunque solo ocupe lo que usa. Donde ese espacio esté limitado,
`nexo build --stack 16` pide 16 MB, y `--stack 512K`, el mínimo, medio. La cuarta parte, hasta 8 MB, se guarda para la biblioteca de C: el programa falla con
«se agotó la pila de llamadas» antes de llegar a ella. Con tan poca, no guardes `Array` grandes en variables.

`nexo build --cpu x86-64-v3` aprovecha las instrucciones de ese procesador (AVX2, en este caso), y las cuentas dan lo mismo. Los nombres son los del
compilador de C; `native` es el de este equipo. El ejecutable no vale en un procesador anterior: si le falta SSE4.2, AVX2 o AVX-512, lo dice al empezar.

El mismo código da el mismo ejecutable con `--no-hot`, también en otro equipo, si `nexo` es el mismo (y el compilador de C, si hace falta) y se compila desde la misma carpeta o con rutas
relativas. Un ejecutable lleva dentro los nombres de sus archivos, para decir dónde falla: si se piden con la ruta entera, `--map-path /home/yo/juego=juego` los guarda como `juego/…`, también los de sus dependencias.

`nexo build --debug` parte un programa grande, compila las partes a la vez y las guarda para la próxima en la carpeta de caché
de tu usuario (`~/.cache/nexo`, o `%LOCALAPPDATA%\nexo\cache` en Windows). Ocupa hasta 1 GB y puedes borrarla cuando quieras.
`NEXO_CACHE` dice otra carpeta, o `no` para no guardar nada. Sin `--debug` se compila entero cada vez, porque así el ejecutable
sale más rápido.

## Valores y texto

`let` no cambia; `var` sí. El tipo se deduce, salvo en una lista vacía, donde hay que escribirlo.

```nexo
fn Main() {
    let precio = 19.5;
    var unidades = 2;
    unidades += 1;
    let compras: List<String> = [];
    Print("Total: {precio * F64(unidades)}");
    Print("Compras: {compras.Len()}");
    if unidades > 2 and precio < 20.0 {
        Print("Envío gratis");
    } else {
        Print("Envío aparte");
    }
}
```
```salida
Total: 58.5
Compras: 0
Envío gratis
```

- Los enteros son `I64` y los decimales `F64`. No se mezclan solos: se convierte con `F64(n)` o `I64(x)`. Un decimal lleva punto, exponente o
  los dos: `0.5`, `1e-6`, `6.02e23`. `1e3` es `1000.0`, no un entero.
- Un entero que se desborda, un índice fuera de rango o dividir por cero paran el programa y dicen la línea.
- Dentro de un texto, `{...}` admite cualquier expresión, también otra llamada con sus comillas. Las llaves normales se
  escriben dobles: `{{` y `}}`.
- Los textos se unen con `"{a}{b}"`, no con `+`. Para ir alargando uno, `edit t.Append(x)`. Un texto ocupa una sola
  línea: usa `\n`, o `text.Join(["una", "dos"], "\n")`.

Métodos de texto: `Trim`, `Split`, `Lines`, `Words`, `Contains`, `StartsWith`, `EndsWith`, `IndexOf`, `Replace`,
`ToUpper`, `ToLower`, `PadStart`, `PadEnd`, `Repeat`, `RemovePrefix`, `RemoveSuffix`, `IsEmpty`, `Append`, `Graphemes`,
`ToBytes`. Están todos en `std/prelude.n`.

**Memoria.** Un trozo de más de 23 bytes comparte la memoria del texto del que sale, y la mantiene entera mientras exista:

| Qué da | Memoria |
|---|---|
| Asignarlo o pasarlo a otro sitio, y lo que no cambia nada, como `ToUpper` de algo ya en mayúsculas | La misma |
| `Trim`, `TrimStart`, `TrimEnd`, `SliceBytes`, `RemovePrefix`, `RemoveSuffix`, y cada texto de `Split`, `Lines`, `Words` y `fs.ReadLines` | La del texto entero |
| `Replace`, `Repeat`, `PadStart`, `ToText`, y `ToUpper` y `ToLower` si cambian algo | Suya |
| `"{a}{b}"` y `PadEnd` | Suya, o la del primero si detrás de él sobraba sitio |
| Cualquiera de 23 bytes o menos | Dentro del propio valor: no mantiene nada |

Para guardar mucho tiempo un trozo de algo grande, guarda lo que devuelve `Compact()`: `trozo = trozo.Compact();`. Su memoria no pasa nunca del doble de sus
bytes y 64, así que suelta la del texto grande. Desde una prueba se puede comprobar: `test.StorageOf` dice qué búfer tiene un texto y si sigue ocupado.

**Letras.** `Graphemes()` da las letras de un texto, cada una como otro texto, y así se comparan con `==` y `<`. No hay
`'a'`.

```nexo
use std.text;

fn Main() {
    let fecha = "año,mes";
    var comas = 0;
    for letra in fecha.Graphemes() {
        if letra == "," {
            comas += 1;
        }
    }
    var letras = fecha.Graphemes();
    edit letras.Reverse();
    Print("{comas} {text.Join(letras, "")} {letras.Len()} {letras[0]}");
    let hora = "12:30";
    let i = hora.IndexOf(":").Or(0);
    Print(hora.SliceBytes(i + 1, hora.ByteLen()).Or(""));
}
```
```salida
1 sem,oña 7 s
30
```

Hay tres maneras de contar, y solo coinciden en un texto sin acentos ni emojis:

| | Qué cuenta | «👍🏽» |
|---|---|---|
| `Graphemes()` | Lo que se ve como una letra, según Unicode 18. Un acento suelto, una bandera o un emoji con su color van enteros | 1 |
| `Scalars()`, `ScalarLen()` | Los caracteres de Unicode, como números. `text.FromScalars([241])` es la vuelta | 2 |
| `ToBytes()`, `ByteLen()` | Los bytes en UTF-8. `IndexOf` y `SliceBytes(desde, hasta)` cuentan así | 8 |

`Graphemes()` hace una lista: pídela una vez y guárdala, no dentro de un bucle.

**Leer un formato propio.** Para recorrer un texto letra a letra no lo pases a una lista ni cortes trozos: `t.ByteAt(i)` da un byte sin copiar nada,
y `text.NumberAt(t, i)`, el número que empieza ahí y dónde acaba (`End`). `Int` es `Some` si es un entero.

```nexo
use std.text;

fn Main() -> Result<(), I64> {
    let linea = "x=12.5;y=-3;";
    var i = 0;
    while i < linea.ByteLen() {
        if linea.ByteAt(i) == 61 {
            let n = text.NumberAt(linea, i + 1)?;
            Print("{n.Value} {n.Int}");
            i = n.End;
        } else {
            i += 1;
        }
    }
    return Ok(());
}
```
```salida
12.5 None
-3.0 Some(-3)
```

`t.IndexOfByte(10, i)` busca un byte desde ahí, `text.ScalarAt(t, i)` da el carácter que empieza en un byte y dónde acaba, y `t.IsBoundary(i)` dice si ahí se
puede cortar. Para escribir bytes, `edit datos.AppendText(t, i, j)` añade los de un trozo de texto sin nada en medio, y
`edit datos.AppendScalar(241)`, los de un carácter.

**Números escritos de otras maneras.** `parse.F64` y `parse.F32` admiten `12`, `-12.5` y `1.5e3`; `parse.LooseF64`, además, `+2.5`, `.25` y `1.`. `parse.F32`
redondea una sola vez: leer un F64 y pasarlo a F32 a veces da el de al lado. `text.ReadF64` y `text.ReadF32` leen en medio de un texto y dicen todo
lo que se sabe: dónde acaba, si lleva signo y si no cabe o se ha perdido algo por ser muy pequeño. Si se les pide, admiten también `0x1.8p+1`, `inf` y `nan`.
Para escribirlos, `text.Fixed` fija los decimales, y `text.General`, las cifras que cuentan, como el `%.9g` de C.

```nexo
use std.parse;
use std.text;

fn Main() -> Result<(), I64> {
    let ancho = text.ReadF64("ancho: .5em", 7, loose: true)?;
    Print("{ancho.Value} {ancho.End} {ancho.Range}");
    Print(text.ReadF32("1e-50")?);
    Print("{parse.F32("0.1")?} {text.General(0.1, 17)} {text.General(1200000.0, 3)} {text.Fixed(2.5, 2)}");
    return Ok(());
}
```
```salida
0.5 9 Range.Inside
Reading(Value: 0.0, End: 5, Range: Range.Below, Negative: false)
0.1 0.10000000000000001 1.2e+06 2.50
```

**Datos que no son texto.** `Bytes` es una lista de números de 0 a 255, `List<U8>`, con todo lo de una lista: `datos[i]`,
`datos[0..<4]`, `for`, `Push`, `==`. `fs.ReadBytes` y `fs.WriteBytes` leen y escriben un archivo cualquiera. De bytes a texto
se pasa con `ToText()`, que da un error si no son UTF-8.

```nexo
fn Main() {
    let datos = "año".ToBytes();
    Print("{datos} {datos.ToText()}");
    let cabecera: Bytes = [137, 80, 78, 71];
    Print("{cabecera[1..<4].ToText()} {cabecera.ToText()}");
}
```
```salida
[97, 195, 177, 111] Ok(año)
Ok(PNG) Err(-9120)
```

## Leer, cambiar o quedarse con un valor

Cada parámetro dice qué hace con lo que recibe: `view` lo lee, `edit` lo cambia y `move` se lo queda. Al llamar
a algo que cambia un valor se escribe `edit`, y así se ve en el código quién puede tocar qué.

```nexo
fn Doblar(numeros: edit List<I64>) {
    for i in 0..<numeros.Len() {
        numeros[i] *= 2;
    }
}

fn Main() {
    var numeros = [3, 1, 2];
    Doblar(edit numeros);
    edit numeros.Push(5);
    edit numeros.Sort();
    let copia = numeros;
    edit numeros.Clear();
    Print(copia);
    for n in copia {
        Print(n);
    }
}
```
```salida
[2, 4, 5, 6]
2
4
5
6
```

Asignar copia el valor: `copia` no cambia aunque `numeros` se vacíe. `0..<3` va del 0 al 2 y `1..=3`, del 1 al 3.

- `edit` vale para una llamada. Si detrás viene otra, va entre paréntesis: `(edit xs.Pop()).Or(0)`.
- Lo que se pasa con `edit` no puede ir otra vez en la misma llamada: guarda antes una copia, `let id = arbol.raiz;`.
- Si ya sabes cuántos elementos vas a añadir, `edit xs.Reserve(n)` pide el sitio de una vez, y `edit xs.TryReserve(n)?`, igual, pero sin memoria da un error en vez de parar el programa. `core.FillList(0, n)` da una lista con `n` ceros y
  `core.MakeList(n, f)`, con lo que dé `f` para cada posición.
- `Swap(edit xs, i, j)` cambia dos elementos de sitio y `Replace(edit x, nuevo)` deja uno nuevo y te da el que había.
- Copiar cuesta lo que ocupa el valor. Recibir con `view` no copia nada; `let rama = arbol.hijos[0];` copia la rama entera.

### Transformar, elegir y ordenar

```nexo
struct Persona {
    nombre: String;
    edad: I64;
}

fn Main() {
    var gente = [Persona("Eva", 30), Persona("Ana", 25), Persona("Luis", 41)];
    let mayores = gente.Filter(fn(p: view) {
        return p.edad >= 30;
    });
    Print(mayores.Map(fn(p: view) {
        return "{p.nombre} ({p.edad})";
    }));
    edit gente.SortBy(fn(p: view) {
        return p.nombre;
    });
    Print(gente[0].nombre);
    edit gente.SortBy(fn(p: view) {
        return p.edad;
    }, descending: true);
    Print(gente[0].nombre);
}
```
```salida
[Eva (30), Luis (41)]
Ana
Luis
```

- `Map` y `Filter` dan una lista nueva y no tocan la original. Su función solo mira: para ir sumando o cambiar algo de fuera, un `for`.
- `Sort` y `SortBy` ordenan la lista donde está, y los que empatan quedan como estaban. Para ordenar por dos cosas, la
  clave es una lista, `return [p.edad, p.altura];`, o se ordena dos veces, primero por la que menos manda.
- `edit xs.EditTwo(i, j, fn(a: edit, b: edit) { … })` cambia dos elementos a la vez, donde están y sin copiarlos.
- `edit xs.EditParts(0, 3, 6, 9, fn(a: edit, b: edit) { … })` hace lo mismo con dos partes, aquí del 0 al 2 y del 6 al 8: dos filas de una matriz, por
  ejemplo. Si se pisan o alguna se sale da `false`, sin llamar a la función.
- En una función escrita dentro de una llamada se puede dejar el tipo, `p: view`, pero no el modo.

## Funciones

Un argumento se puede dar por su nombre, y un parámetro puede llevar un valor por defecto. Una función que recibe otra
lo dice con un parámetro de tipo: `Call` si solo la llama, `CallMut` si además le deja cambiar lo que capturó y `CallOnce` si la llama una
vez y se la queda. Detrás va qué exige de ella: `with {call(unrestricted)}` es que no exige nada.

```nexo
fn Repetir(texto: view String, veces: view I64 = 2) -> String {
    return texto.Repeat(veces);
}

fn Contar<F: Call(view I64) -> Bool with {call(unrestricted)}>(xs: view List<I64>, vale: view F) -> I64 {
    var n = 0;
    for x in xs {
        if vale(x) {
            n += 1;
        }
    }
    return n;
}

fn Main() {
    Print("{Repetir("a")} {Repetir("b", veces: 3)}");
    let tope = 2;
    Print(Contar([1, 2, 3, 4], fn(x: view I64) -> Bool {
        return x > tope;
    }));
    var total = 0;
    let sumar = fn [edit total](x: view I64) {
        total += x;
    };
    edit sumar(5);
    edit sumar(6);
    Drop(sumar);
    Print(total);
}
```
```salida
aa bbb
2
11
```

Una closure lee lo de fuera sin decir nada. Para cambiarlo lo lista todo delante, `fn [edit total, view tope](…)`, y se llama con
`edit`. Mientras exista tiene prestado lo que captura: suéltala con `Drop`, o créala en la misma llamada que la usa, si quien
la recibe la pide con `view` o `move`. Con `copy` o `move` se queda su propio valor, y así puede guardarse en un struct, `Boton<F>`, o entregarse con `move`. Una que es
campo se llama con paréntesis: `(boton.accion)(3)`. Una función devuelve otra con
`dyn`: `fn Sumador(n: view I64) -> dyn (Call(view I64) -> I64 with {call(unrestricted)})`, y dentro `return fn [copy n](x: view I64) -> I64 { … };`.

Una closure que entrega lo que capturó, con `move` o con `Drop`, sirve para una sola llamada y se escribe `move f(…)`. Quien
la recibe la pide con `CallOnce`, y con eso le vale cualquiera:

```nexo
fn ConAviso<F: CallOnce() -> List<String> with {call(unrestricted)}>(nombre: view String, hacer: move F) -> List<String> {
    Print("empieza {nombre}");
    return move hacer();
}

fn Main() {
    let nombres = ["Ana", "Luis"];
    let lista = ConAviso("la lista", fn [move nombres]() -> List<String> {
        edit nombres.Push("Eva");
        return move nombres;
    });
    Print(lista);
}
```
```salida
empieza la lista
[Ana, Luis, Eva]
```

### Devolver y guardar algo prestado

Una closure con `view` o `edit`, y un trabajo `async` que recibe algo con `view`, tienen prestada una variable. Se pueden guardar en
un `Option`, un struct, una lista o un mapa, y sacarlos después, mientras exista lo que tienen prestado. Hasta entonces esa
variable no se cambia ni se entrega. Si algo podría durar más que ella, el programa no compila (NX-E1104, NX-E1205).

Quien llama a una función solo ve su firma, así que la firma lo dice, detrás de lo que devuelve y antes de `with`:

- `from(x)`: el resultado lleva dentro algo prestado de `x`, o lo que `x` ya tenía prestado. Varios: `from(x, y)`.
- `retains(x, in: lista)`: `lista` se queda con lo que `x` tenía prestado.
- `result_from(x)`: en una función `async`, lo que da al acabar.

```nexo
struct Boton<F> {
    texto: String;
    accion: F;
}

fn Crear<F>(texto: view String, accion: move F) -> Boton<F> from(accion) {
    return Boton(texto, move accion);
}

fn Poner<F>(barra: edit List<Boton<F>>, boton: move Boton<F>) retains(boton, in: barra) {
    edit barra.Push(move boton);
}

fn Main() {
    let notas = ["pan", "leche"];
    let contar = fn(xs: view List<String>, veces: view I64) {
        return fn [view xs, copy veces]() -> I64 {
            return Len(xs) * veces;
        };
    };
    var barra = [Crear("una vez", contar(notas, 1))];
    Poner(edit barra, Crear("dos veces", contar(notas, 2)));
    for b in barra {
        Print("{b.texto}: {(b.accion)()}");
    }
}
```
```salida
una vez: 2
dos veces: 4
```

Un `Slice` es lo mismo: mira elementos que son de otro. Partir unos datos en campos y agrupar por uno de ellos no copia ni un byte.

```nexo
fn Campos(linea: view Slice<U8>) -> List<Slice<U8>> from(linea) {
    var campos: List<Slice<U8>> = [];
    var desde = 0;
    for i in 0..<Len(linea) {
        if linea[i] == 59 {
            Push(edit campos, linea[desde..<i]);
            desde = i + 1;
        }
    }
    Push(edit campos, linea[desde..<Len(linea)]);
    return move campos;
}

fn Main() {
    let lineas = ["cu;10".ToBytes(), "mx;4".ToBytes(), "cu;5".ToBytes()];
    var veces = NewMap<Slice<U8>, I64>();
    for linea in lineas {
        let pais = Campos(linea)[0];
        edit veces.Set(pais, veces.GetOr(pais, 0) + 1);
    }
    for x in veces.Entries() {
        Print("{x.Key.ToText().Or("?")}: {x.Value}");
    }
}
```
```salida
cu: 2
mx: 1
```

- Solo hace falta donde puede haber algo prestado: un tipo cualquiera, `T`, un `Slice` o un `Future`. Con `I64` o `String`, nada.
  Si falta, el error dice la cláusula entera (NX-E1310, NX-E1319), y si no basta, también (NX-E1320).
- En una función privada, `from` se puede callar: se supone que su resultado lleva lo de todos sus parámetros. `retains` no.
- En una closure se sabe por su cuerpo. En la cota de una función que se recibe se escribe igual, con los nombres de sus parámetros
  o `self`: `F: Call(v: move T) -> T from(v)`.
- Un trait y sus `impl` dicen lo mismo. Lo que da un método de un trait puede llevar, sin decirlo, lo que ya tenían prestado los que
  recibe: así un iterador da trozos de lo que mira.
- Si tu función nunca recibe algo que presta, pídelo y no hay que declarar nada: `T: SuspendSafe`.
- Lo que no guarda nada prestado, porque puede durar más que cualquiera: un `Mutex`, un canal, un `dyn`, un generador, el resultado
  de una tarea y una librería de C.

## Tipos propios

```nexo
struct Punto {
    x: F64;
    y: F64;
}

enum Forma {
    Circulo(Punto, F64),
    Caja(ancho: F64, alto: F64)
}

extend Forma {
    fn Area(self: view) -> F64 {
        return match self {
            Forma.Circulo(centro, radio) => {
                value: 3.14 * radio * radio;
            },
            Forma.Caja(ancho, alto) => {
                value: ancho * alto;
            }
        };
    }
}

fn Main() {
    let formas = [Forma.Circulo(Punto(x: 0.0, y: 0.0), 2.0), Forma.Caja(ancho: 3.0, alto: 4.0)];
    for f in formas {
        Print(f.Area());
    }
}
```
```salida
12.56
12.0
```

- `match` obliga a tratar todos los casos. También mira números y textos: `"salir" => { … }`, y `_` para el resto. Un
  nombre suelto recoge el valor: `otro => { … }`.
- Varios casos pueden compartir cuerpo con `or`: `Forma.Circulo(_, r) or Forma.Caja(r, _) => { … }`, `"a" or "e" => { … }`, y también
  dentro, `Some(1 or 2)`. Todos dan los mismos nombres, con el mismo tipo y recibidos igual. Con una condición detrás, si un caso entra y la
  condición dice que no, se prueba el siguiente.
- Cada caso va entre llaves y, si el `match` da un valor, lo entrega con `value:`. Un `if` con valor se escribe
  `if a then 1 else 2`.
- Los datos de una variante pueden llevar nombre, todos o ninguno. Con él se dan en orden o con etiquetas, como los argumentos de una
  función: `Forma.Caja(3.0, alto: 4.0)`. En un `match` van siempre por su orden. El de `Some`, `Ok` y `Err` se llama `v`: `Some(v: 1)`.
- `match` es la única forma de mirar dentro: no hay `if let` ni `while let`. Lo que se examina no se cambia dentro.
- Un struct se crea con todos sus campos, en orden o por su nombre: `Punto(x: 1.0, y: 2.0)`. No llevan valores por defecto.
- Un tipo que se contiene a sí mismo lo hace dentro de una lista: `Suma(List<Expr>)`. Para árboles que se recorren mucho o
  grafos, mejor una arena o una lista de nodos que se nombran por su índice.
- Con `@derive(Format, PartialEq)` delante de un tipo, se puede imprimir y comparar con `==`. `Order` permite
  ordenarlo y `Hash`, usarlo como clave de un mapa.

## Errores y valores que pueden faltar

Una función que puede fallar devuelve `Result`. El `?` detrás de una llamada saca el valor o, si falló, sale de la
función con ese error. Lo que puede no estar es un `Option`: `Some(valor)` o `None`.

```nexo
use std.app;
use std.parse;

fn Edad(escrito: view String) -> Result<I64, app.Error> {
    let edad = parse.I64(escrito.Trim())?;
    if edad < 0 {
        return Err(app.Fail("la edad no puede ser negativa"));
    }
    return Ok(edad);
}

fn Main() {
    Print(Edad(" 42 "));
    Print(Edad("x").Or(18));
    match Edad("-3") {
        Ok(edad) => {
            Print(edad);
        },
        Err(error) => {
            Print(app.Report(error));
        }
    }
    let nombres = ["Ana", "Luis"];
    Print(nombres.Get(5).Or("nadie"));
}
```
```salida
Ok(42)
18
la edad no puede ser negativa
nadie
```

`OrErr` cambia un error por otro, o un `None` por un error, para seguir con `?`: `parse.I64(texto).OrErr(Fallo.NoEsNumero)?`.
`MapErr` lo cambia con una función, que recibe el que había.

Si `Main` devuelve un error, el programa lo explica y termina con código 1, por ejemplo
`error: no existe el archivo o la carpeta: ventas.txt (-9201)`. También termina con 1 si no pudo escribir toda su salida, por
ejemplo porque el disco se llenó.

## Varios archivos

```
// main.n
mod tienda;                          // carga tienda.n, a su lado

use tienda.Articulo;                 // para escribir Articulo sin `tienda.`

fn Main() {
    let a = Articulo("Pan", 120);
    Print("{a.Nombre}: {tienda.Euros(a.Centimos)}");
}
```

```
// tienda.n
mod precios;                         // carga tienda/precios.n
use super.ajustes;                   // un módulo que carga main.n, con `mod ajustes;`

pub struct Articulo {
    pub Nombre: String;
    pub Centimos: I64;
}
pub fn Euros(centimos: view I64) -> String with no_io { … }
```

Solo sale de un módulo lo que lleva `pub`, y en los campos también. Un struct con algún campo privado se crea desde su
módulo: dale una función que lo devuelva. Cada archivo escribe los `use` que necesita. `String`, `List`, `Option`, `Result`,
`Map` y `Print` están siempre. Una función `pub` dice con `with` qué promete: está en «Promesas de una función».

Entre no poner nada y `pub` está **`pub(package)`**: se ve en todos los módulos de este proyecto y en ningún otro que lo use. Va donde va `pub`:

```
pub(package) mod bloque;                       // todo lo de dentro es solo para este proyecto, aunque lleve `pub`
pub(package) fn Mide(x: view Texto) -> I64 { … }   // `with` es opcional: quien la llama la tiene delante
pub struct Pagina {
    pub Titulo: String;
    pub(package) Lineas: List<I64>;            // fuera cuenta como privado
}
```

Algo que se ve no puede nombrar algo que se ve menos: ni en su firma, ni en sus campos, ni como requisito (`NX-E1310`). Y para publicar una
función con un tipo de un módulo privado hay que publicar también el tipo, con `pub use package.modulo.Tipo;`, porque si no, fuera nadie podría
escribirlo. De un `pub(package) mod` no se publica nada con `pub use`: lo que se quiera publicar va en un `mod` a secas.

## Mapas

```nexo
use std.map;

fn Main() {
    var votos = map.New<String, I64>();
    for nombre in ["Ana", "Luis", "Ana"] {
        edit votos.Set(nombre, votos.GetOr(nombre, 0) + 1);
    }
    for e in votos.Entries() {
        Print("{e.Key}: {e.Value}");
    }
    Print(votos.Has("Eva"));

    // Cambiar un valor donde está.
    var porLetra = map.New<String, List<String>>();
    for nombre in ["Ana", "Luis", "Alba"] {
        edit porLetra.EditOr(nombre.Graphemes()[0], [], fn(grupo: edit) {
            edit grupo.Push(nombre);
        });
    }
    Print(porLetra.Get("A"));
}
```
```salida
Ana: 2
Luis: 1
false
Some([Ana, Alba])
```

- Se recorren en el orden en que se añadieron las claves.
- `Get` da una copia. `Edit(clave, fn(v: edit) { … })` cambia el valor en su sitio, sin copiarlo, y dice si estaba la clave;
  `EditOr(clave, inicial, fn(v: edit) { … })` la añade antes si falta. `View` es como `Edit`, para mirar algo grande.
- Mientras se cambia un valor nadie más usa el mapa: dentro de esa función no se puede leer.
- `Visit(fn(clave: view, valor: view) { … })` los recorre sin copiar ninguno; `Entries()` hace una lista con una copia de cada uno.
- `edit m.Reserve(n)` guarda sitio para `n` claves más de una vez, y `edit m.TryReserve(n)?`, igual, pero sin memoria da un error y el mapa sigue entero. Quitar una clave suelta su memoria en ese momento.
- Aguanta claves que manda alguien de fuera, aunque las elija para que choquen entre sí y hacerlo lento. Menos en dos casos: si el tipo de la clave tiene su
  propio `Hash`, depende de cómo lo escribas; y en `PersistentMap`, que con esas claves sí se hace lento. Con datos de fuera, usa ahí `Map` o limita cuántas
  admites.

## Genéricos y traits

Un trait dice qué sabe hacer un tipo. `T: Precio` acepta cualquier tipo que lo cumpla, y varias condiciones se unen con
`and`. Copiar un `T` hay que pedirlo: `T: Copy`.

```nexo
trait Precio {
    fn Base(self: view) -> I64;
    fn ConIva(self: view) -> I64 {
        return self.Base() * 121 / 100;
    }
}

struct Libro {
    precio: I64;
}

impl Precio for Libro {
    fn Base(self: view) -> I64 {
        return self.precio;
    }
}

fn Total<T: Precio>(cosas: view List<T>) -> I64 {
    var suma = 0;
    for c in cosas {
        suma += c.ConIva();
    }
    return suma;
}

fn Mayor<T: Order and Copy>(a: view T, b: view T) -> T {
    return if a < b then b else a;
}

fn Main() {
    Print(Total([Libro(100), Libro(200)]));
    Print(Mayor("pera", "uva"));
}
```
```salida
363
uva
```

Los traits del lenguaje hacen que tus tipos se usen como los demás:

| Trait | Qué permite |
|---|---|
| `Add`, `Sub`, `Mul`, `Div`, `Rem`, `Neg` | `a + b`, `a - b`, `a * b`, `a / b`, `a % b`, `-a` |
| `Index` | `a[i]` |
| `Iterator` | recorrerlo con `for` |
| `PartialEq`, `Order`, `Hash`, `Format` | `==`, `<` y `Sort`, clave de un mapa, texto. `@derive` los escribe por ti |
| `Resource` | hacer algo al cerrarse, como en «Recursos propios» |

```nexo
@derive(Format)
struct Vector {
    x: I64;
    y: I64;
}

impl Add<Vector> for Vector {
    type Output = Vector;
    fn Add(self: view, otro: view Vector) -> Vector {
        return Vector(self.x + otro.x, self.y + otro.y);
    }
}

struct Cuenta {
    n: I64;
}

impl Iterator for Cuenta {
    type Item = I64;
    fn Next(self: edit) -> Option<I64> {
        if self.n == 0 {
            return None;
        }
        self.n -= 1;
        return Some(self.n + 1);
    }
}

fn Main() {
    Print(Vector(1, 2) + Vector(10, 20));
    for n in Cuenta(3) {
        Print(n);
    }
}
```
```salida
Vector(x: 11, y: 22)
3
2
1
```

- El `impl` de un tipo genérico declara sus parámetros: `impl<T: Order> Iterator for Cola<T>`. En `extend Cola<T>` no
  hace falta.
- `type Nodo;` dentro de un trait es un tipo que pone cada `impl`, y se nombra `G.Nodo`. Lo que se le pide va ahí,
  no en un `where`: `type Nodo: Hash and PartialEq and Copy;`.
- Los métodos que `extend` añade a un tipo de otro módulo se activan donde se usan: `use extension mimodulo.I64;`.

### Valores de tipos distintos juntos: `dyn`

Una lista es de un solo tipo. `dyn Trait` es un tipo en el que cabe cualquiera que cumpla ese trait, así que una lista
de `dyn` guarda juntos valores distintos, y cada uno responde lo suyo. `dyn (A and B)` pide las dos cosas, y
`dyn (Call(view I64) -> I64 with {call(unrestricted)})` guarda funciones.

```nexo
trait Pago {
    fn Importe(self: view) -> I64 with no_alloc;
    fn Texto(self: view) -> String {
        return "{self.Importe()} €";
    }
}

struct Efectivo {
    euros: I64;
}

struct Tarjeta {
    euros: I64;
    comision: I64;
}

impl Pago for Efectivo {
    fn Importe(self: view) -> I64 with no_alloc {
        return self.euros;
    }
}

impl Pago for Tarjeta {
    fn Importe(self: view) -> I64 with no_alloc {
        return self.euros + self.comision;
    }
    fn Texto(self: view) -> String {
        return "{self.Importe()} € con tarjeta";
    }
}

fn Total(pagos: view List<dyn Pago>) -> I64 with no_alloc {
    var suma = 0;
    for p in pagos {
        suma += p.Importe();
    }
    return suma;
}

// Con `view`, el valor se mira donde está: ni se copia ni se convierte.
fn Mostrar(p: view dyn Pago) {
    Print(p.Texto());
}

fn Main() {
    var pagos: List<dyn Pago> = [Efectivo(20), Tarjeta(euros: 50, comision: 1)];
    Push(edit pagos, Efectivo(5));
    Print(Total(pagos));
    for p in pagos {
        Mostrar(p);
    }
    let suelto = Tarjeta(8, 2);
    Mostrar(suelto);
    let pasos: List<dyn (Call(view I64) -> I64 with {call(unrestricted)})> = [fn(x: view I64) {
        return x + 1;
    }, fn(x: view I64) {
        return x * 10;
    }];
    var n = 4;
    for paso in pasos {
        n = paso(n);
    }
    Print(n);
}
```
```salida
76
20 €
51 € con tarjeta
5 €
10 € con tarjeta
50
```

- **Hay que decirlo**: `[Efectivo(20), Tarjeta(50, 1)]` sin el tipo escrito es un error. Donde se espera un `dyn` (una
  variable con su tipo, un argumento, un campo, un `return`, `Push`) el valor entra sin más, y con `move` si no se copia.
- **De un `dyn` solo se ve su trait**: ni sus campos ni qué tipo era. Si necesitas saber cuál es, usa un `enum`.
- **Qué traits valen**: los que se pueden usar sin saber el tipo. No, si algún método tiene parámetros de tipo propios,
  recibe o devuelve `Self` aparte de `self`, o no lleva `self`. Los tipos asociados se dicen: `dyn Iterator<Item: I64>`.
  Un método puede ser `async`: `await fuentes[0].Leer()` hace el trabajo del tipo que haya.
- **Capacidades**: `dyn (Pago and Format)` se imprime y `dyn (Pago and Copy)` se copia. Dos `dyn` no se comparan.
- **Memoria**: no reserva. Cada `dyn` ocupa lo que el mayor de los tipos que tu programa guarda en él, así que en una
  lista larga conviene que ninguno sea enorme. Un tipo que lleve dentro un `dyn` del mismo trait lo guarda en una `List`.
- **Promesas**: llamar a un método puede hacer todo lo que el trait no prohíba. Para usarlo en una función con `no_alloc`,
  escribe `with no_alloc` en el método del trait, como `Importe`.

Si todos los elementos son del mismo tipo, `fn F<T: Pago>(xs: view List<T>)` es más rápido y no pierde el tipo.

## Recursos propios

Un tipo con `impl Resource` se cierra solo, una vez, al acabar su ámbito o al soltarlo con `Drop`. Vale para todos sus
valores: si `Close` necesita algo de `T`, pídelo en el tipo, como en `struct Caja<T: Format>`. No se copia: se
presta o se entrega con `move`.

```nexo
struct Tarea {
    nombre: String;
}

impl Resource for Tarea {
    fn Close(self: edit) {
        Print("acaba {self.nombre}");
    }
}

fn Terminar(t: move Tarea) {
    Print("termino {t.nombre}");
}

fn Main() {
    let a = Tarea("a");
    let b = Tarea("b");
    Terminar(move a);
    Print("fin");
}
```
```salida
termino a
acaba a
fin
acaba b
```

## Porciones, enteros y constantes

```nexo
fn Tabla() -> List<I64> {
    var t: List<I64> = [];
    for i in 1..=4 {
        edit t.Push(i * i);
    }
    return t;
}

const cuadrados: List<I64> = comptime Tabla();

fn Main() {
    Print(cuadrados[1..<3]);
    let tope: U8 = 250;
    Print(tope.TryAdd(10));
    Print(tope.WrappingAdd(10));
    Print(tope.SaturatingAdd(10));
    let grande = 300;
    Print("{grande.TryU8()} {grande.WrappingU8()} {grande.SaturatingU8()}");
    let marcas = tope.BitAnd(15).BitOr(U8(1).ShiftLeft(6));
    Print("{marcas} {marcas.BitNot()}");
}
```
```salida
[4, 9]
Err(30)
4
255
Err(30) 44 255
74 181
```

- Una porción es una lista nueva, salvo donde se espera una vista (la sección siguiente). Salirse de la lista para el programa.
- `Try` da un `Result` (el 30 es el código de «no cabe»), `Wrapping` da la vuelta y `Saturating` se queda en el límite. Los tres valen para sumar, restar
  y multiplicar cualquier entero.
- Con el nombre de un tipo detrás, convierten: `n.TryU8()`, `n.WrappingU8()` y `n.SaturatingU8()`. `U8(n)` para el programa si no
  cabe. Un decimal solo tiene `Try`, y pierde lo que va detrás del punto. `core.U8(n)?`, con `use std.core;`, es lo mismo desde un `I64`.
- Los bits son de enteros sin signo: `BitAnd`, `BitOr`, `BitXor`, `BitNot`, `ShiftLeft`, `ShiftRight`, `RotateLeft` y
  `RotateRight`. No hay `&`, `<<` ni `0xFF`. Un `I64` se convierte antes con `U64(n)`. Desplazar tantos bits como tiene el
  número, o más, para el programa; `TryShiftLeft` y `TryShiftRight` dan un error.
- Una constante se calcula al compilar, y se dice siempre con `comptime`: `const tope: I64 = comptime 100;`. Por eso no
  puede leer archivos, escribir ni mirar la hora. Sus datos van hechos en el ejecutable: una lista, un `Map`, un `struct` o un
  `enum` constante, con lo que lleve dentro, se lee donde está. `tabla[i].campo`, `for x in tabla` o `mapa.Has("a")` no la vuelven a crear ni reservan
  memoria. `var mia = tabla;` sí hace una copia, que ya es de quien la pide.

## Tamaño fijo y vistas

`List<T>` crece. `Array<T, length: 3>` lleva siempre tres elementos, dentro del propio valor y sin reservar memoria. `Slice<T>`
no tiene elementos suyos: mira los de una lista, los de un `Array` o una parte de cualquiera de los dos, sin copiarlos.

```nexo
use std.core;

struct Punto {
    nombre: String;
    xyz: Array<F64, length: 3>;
}

fn Suma(xs: view Slice<F64>) -> F64 with no_alloc {
    var total = 0.0;
    for x in xs {
        total += x;
    }
    return total;
}

fn Doblar(xs: edit Slice<F64>) {
    for edit x in xs {
        x *= 2.0;
    }
}

fn Main() {
    var p = Punto("a", [1.0, 2.0, 3.0]);
    p.xyz[0] = 5.0;
    let ceros: Array<I64, length: 4> = core.FillArray(0);
    let cuadrados: Array<I64, length: 4> = core.MakeArray(fn(i: view) {
        return i * i;
    });
    Print("{p.xyz} {Len(p.xyz)} {ceros} {cuadrados}");
    var datos = [1.0, 2.0, 3.0, 4.0];
    Print("{Suma(datos)} {Suma(datos[1..<3])} {Suma(p.xyz)}");
    Doblar(edit datos[2..<4]);
    Print(datos);
    let final: Slice<F64> = datos[2..<4];
    Print("{final[0]} {final.Contains(8.0)}");
}
```
```salida
[5.0, 2.0, 3.0] 3 [0, 0, 0, 0] [0, 1, 4, 9]
10.0 5.0 10.0
[1.0, 2.0, 6.0, 8.0]
6.0 true
```

- **Qué usar.** `List` por defecto. `Array` cuando el tamaño se sabe al escribir el programa: una matriz de 3 por 3, un color, una
  clave. En los parámetros de una función que solo lee o cambia elementos, `Slice`: vale para todo lo demás.
- `[a, b]` es una lista, salvo donde se espera un `Array`. Entonces tiene que llevar justo sus elementos.
- `core.CopyArray(xs)` pasa una lista a un `Array`, o da `None` si no mide lo mismo. `a.ToList()` y `s.ToList()` dan una lista.
- El tamaño puede ser un parámetro: `fn Suma<n: I64>(xs: view Array<I64, length: n>)`. Van dentro del valor, así que caben como mucho
  100000 y copiar un `Array` los copia todos; pásalo con `view`.
- `Sort`, `Reverse`, `Map`, `IndexOf` y los demás que no cambian cuántos hay valen para los tres, y para una parte:
  `edit xs[0..<10].Sort()`.
- Mientras existe una vista no se puede cambiar lo que mira. Acaba con su bloque, o antes con `Drop(s)`.
- Guardada, una vista solo lee, y se copia como un número. Cómo sale de una función: «Devolver y guardar algo prestado».
- Para cambiar los elementos se recibe con `edit`, o se guarda en una variable que se hace con `edit`.

```nexo
fn Prefijos(xs: edit List<I64>, desde: view I64, hasta: view I64) with no_alloc, no_io {
    var s: Slice<I64> = edit xs[desde..<hasta];
    for i in 1..<Len(s) {
        s[i] += s[i - 1];
    }
}

fn Main() {
    var xs = [5, 1, 2, 3, 5];
    Prefijos(edit xs, 1, 4);
    Print(xs);
    var s: Slice<I64> = edit xs[0..<2];
    s[0] = 0;
    Drop(s);
    edit xs.Push(9);
    Print(xs);
}
```
```salida
[5, 1, 3, 6, 5]
[0, 1, 3, 6, 5, 9]
```

`var s: Slice<T> = edit xs[a..<b];` no copia nada: `s[0]` es `xs[a]`. Lleva `var`, el tipo y un rango. Mientras existe:

- `xs` no se usa por otro lado, ni para leer. Tampoco otra parte suya, aunque no se toquen: se usa una sola vista con sus índices, o una
  después de la otra.
- `s` no se duplica. Copiada, guardada en otro sitio o devuelta, solo lee. No cabe en un struct, un `Option` ni una lista.
- De ella sale otra con `edit s[c..<d]`, y `s` espera a que esa acabe.
- No puede haber un `await` ni un `yield`: ciérrala antes con su bloque o con `Drop(s)`.

## Promesas de una función

`with` promete lo que una función no hará, y el compilador lo comprueba también en todo lo que llame.

```nexo
fn Media(xs: view List<F64>) -> F64 with no_alloc, no_io {
    var suma = 0.0;
    for x in xs {
        suma += x;
    }
    return suma / F64(xs.Len());
}

fn Main() {
    Print(Media([1.0, 2.0, 6.0]));
}
```
```salida
3.0
```

En una función genérica, cerrar un `T` o llamar a un método de su trait cuenta como si pudiera hacer de todo: pide `Copy`
o recibe el valor con `view`, y escribe la promesa también en el trait.

| Promesa | Qué no hace |
|---|---|
| `no_alloc` | Reservar memoria. `no_heap_alloc` es lo mismo, pero deja usar una región ya abierta |
| `no_io` | Leer ni escribir fuera del programa |
| `no_block` | Quedarse esperando a algo de fuera, como un archivo, una conexión o quien lee la consola: `Print` tampoco cabe |
| `no_suspend` | Pararse a mitad, como un generador |
| `unrestricted` | No promete nada. Va sola |

**Una función `pub` siempre lleva `with`**, porque quien la usa necesita saber qué puede hacer. Si falta, el error dice lo que la
función cumple hoy. Es una promesa: escribe solo lo que vayas a mantener, y `with unrestricted` si no quieres prometer nada. En una
que no es `pub`, y en los métodos de un trait, es opcional.

**Una función recibida también**, sea `pub` o no quien la recibe. Aquí se dice por operaciones: `call` es llamarla, `create`
crearla con lo que captura, `copy` copiarla y `drop` soltarla. Si es parte de algo `pub`, se dicen las cuatro; si no, basta `call`.

```nexo
fn Sumar<F: Call(view I64) -> I64 with {call(no_alloc, no_io)}>(xs: view List<I64>, valor: view F) -> I64 with no_alloc, no_io {
    var total = 0;
    for x in xs {
        total += valor(x);
    }
    return total;
}

fn Main() {
    let precio = 3;
    Print(Sumar([1, 2, 3], fn(x: view I64) -> I64 {
        return x * precio;
    }));
}
```
```salida
18
```

`Sumar` puede prometer `no_alloc` porque se lo exige a la función que recibe. Si a esa llamada se le da una que imprime o que crea una
lista, el error señala esa función. Con `pub` delante, el contrato de `F` sería
`with {create(unrestricted), copy(unrestricted), call(no_alloc, no_io), drop(unrestricted)}`.

**Una `async` y `pub`** dice las cuatro operaciones de su trabajo: `create` es prepararlo, `resume` hacerlo, `cancel` cancelarlo y
`drop` soltarlo sin empezar.

```
pub async fn Esperar(ms: view I64) with {create(no_alloc), resume(no_io), cancel(unrestricted), drop(unrestricted)} {
    await task.Sleep(ms);
}
```

Prepararla no reserva memoria si se espera o se suelta en la misma función. Sí reserva quien la devuelve, la guarda dentro de otra cosa o la
lanza con `Spawn`, y una que se llama a sí misma.

**Un trabajo recibido sin saber cuál es** lleva su contrato en el tipo, entre paréntesis: `(Future<T> with {…})`, con las mismas cuatro
operaciones. Quien lo da tiene que cumplirlo, y quien lo recibe puede prometer con él.

```nexo
use std.task;

type Pedido = (Future<I64> with {create(unrestricted), resume(no_io), cancel(no_io), drop(no_io)});

async fn Suma(a: view I64, b: view I64) -> I64 {
    await task.Yield();
    return a + b;
}

pub async fn Doble(pedido: move Pedido) -> I64 with {create(unrestricted), resume(no_io), cancel(no_io), drop(no_io)} {
    return 2 * await move pedido;
}

fn Main() {
    Print(task.Run(Doble(Suma(3, 4))));
}
```
```salida
14
```

Hace falta donde no se ve qué trabajo es: en una función `pub`, en el campo de un tipo y en lo que devuelve una función recibida. En una función
privada se puede escribir `Future<T>` a secas, y entonces no se supone nada de él. Si se da uno que promete menos, el error señala cuál y qué hace.

### Dónde reserva memoria cada función

`nexo check programa.n --costs` lo dice sin ejecutar nada, con la línea y a quién se llama hasta llegar.

```nexo
fn Pares(numeros: view List<I64>) -> List<I64> {
    var salida: List<I64> = [];
    for n in numeros {
        if n % 2 == 0 {
            edit salida.Push(n);
        }
    }
    return salida;
}

fn Suma(numeros: view List<I64>) -> I64 {
    var suma = 0;
    for n in numeros {
        suma += n;
    }
    return suma;
}

fn SumaPares(numeros: view List<I64>) -> I64 {
    return Suma(Pares(numeros));
}

fn Main() {
    Print(SumaPares([1, 2, 3, 4]));
}
```

```
$ nexo check media.n --costs
media.n
  1: `Pares` puede reservar en 1 sitio
      5:18 llama a `List<I64>.Push`, que puede ampliar una lista; puede repetirse
      cumple `no_io`, `no_block`, `no_suspend`
  11: `Suma` no reserva memoria (comprobado)
      cumple `no_alloc`, `no_io`, `no_block`, `no_suspend`
  19: `SumaPares` puede reservar en 1 sitio
      20:17 llama a `Pares`, que llama a `List<I64>.Push`, que puede ampliar una lista; puede repetirse
      cumple `no_io`, `no_block`, `no_suspend`
  23: `Main` reserva siempre en 2 sitios
      24:11 llama a `SumaPares`, que llama a `Pares`, que llama a `List<I64>.Push`, que puede ampliar una lista; puede repetirse
      24:31 crea una lista
      cumple `no_suspend`
```

- «Crea una lista», sin más, es seguro: cada vez que se pasa por ahí, reserva. «Puede ampliar» depende de los datos: aquí,
  de si a la lista le queda sitio. «No se sabe» depende de un tipo `T` o de una librería de C.
- «No reserva memoria (comprobado)» vale para todo lo que la función llama. En `cumple` están las promesas que ya podrías
  escribir en su `with`.
- Si una promesa no se cumple, `--costs` enseña el error y también todos los sitios, para arreglarlos de una vez.
- `--filter Suma` enseña solo las funciones con ese texto en el nombre. `--json` lo da para otra herramienta: en
  `functions`, cada sitio lleva `kind`, `calls`, `origin`, `repeats` y `certainty`, que es `verified`, `estimated` o `unknown`.
- Lo que cuesta preparar el mensaje de un fallo no se cuenta.

### En qué se confía sin comprobarlo

Una librería de C, un `unsafe mod` y lo que la biblioteca no hace en Nexo se creen. `nexo check programa.n --trust` lo enseña todo, también lo de los
paquetes que se usan:

```
$ nexo check raices.n --trust
c.n: módulo de confianza, con la librería de C `m`
  1: `Raiz` llama a `sqrt`, de C; se cree que cumple `no_io`, `no_alloc`
      la llama `Main`

De la biblioteca no usa nada que no sea Nexo.
```

- De cada función se dice qué hay detrás, qué se cree de ella y quién la llama. De una de un `unsafe mod` escrita en Nexo, a cuáles llega.
- Sale de lo que el compilador ya ha comprobado: cuenta también lo que se alcanza por una closure, un genérico o un nombre reexportado, y copiar
  y soltar un tipo con `@storage`.
- Con `--json`, `modules` dice de qué paquete es cada módulo, con su versión y la suma de su contenido, y `functions` lleva de cada función `kind`
  (`runtime`, `c` o `trusted`), `symbol`, `signature`, `effects`, `promises`, `reaches` y `used_by`.

## Tablas: por filas o por columnas

Una `Table` es una lista de structs que se guarda de dos maneras. `Aos` pone las filas una detrás de otra, como un
`List`. `Soa` pone cada campo en su propia lista. Se elige en el tipo y el resto del programa no cambia.

```nexo
use std.table.{Soa, Table, TableLayout, UniqueTableView};

struct Particula {
    x: F64;
    vx: F64;
}

fn Avanzar<L: TableLayout>(ps: edit UniqueTableView<Particula, L>, dt: view F64) with no_alloc, no_io {
    for edit p in ps {
        p.x += p.vx * dt;
    }
}

fn Main() {
    var ps = Table<Particula, layout: Soa>.FromValues([Particula(x: 0.0, vx: 1.0), Particula(x: 2.0, vx: -1.0)]);
    edit ps.Push(Particula(x: 5.0, vx: 0.0));
    with ps.PrepareUnique() as v {
        Avanzar(edit v, dt: 0.5);
        v.Row(2).vx = 9.0;
    }
    for p in ps {
        Print("{p.x} {p.vx}");
    }
    Print(ps.Row(0).x);
}
```
```salida
0.5 1.0
1.5 -1.0
5.0 9.0
0.5
```

- `ps.Row(i)` lee la fila `i`. No la cambia: para eso está `edit ps.Set(i, fila)`, o la vista exclusiva.
- `with ps.PrepareUnique() as v { … }` da la tabla entera a `v` hasta el final del bloque. Ahí se cambian campos sueltos
  con `for edit p in v` y `v.Row(i).campo = x`. No reserva memoria, y mientras dura nadie más toca `ps`.
- `v` se pasa con `edit` a quien recibe `edit UniqueTableView<T, L>`. No se copia ni se guarda.
- También hay `Len`, `IsEmpty`, `Push`, `Pop` y `ToList`, y `table.New<T, Soa>()` da una vacía. Las filas tienen que poder copiarse.
- `edit t.Reserve(n)` guarda sitio para `n` filas más de una vez, y `edit t.TryReserve(n)?`, igual, pero sin memoria da un error y las filas siguen como estaban.

**Cuál elegir.** `Soa` si recorres muchas filas mirando pocos campos; `Aos` si usas cada fila entera o saltas de una a
otra. Con un millón de filas de diez campos `F32`, cambiar uno a partir de otro fue entre 4 y 6 veces más rápido por
columnas, en Linux y en Windows. Con mil filas, que caben en la caché, fue 6 veces más rápido en Linux e igual en Windows. Usando los
diez campos la ventaja es menor, y en Windows con mil filas gana `Aos`. Mídelo con tus datos: `medidas/tabla.n` es ese programa.

## Regiones: memoria que acaba con su bloque

`region r(capacity: bytes) { … }` pide un bloque de memoria y lo devuelve entero al salir, sea como sea que se salga. Las
listas que se crean en ella no vuelven a pedir memoria al sistema.

```nexo
use std.memory;
use std.memory.{Region, RegionList};

fn Pares<R: Region>(xs: view List<I64>, using: view R) -> RegionList<I64, R> {
    var out = memory.NewList<I64>(using: using);
    for x in xs {
        if x % 2 == 0 {
            Push(edit out, x);
        }
    }
    return move out;
}

fn Resumen(xs: view List<I64>) -> List<I64> {
    region r(capacity: 4096) {
        var ps = Pares(xs, using: r);
        ps[0] = 100;
        Print("{Len(ps)} pares, quedan {memory.Free(using: r)} bytes");
        return ps.ToList();
    }
}

fn Main() {
    Print(Resumen([1, 2, 3, 4, 5, 6]));
}
```
```salida
3 pares, quedan 4064 bytes
[100, 4, 6]
```

- Una `RegionList` se usa como una `List`: `xs[i]`, `for`, `Len`, `Push`, `Pop`, `Swap`, y se pasa a quien recibe
  `view List<T>`. `memory.CopyList(xs, using: r)` crea una con esos valores.
- **Nada de la región sale de ella**: ni la lista, ni un struct, un error o una closure que la lleve dentro. Es un error al
  compilar (NX-E1104). Lo que sí sale es una copia, `xs.ToList()`, o un número.
- La capacidad es fija. `Push` para el programa si no cabe; `TryPush` da `Err(30)` y `Reserve(n)` dice si caben `n` más.
- Una lista que crece se muda dentro de la región y su sitio viejo no se reutiliza. `Reserve` al principio lo evita.
- `no_alloc` prohíbe también ocupar sitio en una región; `no_heap_alloc` lo permite.
- Un generador no puede abrir una región ni quedarse algo de una.

## Arenas: nodos que se enlazan

Para árboles, grafos y escenas: los nodos viven juntos en una `Arena` y se enlazan con un `Id`. Cuando se borra un
nodo sus `Id` dejan de valer, aunque otro ocupe su sitio.

```nexo
use std.arena;
use std.arena.{Arena, Id};

struct Nodo {
    nombre: String;
    hijos: List<Id<Nodo>>;
}

fn Pintar(nodos: view Arena<Nodo>, id: view Id<Nodo>, nivel: view I64) {
    match nodos.Get(id) {
        Some(n) => {
            Print("{"  ".Repeat(nivel)}{n.nombre}");
            for h in n.hijos {
                Pintar(nodos, h, nivel + 1);
            }
        },
        None => {
            Print("(borrado)");
        }
    }
}

fn Main() {
    var nodos = arena.New<Nodo>();
    let puerta = edit nodos.Insert(Nodo("puerta", []));
    let mesa = edit nodos.Insert(Nodo("mesa", []));
    let casa = edit nodos.Insert(Nodo("casa", [puerta, mesa]));
    edit nodos.EditTwo(casa, mesa, fn(c: edit Nodo, m: edit Nodo) {
        m.nombre = "{m.nombre} de la {c.nombre}";
    });
    edit nodos.Remove(puerta);
    let silla = edit nodos.Insert(Nodo("silla", []));
    Print("{nodos.Has(puerta)} {nodos.Has(silla)}");
    Pintar(nodos, casa, 0);
}
```
```salida
false true
casa
(borrado)
  mesa de la casa
```

`Get` da una copia; `View(id, fn(n: view T) { … })` y `Edit(id, fn(n: edit T) { … })` lo miran o lo cambian en su sitio, y
dicen si estaba. `EditTwo` cambia dos distintos a la vez. `Ids()` da los vivos.

**Copiar una escena.** Una `Arena` no se copia con `=`, porque sus `Id` valdrían en las dos. `Clone` hace otra con `Id` propios
y pasa cada nodo copiado a la función que rehace sus enlaces:

```nexo
use std.arena;
use std.arena.{Arena, Id, IdMap};

struct Pieza {
    nombre: String;
    padre: Option<Id<Pieza>>;
    hijos: List<Id<Pieza>>;
}

fn Enlazar(p: edit Pieza, ids: view IdMap<Pieza>) {
    ids.Relink(edit p.padre);
    ids.RelinkAll(edit p.hijos);
}

fn Main() {
    var a = arena.New<Pieza>();
    let casa = edit a.Insert(Pieza("casa", None, []));
    let mesa = edit a.Insert(Pieza("mesa", Some(casa), []));
    let ids = a.NewIds();
    let b = a.CloneAs(ids, Enlazar);
    Print("{b.Len()} {b.Has(mesa)}");
    match ids.Of(mesa) {
        Some(copia) => {
            Print("{b.Has(copia)} {a.Has(copia)}");
        },
        None => {}
    }
}
```
```salida
2 false
true false
```

`a.Clone(Enlazar)` basta si no hace falta saber qué nodo de la copia es cuál. Un enlace a un nodo borrado se queda en `None`, o
sale de la lista. Los nodos tienen que poder copiarse.

## Muchas versiones de lo mismo

Para deshacer, comparar con lo de antes o probar un cambio sin perder el original: `History` guarda las versiones, y
`PersistentList` y `PersistentMap` son listas y mapas que comparten memoria entre ellas. Guardar mil versiones de una lista
de un millón cuesta mil cambios, no mil listas.

```nexo
use std.persistent.{History, PersistentList};

struct Documento {
    titulo: String;
    parrafos: PersistentList<String>;
}

fn Main() {
    var doc = Documento("Carta", PersistentList.FromList(["Hola", "Adiós"]));
    var historial = History<Documento>.New(maxVersions: 100);
    edit historial.Push(doc);
    edit doc.parrafos.Set(0, "Buenos días");
    edit historial.Push(doc);
    match edit historial.Undo() {
        Some(anterior) => {
            Print("{anterior.parrafos} {doc.parrafos}");
        },
        None => {
            Print("no hay nada que deshacer");
        }
    }
    Print("{historial.CanUndo()} {historial.CanRedo()}");
}
```
```salida
[Hola, Adiós] [Buenos días, Adiós]
false true
```

- `History`: `Push`, `Undo`, `Redo`, `Current`, `Version(i)`, `CanUndo`, `CanRedo`, `Len` y `Forget`. Al pasar de `maxVersions`
  olvida la más vieja. `Push` después de deshacer olvida lo que se podía rehacer; copia antes el historial si quieres las dos ramas.
- `PersistentList`: `lista[i]`, `Get`, `Set`, `Edit(i, fn(x: edit T) { … })`, `Push`, `Pop`, `ToList`, y `for x in lista.Items()`.
- `PersistentMap`: `Get`, `Set`, `Has`, `Remove`, `Keys` y `Entries`. No guarda el orden en que se añadió, como hace `Map`.
- Solo guardan cosas que se pueden copiar. Una versión con un archivo abierto no guardaría lo que hay en el archivo.

**Lo que cuesta.** Guardar o copiar una versión es un paso. Leer, añadir, cambiar o quitar un elemento recorre el alto del
árbol: 4 niveles con un millón. Cambiar algo que tiene otra versión copia además cada nivel del camino, de unos 32 elementos.
Soltar la última versión que usa un trozo lo libera en ese momento, así que soltar la última de una lista grande tarda. Con un
millón de enteros, en Linux:

| | `List` o `Map` | `PersistentList` o `PersistentMap` |
|---|---|---|
| Guardar una versión y cambiar un elemento | 2 ms | 0,002 ms |
| Añadir un millón a la lista | 3 ms | 28 ms |
| Leer un millón de la lista, salteados | 5 ms | 50 ms |
| Recorrer la lista | 1 ms | 3 ms |
| Añadir un millón al mapa | 125 ms | 425 ms |

Sin versiones que guardar, usa `List` y `Map`. El programa es `medidas/versiones.n`.

### Un valor compartido

Es lo que usan por dentro. `Shared(x)` guarda `x` una sola vez para todas sus copias, y se comporta como un valor: cambiar
una copia nunca cambia otra. Sirve para árboles propios con versiones, y para no copiar algo grande al pasarlo.

```nexo
use std.shared.{Shared};

fn Main() {
    var a = Shared([1, 2, 3]);
    let b = a;
    with a.PrepareUnique() as v {
        v[0] = 100;
    }
    Print("{a} {b} {b.Value[0]}");
    Print(edit a.TryEdit(fn(v: edit List<I64>) {
        v[1] = 200;
    }));
    let c = a;
    Print(edit a.TryEdit(fn(v: edit List<I64>) {
        v[1] = 300;
    }));
    Print(c);
}
```
```salida
[100, 2, 3] [1, 2, 3] 1
true
false
[100, 200, 3]
```

- `x.Value` lo lee. Para cambiarlo, `with x.PrepareUnique() as v { … }`: si alguien más lo tiene, hace antes una copia propia.
- `TryEdit` lo cambia solo si nadie más lo tiene, y dice si lo ha hecho. No copia nunca, así que cabe en `no_alloc`.
- `PrepareUnique` abre ese valor y nada más: un `Shared` que lleve dentro se abre aparte.

## Consola y archivos

```nexo
use std.app;
use std.console;
use std.fs;

fn Main() -> Result<(), app.Error> {
    let nombre = console.Ask("¿Cómo te llamas? ")?;
    fs.AppendText("visitas.txt", "{nombre}\n")?;
    for linea in fs.ReadLines("visitas.txt")? {
        console.Println("- {linea}")?;
    }
    return Ok(());
}
```

Los archivos son texto UTF-8, y las rutas y la consola admiten acentos también en Windows. No hay que cerrar nada.

Una ruta se escribe como un texto. Pero en una carpeta puede haber nombres que no lo son: el sistema admite casi cualquier
cosa. Un programa que recorre carpetas ajenas usa `fs.Path`, que lleva cualquier nombre y tiene las mismas funciones como
métodos. Con textos, `fs.ListDir` da un error si encuentra uno así:

```nexo
use std.fs;

fn Tamanos(carpeta: view fs.Path) -> Result<I64, I64> {
    var total = 0;
    for nombre in carpeta.ListDir()? {
        let ruta = carpeta.Join(nombre);
        total += if ruta.IsDir() then Tamanos(ruta)? else ruta.Size()?;
    }
    return Ok(total);
}

fn Main() -> Result<(), I64> {
    let carpeta = fs.Path.New("notas-de-ejemplo")?;
    carpeta.CreateDir()?;
    let nota = carpeta.Join(fs.Path.New("hoy.txt")?);
    nota.WriteText("hola")?;
    Print("{nota.Name()}: {Tamanos(carpeta)?} bytes");
    nota.Delete()?;
    return carpeta.DeleteDir();
}
```
```salida
hoy.txt: 4 bytes
```

Al imprimirla, lo que no es una letra sale como `\xff`. Ese texto es para leerlo; para guardar la ruta, `ToText()` da
`Some(texto)` si lo es, y `ToBytes()`, sus bytes, que `fs.Path.FromBytes` convierte otra vez. Si la ruta llega como argumento del
programa, `args.Path("archivo")` la da así, y `cli.Paths()?` los da todos.

**Por partes.** Un archivo grande, o uno que no se sabe cuánto mide, se lee a trozos: `fs.OpenRead` lo abre, y cada `Read` cambia lo que hubiera en
el búfer por los bytes que siguen. El archivo se cierra solo al salir de la función, por donde sea. `console.ReadBytes(edit parte)?` hace lo mismo con la
entrada del programa, tal como llega: sin quitar saltos de línea ni marcas. Se puede mezclar con `ReadLine`.

```nexo
use std.fs;

fn Lineas(ruta: view String) -> Result<I64, I64> {
    var archivo = fs.OpenRead(ruta)?;
    var parte: Bytes = [];
    var cuenta = 0;
    while edit archivo.Read(edit parte, 4096)? > 0 {
        for b in parte {
            if b == 10 {
                cuenta += 1;
            }
        }
    }
    return Ok(cuenta);
}

fn Main() -> Result<(), I64> {
    fs.WriteText("por-partes.txt", "uno\ndos\n")?;
    Print(Lineas("por-partes.txt")?);
    return fs.Delete("por-partes.txt");
}
```
```salida
2
```

`fs.OpenWrite` hace lo mismo al escribir: empieza de cero, o sigue al final con `append: true`. `Write` toma bytes, también un trozo sin copiarlo, y
`WriteText`, texto. Al terminar, `Finish` cierra y dice si algo no ha llegado; si se sale antes, se cierra igual:

```nexo
use std.fs;

fn Copiar(de: view String, a: view String) -> Result<(), I64> {
    var origen = fs.OpenRead(de)?;
    var copia = fs.OpenWrite(a)?;
    var parte: Bytes = [];
    while edit origen.Read(edit parte)? > 0 {
        edit copia.Write(parte)?;
    }
    return move copia.Finish();
}

fn Main() -> Result<(), I64> {
    fs.WriteText("original.txt", "tal cual")?;
    Copiar("original.txt", "copia.txt")?;
    Print(fs.ReadText("copia.txt")?);
    fs.Delete("original.txt")?;
    return fs.Delete("copia.txt");
}
```
```salida
tal cual
```

`fs.OpenNew` es para un archivo que no existe todavía. Si ya hay algo con ese nombre, da -9203 y no lo toca, y de varios que lo intenten a la vez solo uno
lo consigue. Con `fs.Rename`, que tampoco pisa nunca lo que hay, un archivo aparece entero o no aparece:

```nexo
use std.fs;

fn Publicar(ruta: view String, texto: view String) -> Result<(), I64> {
    var parte = fs.OpenNew("{ruta}.parte")?;
    edit parte.WriteText(texto)?;
    move parte.Finish()?;
    return fs.Rename("{ruta}.parte", ruta);
}

fn Main() -> Result<(), I64> {
    Publicar("informe.txt", "uno")?;
    Print(Publicar("informe.txt", "dos"));
    Print(fs.ReadText("informe.txt")?);
    fs.Delete("informe.txt.parte")?;
    return fs.Delete("informe.txt");
}
```
```salida
Err(-9203)
uno
```

Lo mira el sistema en el mismo momento de crear o mover, no antes. Hay discos, sobre todo de red, que no saben mover sin pisar ni tienen enlaces: solo en
esos, `Rename` mira primero si el nombre está libre, y si no puede saberlo, falla.

`console.WriteBytes(bytes)` escribe bytes en la salida tal como son. Lo que se escribe en ella se junta y sale de vez en cuando: si otro programa espera una
línea para seguir, `console.Flush()?` la saca ya. Si quien leía ya no está, estas funciones dan un error, y el programa puede limpiar lo suyo; `Print`, que
no puede darlo, acaba el programa, como en `programa | head`.

`text.CheckUtf8(bytes)` dice si unos bytes son texto, sin copiarlos, y si no, dónde dejan de serlo
(`At`) y si es solo que falta el final (`Unfinished`), como pasa al leer por partes.

`fs.RealPath(ruta)` da la ruta entera de algo que existe, sin enlaces ni `..`; `fs.Modified(ruta)`, cuándo cambió, en nanosegundos; y
`fs.CopyRights(de, a)` copia los permisos. `console.OutputIsTerminal()` dice si lo que se escribe lo ve una persona o va a un archivo.

### Otros programas y el entorno

```nexo
use std.env;
use std.process;

fn Version(programa: view String) -> Result<String, I64> {
    var orden = process.New(programa);
    edit orden.Arg("--version");
    let r = orden.Output()?;
    return r.Out.ToText();
}

fn Main() {
    match Version("programa-que-no-existe") {
        Ok(texto) => {
            Print(texto);
        },
        Err(error) => {
            Print("no se puede lanzar: {error}");
        }
    }
    Print(env.Get("VARIABLE_SIN_PONER").Or("no está"));
}
```
```salida
no se puede lanzar: -9221
no está
```

- `Run()` lo lanza, espera y da su código; lo que escribe sale donde lo de tu programa. `Output()` lo recoge: `Code`, `Out` y `Err`. `Start()`
  lo deja en marcha y da un `Process`, con `Wait()`, `WaitFor(ms)` y `Stop()`. Soltar un `Process` no lo para.
- No pasa por ninguna consola: cada argumento llega entero, con sus espacios y comillas, y no hay `*` ni `$HOME` que valgan. Por eso en
  Windows no lanza un `.bat` ni un `.cmd`.
- `Env(nombre, valor)` le pone una variable, `In(carpeta)` dice dónde corre y `NoInput()` le cierra la entrada.
- En `std.env` están `Get`, `Path` y `Paths` para las variables, `CurrentDir()`, `TempDir()`, `Program()` y `IsWindows()`.

`env.IsWindows()` dice si el programa corre en Windows: no dónde se compiló. Sirve para lo que cambia de un sistema a otro, como el nombre de un ejecutable:

```nexo no_run
use std.env;

fn Main() {
    let nombre = if env.IsWindows() then "servidor.exe" else "servidor";
    Print(nombre);
}
```

## Argumentos de la línea de órdenes

Se declara lo que acepta el programa y `std.cli` lo lee, lo comprueba y escribe la ayuda y los errores:

```nexo no_run
use std.app;
use std.cli;
use std.console;

fn Main() -> Result<(), app.Error> {
    var orden = cli.New("total", "Suma los números de un archivo, uno por línea.", version: "1.0");
    edit orden.Path("archivo", "lo que se suma", positional: true, default: Some("ventas.txt"), exists: true);
    edit orden.Int("minimo", "no cuenta los menores", short: "m", default: Some(0));
    edit orden.Choice("formato", ["texto", "json"], "cómo se escribe", default: Some("texto"));
    edit orden.Flag("detalle", "escribe cada número", short: "d");
    let args = orden.Parse()?;
    console.Println("{args.Text("archivo")} {args.Int("minimo")} {args.Text("formato")} {args.Flag("detalle")}")?;
    return Ok(());
}
```

```
$ nexo run total.n -- datos.txt -d --minimo=5
datos.txt 5 texto true
$ nexo run total.n -- --minmo 5
error: no existe la opción `--minmo`; ¿querías decir `--minimo`?
uso: total [opciones] [archivo]
Más ayuda: total --help
```

`--help` (o `-h`) escribe la ayuda, hecha con lo declarado, y termina con código 0; un argumento que no vale explica
por qué y termina con código 2. Las dos cosas pasan porque `Parse` da un error que lo hace al volver de `Main`, así que
`?` basta y lo abierto se cierra antes. `--` delante de `nexo run` separa lo de `nexo` de lo del programa.

| Para declarar | Qué es |
|---|---|
| `Text`, `Int`, `Float`, `Path` | Un valor: `--nombre valor`, `--nombre=valor`, `-n valor` o `-nvalor` |
| `Choice(nombre, ["a", "b"])` | Uno de esos textos |
| `Flag` | Sí o no, sin valor. Las letras se juntan: `-dv` |
| `Subcommand(cli.New(...))` | Una orden dentro de otra, como `git commit`, con sus opciones y su ayuda |

Cada una lleva su nombre, la explicación para la ayuda y, si hace falta, `short: "n"`, `default: Some(...)`,
`required: true`, `positional: true` (va sin nombre, en su orden), `many: true` (se repite o, sin nombre, recoge lo que
sobra), `min:` y `max:` en `Int`, y `exists: true` en `Path`. `Parse` da los valores ya comprobados: `Text`, `Int`,
`Float`, `Flag`, `List` y `Ints` para los repetidos, `Get` si puede faltar, `Has` si se escribió, y `Command` y `Sub` con
las órdenes. Para pasarlos a una función, su tipo es `cli.Values`. Pedir un nombre que no se declaró es un fallo del programa y dice la línea.

`ParseFrom(lista)` lee esa lista en vez de los argumentos, para probar. `cli.Status(error)` dice con qué código
terminaría el programa, y `return Err(cli.Exit(3, "no hay datos"))` termina con el que quieras.

```nexo
use std.app;
use std.cli;

fn Main() {
    var orden = cli.New("copia");
    edit orden.Path("origen", positional: true);
    edit orden.Int("veces", short: "n", default: Some(1), min: Some(1));
    match orden.ParseFrom(["a.txt", "-n", "0"]) {
        Ok(args) => {
            Print(args.Int("veces"));
        },
        Err(e) => {
            Print("{cli.Status(e)}: {app.Report(e).Lines()[0]}");
        }
    }
}
```
```salida
2: error: `-n` tiene que ser 1 o más, y es 0
```

## Registro

`std.log` escribe líneas con su nivel, su mensaje y sus campos, para saber después qué hizo el programa:

```nexo
use std.log;

fn Main() {
    var registro = log.Memory(10, clock: false, hide: ["token"]);
    edit registro.Info("pedido recibido", [log.Int("id", 42), log.Text("cliente", "Ana María"), log.Text("token", "x7")]);
    edit registro.Debug("no sale: el nivel es Info");
    let clave = log.Hide("1234");
    edit registro.Warn("reintento", [log.Any("clave", clave), log.Bool("último", false)]);
    for linea in registro.Lines() {
        Print(linea);
    }
    Print("{clave} {clave.Reveal()}");
}
```
```salida
INFO pedido recibido id=42 cliente="Ana María" token=[oculto]
WARN reintento clave=[oculto] último=false
[oculto] 1234
```

| Para crear | Dónde escribe |
|---|---|
| `log.Console()` | En la salida de errores |
| `log.File("app.log")` | Al final del archivo, que se crea si no existe |
| `log.Memory(100)` | En memoria, como mucho 100 líneas; `Lines()` las da. Sirve para probar |

Los tres admiten `level:` (`log.Level.Debug`, `Info`, `Warn` o `Error`; por defecto `Info`), `style: log.Style.Json` (un
objeto JSON por línea, para otro programa), `clock: false` (sin la hora, para que la salida sea siempre la misma) y
`hide: ["token"]` (esos campos salen como `[oculto]`). `AddConsole`, `AddFile` y `AddMemory` añaden otro sitio, y
`log.ParseLevel(texto)` lee un nivel, por ejemplo de una opción de `std.cli` hecha con `log.LevelNames()`.

- Los campos son `log.Text`, `Int`, `Float` y `Bool`; `log.Data` para lo que se convierte a JSON y `log.Any` para lo que se
  escribe con `"{valor}"`. Un salto de línea en el mensaje sale como `\n`, así que nadie puede colar una línea falsa.
- `log.Hide(valor)` da un `log.Secret`: sale `[oculto]` en el registro, en `Print`, en `"{…}"` y en `@derive(Format)`, y
  `@derive(JsonEncode)` no lo acepta, salvo con `@json(skip)` encima. Solo `Reveal()` lo enseña. Se puede leer de un JSON con `@derive(JsonDecode)`.
- Registrar no devuelve un `Result`. Si una línea no se puede escribir, se cuenta en `Failed()`, se avisa una vez por la
  salida de errores y `edit registro.Check()` devuelve el primer error. Con `whenFails: log.WhenFails.Stop` el programa para.
- Un registro en memoria lleno hace lo que diga `whenFull:`: `log.WhenFull.Error` (la línea falla, como arriba), `Drop` (se
  descarta y se cuenta en `Dropped()`) o `Grow` (reserva más memoria).
- Para usar el mismo desde varias tareas, `let m = task.NewMutex(move registro)`, y en cada una
  `with m.Lock() as r { edit r.Info("…"); }`. Cada línea sale entera.
- Registrar reserva memoria y escribe, así que no cabe en una función con `no_alloc`, `no_io` ni `no_block`.

## JSON y red

`@derive(JsonEncode, JsonDecode)` escribe y lee un tipo propio. `json.Decode<Libro>(texto)` da el valor entero, con
los tipos y los rangos comprobados, o un error que dice qué campo no encaja.

```nexo
use std.app;
use std.json;

@derive(Format, JsonEncode, JsonDecode)
struct Libro {
    titulo: String;
    paginas: U16;
    editorial: Option<String>;
}

fn Main() -> Result<(), app.Error> {
    let libros = json.Decode<List<Libro>>("[{{\"titulo\": \"Rayuela\", \"paginas\": 600}}]")?;
    Print(libros[0].titulo);
    Print(json.Encode(libros)?);
    match json.Decode<List<Libro>>("[{{\"titulo\": \"Rayuela\", \"paginas\": \"muchas\"}}]") {
        Ok(_) => {},
        Err(e) => {
            Print(app.Report(e));
        }
    }
    let dato = json.Parse("{{\"autor\": {{\"nombre\": \"Julio\"}}}}")?;
    Print(dato.Get("autor").Get("nombre").AsText().Or("anónimo"));
    return Ok(());
}
```
```salida
Rayuela
[{"titulo":"Rayuela","paginas":600,"editorial":null}]
el JSON no encaja en el tipo que se pide: [0].paginas: se esperaba un entero y hay un texto (-9404)
Julio
```

- Un campo que falta es un error, salvo que sea un `Option`: entonces es `None`, igual que con `null`. Los que sobran se
  ignoran, y uno repetido es un error.
- Un enum se escribe con el nombre de la variante: `"Punto"`, `{"Radio":5}` o `{"Lado":[2,3]}`.
- Valen `Bool`, los números menos `U64`, `String`, `Option`, `List`, `Map<String, V>`, `json.Json` y los tipos propios que
  lo derivan. Un documento de más de 16 MiB no se lee: `json.Decode<T>(texto, maxBytes: 1000)` cambia el límite.
- Para comprobar algo más, escribe el `impl` a mano: lo que lo contiene sigue diciendo el sitio exacto.

```nexo
use std.json;

struct Edad {
    valor: I64;
}

impl json.JsonDecode for Edad {
    fn FromJson(value: view json.Json) -> Result<Edad, json.DecodeError> {
        let valor = I64.FromJson(value)?;
        if valor < 0 {
            return Err(json.Wrong("una edad no puede ser {valor}"));
        }
        return Ok(Edad(valor));
    }
}

fn Main() {
    match json.Parse("{{\"ana\": -3}}") {
        Ok(dato) => {
            match json.Take<Edad>(dato, "ana") {
                Ok(x) => {
                    Print(x.valor);
                },
                Err(e) => {
                    Print(e.Text());
                }
            }
        },
        Err(_) => {}
    }
}
```
```salida
ana: una edad no puede ser -3
```

Encima de un campo, `@json(name: "…")` le da otro nombre en JSON y `@json(skip)` lo deja fuera:

```nexo
use std.app;
use std.json;

@derive(Format, JsonEncode, JsonDecode)
struct Cliente {
    @json(name: "full_name")
    nombre: String;
    edad: I64;
    @json(skip)
    cache: Option<String>;
}

fn Main() -> Result<(), app.Error> {
    let ana = Cliente(nombre: "Ana", edad: 7, cache: Some("temporal"));
    let texto = json.Encode(ana)?;
    Print(texto);
    Print(json.Decode<Cliente>(texto)?);
    return Ok(());
}
```
```salida
{"full_name":"Ana","edad":7}
Cliente(nombre: Ana, edad: 7, cache: None)
```

- El nombre vale al escribir, al leer y en los errores: `full_name: se esperaba un texto y hay 3`. En el programa el campo se
  sigue llamando `nombre`. Dos campos con el mismo nombre en JSON no compilan.
- Un campo que se deja fuera es `None` al leer, aunque venga en el documento, así que tiene que ser un `Option`. Si el tipo solo
  deriva `JsonEncode`, puede ser de cualquier tipo, también un `log.Secret` o un recurso.
- `@json(skip)` solo cuenta para el JSON: `@derive(Format)` sigue enseñando el campo. Para un secreto, usa `log.Secret`.
- Las variantes de un enum no lo llevan.

`nexo check programa.n --expand` enseña el código que escribe cada `@derive` de JSON. Para algo distinto, quita el `@derive` y
los `@json`, pega ese código y cámbialo.

Cuando no hay un tipo que corresponda, `json.Parse` da el documento. `Get` y `At` dan `Null` si algo no está, así que se
encadenan y se mira el valor al final, con `AsText`, `AsInt`, `AsFloat` o `AsBool`, que dan un `Option`. `Items()` da los
elementos de una lista y `Fields()`, los campos de un objeto.

Un servidor web es una función que recibe una petición y devuelve una respuesta:

```nexo no_run
use std.app;
use std.http;

fn Atender(req: view http.Request) -> Result<http.Response, app.Error> {
    if req.Path != "/" {
        return Ok(http.Response.Text(404, "No existe"));
    }
    return Ok(http.Response.Text(200, "Hola, {req.Param("nombre").Or("mundo")}"));
}

fn Main() -> Result<(), app.Error> {
    http.Serve(http.Bind("127.0.0.1:8080")?, Atender)?;
    return Ok(());
}
```

La petición trae `Method`, `Path`, `Body`, `Param(nombre)` y `Header(nombre)`. `Method` es un enum: `http.Method.Get`. Si
`Atender` cambia algo que tienes fuera, dale una closure que lo capture: `fn [edit notas](req: view http.Request) -> …`.

Para pedir: `http.Get("http://127.0.0.1:8080/?nombre=Ana")?` da una respuesta con `Status`, `Body` y `Header(nombre)`. Para
lo demás, `http.Send(http.Method.Put, url, [], cuerpo)?`.

Cada una de esas abre su conexión y la cierra. Para pedir varias cosas al mismo equipo, un cliente guarda la conexión y la usa para la siguiente:

```nexo no_run
use std.http;

fn Main() -> Result<(), I64> {
    let api = http.NewClient();
    for id in 1..<4 {
        Print(api.Get("https://ejemplo.org/libros/{id}")?.Body);
    }
    return Ok(());
}
```

- Tiene `Get`, `Post`, `Send`, las de `async` y, por partes, `Open` y `Upload`. Se puede copiar y usar desde varias tareas a la vez.
- `http.NewClient(maxKept: 16, keepMs: 60000, trust: …)` dice cuántas conexiones sin usar guarda, cuánto tiempo y en quién confía. Si el servidor avisa de
  menos tiempo, vale el suyo.
- Una respuesta a medio leer, o que no se entiende del todo, no deja su conexión a nadie.
- Si el servidor cierra una conexión guardada justo al ir a usarla, `Get`, `Head`, `Put`, `Delete` y `Options` se repiten solos por una nueva. Un `Post` no se
  repite nunca: da el error -9505, y tú decides. Para que casi no pase, solo usa una conexión que haya servido hace menos de dos segundos.

- `127.0.0.1` solo atiende a este equipo; `0.0.0.0`, a toda la red.
- Atiende muchas conexiones a la vez y llama a tu función de una en una, así que esa función puede cambiar lo que capture sin
  más cuidado. Mientras hace algo largo, las demás respuestas esperan.
- Los límites se ponen en `Bind`: `maxConnections`, `maxHeaderBytes`, `maxBodyBytes`, `idleTimeoutMs` para quien calla y
  `requestTimeoutMs` para quien tarda. Quien se pasa recibe 431, 413 o 408.
- Lo que llega de fuera puede ser la clave de un `Map`. De un `PersistentMap`, o de un tipo con su propio `Hash`, no sin un límite: está en «Mapas».
- `Serve` vuelve cuando se pide cerrar: con Ctrl+C, con la señal de terminar o con `server.Stopper()`, que da algo que se puede
  llevar a cualquier parte y tiene `Stop()`. Deja de admitir conexiones y espera a las respuestas en curso, `graceMs` como mucho.
- Los cuerpos son texto UTF-8. Para imágenes, archivos grandes o respuestas que se van haciendo, se leen y escriben por partes,
  como se explica abajo.
- `std.net` da la conexión TCP sin HTTP. Conexiones y puertos se cierran solos.

**HTTPS.** Pedir es igual, con `https://`: `http.Get("https://ejemplo.org")?`. Antes de enviar nada se comprueba que el
certificado vale, que lo firma alguien en quien confía el sistema y que es de ese equipo. Si no, es un error que dice cuál de
las tres cosas falla, y no se puede desactivar. Para una autoridad propia, o para un servidor de pruebas que se firma su
certificado, se dice en quién se confía:

```nexo no_run
use std.fs;
use std.http;
use std.tls;

fn Atender(req: view http.Request) -> Result<http.Response, I64> {
    return Ok(http.Response.Text(200, "hola"));
}

fn Servir() -> Result<(), I64> {
    var server = http.Bind("0.0.0.0:443")?;
    edit server.Secure(tls.Identity.Load("servidor.pem", "servidor.clave.pem")?)?;
    return http.Serve(move server, Atender);
}

fn Main() -> Result<(), I64> {
    let nuestra = tls.Trust.Only(fs.ReadText("autoridad.pem")?)?;
    Print(http.Get("https://servidor.interno/", trust: nuestra)?.Body);
    return Ok(());
}
```

- Para servir basta con `Secure`, antes de empezar a atender. Los dos archivos van en PEM, como los da cualquier autoridad: el
  certificado, seguido de los que haya entre él y la raíz, y la clave, sin contraseña. Renovarlos es cosa tuya.
- `trust` está en todas las funciones que piden. `tls.Trust.Only` deja de confiar en las demás autoridades.
- Un certificado de pruebas: `openssl req -x509 -newkey rsa:2048 -nodes -days 365 -subj /CN=localhost -addext
  "subjectAltName=DNS:localhost" -keyout clave.pem -out cert.pem`. Quien llame confía en él con el propio `cert.pem`.
- El cifrado lo pone el sistema: Windows ya lo trae, y en Linux hace falta OpenSSL 3 o 1.1, que casi siempre está. macOS no trae uno que
  se pueda usar: `brew install openssl@3`. Es siempre TLS 1.2 o
  1.3. Un programa que no lo usa no lo necesita, tampoco para construirse.
- En `std.net`, `edit c.Secure("ejemplo.org")?` cifra una conexión ya abierta, y `edit puerto.Secure(identidad)?`, todas las
  que lleguen. Después se lee y se escribe igual. Si cortan sin despedirse, leer es un error y no un final.
- No se mira si un certificado está revocado. En Windows, mientras el puerto está abierto, la clave está en el almacén de
  claves del usuario, que es la única forma de que el sistema la use, y se borra al cerrarlo.

**Rutas.** `Match` dice si es esa petición y da lo que hay en los huecos: `:id` es una parte de la ruta y `*archivo`, al final,
todo lo que quede. Un `..` no entra en ningún hueco, así que nadie sale de la carpeta que sirves:

```nexo
use std.http;
use std.http.{Request, Response};

fn Atender(req: view Request) -> Result<Response, I64> {
    match req.Match(http.Method.Get, "/libros/:id") {
        Some(ruta) => {
            return Ok(Response.Text(200, "libro {ruta.Get("id").Or("")}"));
        },
        None => {}
    }
    match req.Match(http.Method.Get, "/web/*archivo") {
        Some(ruta) => {
            return Ok(Response.Text(200, "archivo {ruta.Get("archivo").Or("")}"));
        },
        None => {}
    }
    return Ok(Response.Text(404, "No existe"));
}

fn Main() -> Result<(), I64> {
    Print(Atender(Request(http.Method.Get, "/libros/7", "", [], "", ""))?.Body);
    return Ok(());
}
```
```salida
libro 7
```

Si para contestar hay que esperar, por ejemplo a otro servidor, la función es `async` y mientras tanto se preparan otras
respuestas. Está explicado en «Varias cosas a la vez»:

```nexo no_run
use std.http;
use std.task;

async fn Reenviar(req: move http.Request) -> Result<http.Response, I64> {
    return await http.GetAsync("http://127.0.0.1:9000{req.Path}");
}

fn Main() -> Result<(), I64> {
    return task.Run(http.AttendAsync(http.Bind("127.0.0.1:8080")?, Reenviar));
}
```

Dentro de una función `async` se usan `http.GetAsync`, `PostAsync` y `SendAsync`, y en `std.net`, `net.Open` y
`listener.Next()`, que dan un `Stream` con los mismos nombres que `Connection`: `await edit c.ReadLine()?`. Las que no son
`async`, como `http.Get`, paran a todas las tareas hasta acabar.

**Por partes.** Con `http.AttendParts`, tu función recibe un `http.Exchange`: `Read` da el cuerpo a trozos, en `Bytes`, según
llega, y `Start`, `WriteText` y `WriteBytes` van enviando la respuesta. Si el otro lado va despacio, esperan, así que un archivo
enorme no llena la memoria. `Reply` contesta de una vez:

```nexo no_run
use std.fs;
use std.http;
use std.task;

async fn Copiar(entrada: move http.Exchange) -> Result<(), I64> {
    var x = move entrada;
    if x.Request.Match(http.Method.Put, "/copia").IsNone() {
        return await edit x.Reply(http.Response.Text(404, "No existe"));
    }
    var total = 0;
    while true {
        match await edit x.Read()? {
            Some(parte) => {
                fs.AppendBytes("copia.bin", parte)?;
                total += Len(parte);
            },
            None => {
                break;
            }
        }
    }
    await edit x.Start(200, [Entry("Content-Type", "text/plain")])?;
    await edit x.WriteText("guardados ")?;
    return await edit x.WriteText("{total} bytes");
}

fn Main() -> Result<(), I64> {
    return task.Run(http.AttendParts(http.Bind("127.0.0.1:8080", maxBodyBytes: 1000000000)?, Copiar));
}
```

- Si tu función devuelve un error antes de `Start`, se responde 500. Después ya no se puede: se corta, y quien recibe ve que
  falta el final.
- Con `Content-Length` en `Start`, el cuerpo tiene que medir eso; sin él, va en trozos (`chunked`).
- `maxBodyBytes` cuenta el cuerpo entero, e `idleTimeoutMs`, lo que puede tardar cada parte.
- Para pedir: `var r = await http.Open(url)?` da `Status`, `Header(nombre)` y `await edit r.Read()?`. Para enviar,
  `var s = await http.Upload(url)?`, `await edit s.WriteBytes(b)?` y `await (move s).Answer()?`, que da lo mismo que `Open`.

## Varias cosas a la vez

Una función `async` puede esperar sin parar a las demás. `await` hace su trabajo y espera el resultado; para que varias
avancen a la vez se lanzan en una región con `Spawn`, que devuelve un `TaskHandle`:

```nexo
use std.task;

async fn Preparar(plato: view String, ms: view I64) -> String {
    Print("empieza {plato}");
    await task.Sleep(ms);
    return "{plato} listo";
}

async fn Cena() {
    region cocina(capacity: 0) {
        let sopa = cocina.Spawn(Preparar("sopa", 200));
        let pan = cocina.Spawn(Preparar("pan", 10));
        Print(await move pan);
        Print(await move sopa);
    }
}

fn Main() {
    task.Run(Cena());
}
```
```salida
empieza sopa
empieza pan
Completed(pan listo)
Completed(sopa listo)
```

- Desde una función normal, como `Main`, se entra con `task.Run`. `Main` no puede ser `async`.
- Llamar a una función `async` solo la prepara. No hace nada hasta que se espera o se lanza, y olvidarla es un error.
- `await move tarea` da `Completed(valor)` o `Cancelled`. `await task.All(move lista)` espera a todas las de una lista.
- Las tareas van en el mismo hilo y se turnan solo al esperar: entre dos `await` nadie más toca nada. Un cálculo largo
  deja pasar a las demás con `await task.Yield()`, también si por medio escribe en la red: un `await` que no tiene que esperar
  sigue de largo. O se reparte entre varios hilos, como se explica al final.

**Closures `async`.** `async fn [capturas](…) -> T { … }` escribe el trabajo donde se usa. Se llama una vez, con `move`, y lo
que capturó pasa al trabajo. Si no lo captura todo con `copy` o `move`, el trabajo no puede durar más que esas variables:

```nexo
use std.task;

async fn Programa() {
    let saludo = "hola";
    region r(capacity: 0) {
        let tarea = r.Spawn((async fn [copy saludo]() -> String {
            await task.Sleep(10);
            return "{saludo} desde la tarea";
        })());
        let triple = async fn(n: view I64) -> I64 {
            await task.Yield();
            return n * 3;
        };
        Print(await move triple(5));
        Print(await move tarea);
    }
}

fn Main() {
    task.Run(Programa());
}
```
```salida
15
Completed(hola desde la tarea)
```

Donde haga falta llamarla más de una vez, como en `http.AttendAsync`, no vale una closure `async`. Da el nombre de una
`async fn`, o una closure normal que la llame: `fn [copy base](req: move http.Request) -> Future<…> { return Reenviar(req, base); }`.

**Cancelar.** `r.RequestCancel(tarea)` pide a una tarea que acabe. Lo hace la próxima vez que espera: se cierran sus recursos,
del último al primero, y no sigue. Soltar el `TaskHandle` lo pide también. **Al salir de la región** por cualquier camino, las
que quedan se cancelan y se cierra lo suyo antes que lo de fuera: ninguna tarea queda suelta. `await task.Timeout(Trabajo(),
500)` da `Some(resultado)`, o lo cancela y da `None`.

**Prestar.** Varias tareas pueden leer una variable declarada antes de la región; si una la recibe con `edit`, nadie más la
toca hasta que la región acabe, aunque ya se haya esperado esa tarea. Lo que tienen que cambiar varias va en un `Mutex`.
Copiarlo da otra puerta al mismo valor:

```nexo
use std.task;

async fn Contar(palabras: view List<String>, total: move task.Mutex<I64>) {
    for p in palabras {
        with total.Lock() as t {
            t += p.ByteLen();
        }
        await task.Yield();
    }
}

async fn Programa() -> I64 {
    let uno = ["hola", "mundo"];
    let dos = ["adiós"];
    let total = task.NewMutex(0);
    region r(capacity: 0) {
        let a = r.Spawn(Contar(uno, total));
        let b = r.Spawn(Contar(dos, total));
        await task.All([move a, move b]);
    }
    with total.Lock() as t {
        return t;
    }
}

fn Main() {
    Print(task.Run(Programa()));
}
```
```salida
15
```

Dentro de `with … Lock()` no se puede usar `await`, y abrir dos veces el mismo a la vez es un fallo.

Si es un solo número, `std.atomic` lo cambia sin abrir nada, también entre hilos: `let total = atomic.New(0);`, y en cada tarea
`total.FetchAdd(n)`, que da lo que había antes. `Load` lo lee, `Store` lo pone y `Cas(viejo, nuevo)` lo cambia solo si vale `viejo`: da
`Ok`, o `Err` con lo que hay. Vale con `I32`, `I64`, `U32` y `U64`, y copiarlo da otra puerta al mismo número.

**Pasarse valores.** Un canal es una fila con sitio para unos cuantos. `Send` espera si está llena y `Receive`, si está vacía;
`TrySend` y `TryReceive` no esperan. Tras `Close` se recibe lo que quedaba y después `None`:

```nexo
use std.task;

async fn Leer(lineas: move task.Channel<String>) -> Result<(), I64> {
    for i in 1..=3 {
        await lineas.Send("línea {i}")?;
    }
    lineas.Close();
    return Ok(());
}

async fn Programa() {
    let lineas = task.NewChannel<String>(2);
    region r(capacity: 0) {
        let lector = r.Spawn(Leer(lineas));
        while true {
            match await lineas.Receive() {
                Some(linea) => {
                    Print(linea);
                },
                None => {
                    break;
                }
            }
        }
    }
}

fn Main() {
    task.Run(Programa());
}
```
```salida
línea 1
línea 2
línea 3
```

Quien envía no sabe si queda alguien recibiendo. Si quien recibe puede irse antes, por un error por ejemplo, que cierre el canal
al irse: un struct con el canal e `impl Resource` cuyo `Close` lo cierra. Está hecho en `ejemplos/validacion/tela`.

`task.Actor(estado, canal, funcion)` es una tarea dueña de un estado: llama a `funcion(edit estado, mensaje)` con cada mensaje,
en orden, y al cerrarse el canal devuelve el estado. Si alguien necesita respuesta, el mensaje lleva un canal para dejarla.

Si todas las tareas esperan y ninguna puede despertar a otra, el programa falla y lo dice.

**Varios hilos.** Con `executor: migrable`, las tareas de esa región se reparten entre los procesadores. Sirve para calcular;
para esperar a la red o al reloj no hace falta. Todo lo demás es igual: prestar, cancelar, los canales y los `Mutex`:

```nexo
use std.task;

fn Primos(desde: view I64, hasta: view I64) -> I64 {
    var n = 0;
    for x in desde..<hasta {
        var d = 2;
        while d * d <= x and x % d != 0 {
            d += 1;
        }
        if x > 1 and d * d > x {
            n += 1;
        }
    }
    return n;
}

async fn Contar(desde: move I64, hasta: move I64) -> I64 {
    return Primos(desde, hasta);
}

async fn Programa() -> I64 {
    var total = 0;
    region r(capacity: 0, executor: migrable) {
        var partes: List<TaskHandle<I64>> = [];
        for i in 0..<8 {
            Push(edit partes, r.Spawn(Contar(i * 1000, (i + 1) * 1000)));
        }
        for x in await task.All(move partes) {
            match x {
                Completed(n) => {
                    total += n;
                },
                Cancelled => {}
            }
        }
    }
    return total;
}

fn Main() {
    Print(task.Run(Programa()));
}
```
```salida
1007
```

- Lo que imprimen varios hilos sale línea a línea, en el orden en que lo hacen, que cambia cada vez.
- Repartir cuesta unas millonésimas de segundo por tarea: que cada una tenga bastante trabajo.
- No pueden ir a otro hilo lo que da una librería de C, un `dyn`, un `Future` recibido ni las tareas de otra región. El
  compilador lo dice, con NX-E1109. Si tus funciones llaman a C, esa librería tiene que admitir varios hilos.
- `nexo run`, `nexo test` y un módulo de Python reparten igual que un ejecutable. En Python, lo que imprime o falla en otro hilo sale por
  quien llamó.

## Memoria a mano

Para casi todo bastan `List`, `Map`, las regiones y las arenas. Si hace falta una colección propia, o decidir de dónde sale la
memoria, está la capa baja: `std.mem` da bloques con sitios vacíos, y `std.alloc`, quien los reparte. Ese código va en un
archivo aparte, declarado con `unsafe mod`, y lo que publique se usa desde cualquier sitio como lo demás.

```
// pila.n, que se carga con `unsafe mod pila;`
use std.mem;

pub struct Pila<T> {
    sitios: mem.RawAllocation<T>;
}

pub fn Nueva<T>(caben: view I64) -> Pila<T> with no_block, no_suspend, no_io { return Pila(mem.Allocate<T>(caben)); }

extend Pila<T> {
    pub fn Len(self: view) -> I64 with no_alloc, no_block, no_suspend, no_io { return mem.Filled(self.sitios); }
    pub fn Mete(self: edit, valor: move T) -> Bool with no_suspend {
        let n = self.Len();
        if n == mem.Capacity(self.sitios) { return false; }
        mem.Init(edit self.sitios, n, move valor);
        return true;
    }
    pub fn Saca(self: edit) -> Option<T> with no_alloc, no_block, no_suspend, no_io {
        if self.Len() == 0 { return None; }
        return Some(mem.Take(edit self.sitios, self.Len() - 1));
    }
}
```

| Se escribe | Qué hace |
|---|---|
| `mem.Allocate<T>(n)` | Un bloque con `n` sitios vacíos. `TryAllocate` da `Err(-9901)` si no hay memoria. `align: 64` pide que empiece en un múltiplo de 64 bytes |
| `mem.Init(edit b, i, move x)` | Mete un valor en un sitio vacío |
| `mem.Take(edit b, i)` | Lo saca, y el sitio queda vacío |
| `b[i]`, `edit b[i]`, `b[i] = x` | Leer, prestar o cambiar el valor de un sitio lleno |
| `mem.IsLive(b, i)`, `mem.Capacity(b)` | Si un sitio está lleno, y cuántos hay |
| `mem.Filled(b)` | Cuántos hay llenos seguidos desde el primero: en una lista, su longitud |
| `b[0..<n]`, `edit b[0..<n]` | Los sitios seguidos como un `Slice`, sin copiarlos. Tienen que estar llenos |
| `mem.TryResize(edit b, n)` | Cambia el número de sitios sin mover los valores uno a uno |
| `mem.Free(move b)` | Devuelve la memoria. Antes hay que sacar los valores. Soltar el bloque sin más los cierra y también la devuelve |
| `mem.SizeOf<T>()`, `mem.AlignOf<T>()` | Bytes que ocupa un valor y de cuántos es múltiplo su dirección. En cualquier módulo |
| `mem.OffsetOf<T>("campo")` | En qué byte de un struct empieza ese campo. En cualquier módulo |

`unsafe` no quiere decir que se deje de mirar. Leer un sitio vacío, llenarlo dos veces, salirse del bloque o devolverlo con
valores dentro para el programa y dice dónde, también en un ejecutable. Un bloque suelto no se copia, y mientras se mira un valor
nadie puede sacarlo. Las operaciones entre sí van una a una: `mem.Init(edit b, 0, mem.Take(edit b, 1))` presta `b` dos veces y se
rechaza; guarda antes lo que sacas con `let`.

### Que se copie como las del lenguaje

`Pila` no se copia, porque un bloque no se copia: solo se entrega con `move`. Con `@storage` dices cómo se copia y cómo se suelta, y desde
entonces `let b = a;` da otra pila independiente:

```
@storage(element: T, copy: Copiar, drop: Soltar)
pub struct Pila<T> {
    sitios: mem.RawAllocation<T>;
}

fn Copiar<T: Copy>(x: view Pila<T>) -> Pila<T> {
    var sitios = mem.Allocate<T>(mem.Capacity(x.sitios));
    for i in 0..<mem.Filled(x.sitios) { mem.Init(edit sitios, i, x.sitios[i]); }
    return Pila(move sitios);
}
fn Soltar<T>(x: edit Pila<T>) {}
```

- `Copiar` y `Soltar` son funciones normales del mismo módulo, con justo esas firmas. El compilador llama a `Copiar` donde el
  programa copia el valor, también si va dentro de una lista, un struct o una closure, y a `Soltar` cuando se acaba. Lo que `Soltar` deje
  en los bloques se cierra solo después, así que muchas veces no tiene nada que hacer.
- `Pila<T>` se copia cuando se copia `T`. Una pila de recursos sigue sin copiarse, y `let b = a;` lo dice con `NX-E0201`.
- `Copiar` puede reservar memoria, y eso cuenta para `no_alloc` donde se copia, pero no leer ni escribir nada de fuera. `Soltar`, si
  `T` se copia, tampoco puede reservar.
- El struct solo lleva bloques de `T`, `RawHandle` que lleven a ellos, números y `Bool`. Va en un `unsafe mod`, y no puede tener además
  `impl Resource`.
- Si `T` lleva algo prestado, la copia también lo lleva. `Copiar` no puede dar algo que mire dentro del original (`NX-E1318`).

El compilador mira todo eso, pero no que `Copiar` copie de verdad todos los elementos: eso es cosa de quien lo escribe.

### De dónde sale la memoria

Un asignador es un valor que implementa `alloc.Allocator<T>`: da bloques con `Allocate`, los agranda con `Resize` y los recibe con
`Free`. Una colección que lo recibe sirve para todos:

- `alloc.Heap()`: la memoria del sistema.
- `alloc.NewBudget(bytes)`: la misma, con un tope. Al llegar a él da `Err(-9901)`, y `Used()` y `Peak()` dicen cuánto va.
- `task.NewMutex(alloc.NewBudget(bytes))`: un tope para varias colecciones a la vez. Se reparte una copia a cada una.
- Uno propio, en un `unsafe mod`. `Allocate` y `Free` prometen `no_io` y `no_suspend`; `Resize` ya viene hecho. Si se queda los
  bloques para darlos otra vez, pide `T: SuspendSafe`: un bloque puede tener prestado lo que miraban sus valores.

Un bloque vuelve a quien lo dio: `Heap` y `Budget` paran el programa si es de otro.

### Un bloque con varios dueños

`mem.Disown(move b)` deja un bloque aparte y da un `RawHandle<T>`, un número que se copia cuanto haga falta. Con él, `h.View(fn(b: view
mem.RawAllocation<T>) -> R { … })` mira el bloque, varios a la vez si hace falta, y `h.Edit(…)` lo cambia, uno solo. `mem.Adopt(h)` se lo
devuelve a un único dueño, y desde entonces los demás números no valen: usarlos para el programa, igual que cambiar el
bloque mientras otro lo mira. Cuántos quedan lo cuenta quien lo usa, y si nadie lo recupera la memoria se queda ocupada:

```
impl<T> Resource for Comun<T> {
    fn Close(self: edit) {
        let antes = self.cuenta.View(fn(c: view mem.RawAllocation<I64>) -> I64 { return mem.AtomicFetchSub(c, 0, 1); });
        if antes == 1 {                              // era el último
            Drop(mem.Adopt(self.cuenta));
            Drop(mem.Adopt(self.datos));
        }
    }
}
```

El ejemplo entero está en `contrato/valido/d16_varios_duenos`. Si basta con un valor que se separa al cambiarlo, ya está
`Shared`; y si varias tareas lo cambian, `task.Mutex`.

Una colección tuya dice en su firma lo que guarda y lo que da, como las de la biblioteca: `retains(valor, in: self)` al meter y
`from(self)` al sacar. Está en «Devolver y guardar algo prestado».

`ejemplos/lista` es una lista completa hecha así, que se copia como `List`, y `medir.n`, a su lado, la compara con `List`.

## Librerías de C

Las funciones de C van en un archivo aparte, y ese archivo se declara con `unsafe mod`: ahí el compilador se fía de lo
que escribes. El resto del programa sigue comprobado.

```
// main.n
@link("panel") unsafe mod panel;

fn Main() {
    var p = panel.Abrir("Hola");
    edit p.AlPulsar(fn [](boton: view I32) -> () { Print("botón {boton}"); });
}                                   // aquí se cierra solo
```

```
// panel.n
@close("panel_cerrar") pub struct Panel;                     // puntero de C que se cierra solo
pub struct Boton;                                            // puntero de C que no hay que cerrar

@extern("panel_abrir") pub fn Abrir(titulo: view String) -> Panel with unrestricted;
extend Panel {
    @extern("panel_al_pulsar") pub fn AlPulsar<F: CallMut(view I32) -> () with {create(unrestricted), copy(unrestricted), call(unrestricted), drop(unrestricted)}>(
        self: edit, aviso: move F
    ) with unrestricted;
}
```

`@link("panel")` busca `panel.lib` o `libpanel.so`/`.a` junto al archivo, en las carpetas de `-L` y en el sistema. Una
DLL se copia junto al ejecutable. También vale un archivo de C: `@link("panel.c")`.

| En Nexo | En C |
|---|---|
| `view I32`, `view F32`, `view Bool`… | `int32_t`, `float`, `bool`… |
| `edit I32` | `int32_t*` |
| `view` o `edit` de un struct de números | puntero al struct |
| `move` de un struct de números, o devolverlo | el struct por valor |
| `struct Panel;` | puntero opaco |
| `view String` | `const char*` en UTF-8, acabado en cero |
| `-> String` | copia el texto; con `@free("f")`, luego llama a `f` con él |
| `view List<U8>` | `const uint8_t*`; el tamaño se pasa aparte |
| `Option<Panel>`, `Option<String>` | lo mismo, y `None` es `NULL` |
| `edit Option<Panel>` | `panel**`, donde C deja el puntero |
| `view F` o `edit F` de una closure | función y `void*`, para usarla durante la llamada |
| `move F` de una closure | igual, y C se la queda hasta que se cierre el recurso que crea o recibe esa función |

C recibe la closure como dos argumentos seguidos, la función y un `void*`, y devuelve ese `void*` como último argumento.
Una closure que cambia lo que capturó con `copy` o `move` guarda su propio estado entre avisos.

`nexo run` compila antes estos programas, así que necesita un compilador de C. No se admiten funciones con un número
variable de argumentos ni avisos desde otro hilo: para eso, escribe un archivo `.c` que haga de puente.

De lo que hace una función de C, Nexo solo sabe lo que diga su `with`, y se lo cree. Con `unrestricted` cuenta como si pudiera
hacer de todo.

## Usar Nexo desde Python

`nexo build --python` crea un módulo con las funciones `pub` de un archivo. Sirve para escribir en Nexo la parte que en Python
va lenta y dejar el resto como está.

```
// cuentas.n
/// La media, o un error si no hay datos.
pub fn Media(datos: view List<F64>) -> Result<F64, String> with no_io {
    if datos.Len() == 0 {
        return Err("no hay datos");
    }
    var suma = 0.0;
    for x in datos {
        suma += x;
    }
    return Ok(suma / F64(datos.Len()));
}
```

```
nexo build --python cuentas.n       # crea cuentas.abi3.so (cuentas.pyd en Windows) y cuentas.pyi
```

```python
import cuentas

cuentas.Media([1.0, 2.5])           # 1.75
cuentas.Media(datos=[])             # cuentas.NexoError: no hay datos
```

Deja los dos archivos junto a tu programa de Python, o donde Python busque sus módulos. El `.pyi` son las firmas, para `mypy` y
editores. Vale para Python 3.11 y siguientes, sin volver a compilar, y para crearlo no hace falta tener Python. Con `-o` eliges
carpeta y nombre, y con `--json` sale qué se ha creado, o los errores.

| En Nexo | En Python |
|---|---|
| `Bool` | `bool` |
| `I8`…`U64` | `int`; si no cabe, `OverflowError`. Un `bool` no vale |
| `F64`, `F32` | `float`, o un `int` que quepa exacto |
| `String` | `str` |
| `List<U8>` | `bytes`, o una `memoryview` de un `bytes`. Un `bytearray` puede cambiar mientras se lee: pásalo con `bytes(x)` |
| `List<T>` | `list`; al entrar vale también una `tuple` |
| `Option<T>` | `T` o `None` |
| `Result<T, E>` | `T`; un `Err` lanza `NexoError`, con el texto del error |

- Los argumentos se pueden dar por su nombre y los valores por defecto funcionan igual. Si uno se llama como una palabra de
  Python, lleva `_` detrás: `from_`.
- Structs, enums, funciones, genéricos y `edit` no cruzan. El compilador dice cuál es y dónde. Una función que no es para Python
  va sin `pub` o en otro módulo.
- **Un fallo de Nexo acaba con el proceso de Python**: un índice fuera, un desbordamiento, dividir por cero. Dice la línea en los
  dos lenguajes. Si puede pasar con datos de fuera, compruébalo antes y devuelve un `Result`.
- Todo se copia al entrar y al salir, así que compensa llamar pocas veces con mucho trabajo. Mientras Nexo trabaja, los demás
  hilos de Python esperan.
- `Print` escribe en `sys.stdout`.

En `ejemplos/python` hay un buscador de palabras con erratas y el programa que lo usa.

## Varios archivos y otros proyectos

Un programa se reparte en módulos. `mod precios;` en el archivo principal carga `precios.n`, que está a su lado; y
`mod iva;` dentro de `precios.n` carga `precios/iva.n`. Lo que un módulo deja ver lleva `pub`:

```
// main.n
mod precios;

fn Main() {
    Print(precios.ConIva(100));
}
```

`package.` parte del archivo principal, `super.` del módulo de encima, y `use package.precios.ConIva;` trae un nombre.

### Usar otro proyecto

Una carpeta con un `nexo.toml` es un proyecto, sea un programa o una librería. Dice cómo se llama, qué versión es y cuál
es su archivo principal:

```
[package]
name = "dinero"
version = "0.1.0"
root = "dinero.n"
```

Otro proyecto lo usa si lo pone en sus dependencias, con la ruta de su carpeta:

```
[package]
name = "recibo"
version = "0.1.0"
root = "main.n"

[dependencies]
dinero = { path = "../dinero" }
```

En el código, `dinero` ya es el nombre de esa librería. No hace falta declarar nada más:

```
use dinero.moneda.Moneda;

fn Main() {
    let compra = [dinero.De(12, 5), dinero.De(3, 99)];
    var total = dinero.De(0, 0);
    for precio in compra {
        total = total + precio;
    }
    Print("Total: {total.Texto(Moneda.Euro)}");
}
```

Con un `nexo.toml` en la carpeta, `nexo run`, `check`, `build`, `test`, `fmt`, `repl` y `doc` valen sin decir el archivo.
Para pasar argumentos al programa: `nexo run . uno dos`, o `nexo run -- uno dos` desde su carpeta. Este ejemplo está entero en `ejemplos/paquetes`.

- El nombre de la izquierda lo eliges tú: con `cuentas = { path = "../dinero" }` se escribe `cuentas.De(12, 5)`.
- Solo ves lo que declaras. Lo que use `dinero` por dentro no es tuyo hasta que lo pones en tu `nexo.toml`.
- De una librería se ve lo `pub`: de su archivo principal, y de sus módulos si se declaran con `pub mod`. Lo `pub(package)` no se ve. Lo que
  añade a tipos ajenos se activa con `use extension dinero.I64;`.
- Una implementación de un trait cuenta en todo el programa aunque no importes su módulo. Dos para el mismo tipo son un
  error, y no se puede implementar un trait de otro para un tipo de otro: envuélvelo en un struct tuyo.
- Los paquetes no se pueden necesitar en círculo, y en un programa cabe uno solo con cada nombre.
- `version = "0.1.0"` al lado de `path` exige esa versión exacta.
- Los demás programas de la carpeta, como los de `ejemplos/`, y los ejemplos de los `.md` usan el proyecto por su nombre:
  `use dinero;`. Dentro del propio paquete se escribe `package`.
- Un programa sin `nexo.toml`, ni en su carpeta ni en las de encima, funciona como siempre.

### Versiones fijadas

La primera vez, Nexo escribe `nexo.lock` con la versión, la ruta y la huella de cada dependencia. Guárdalo con el código.
Si después una cambia de versión, el programa no compila hasta que lo aceptas, para que no te enteres tarde:

| Orden | Qué hace |
|---|---|
| `nexo lock` | Fija lo que hay ahora y dice qué ha cambiado |
| `nexo lock --check` | No escribe. Termina con código 1 si algo ha cambiado, también el código sin cambiar de versión |

Mientras trabajas en la librería puedes cambiar su código sin que nada proteste: sube su `version` cuando el cambio
importe a quien la usa.

## Leer la documentación

`nexo doc` enseña lo que publica un programa o una librería: firmas, promesas y comentarios, sin abrir sus archivos.

```
$ nexo doc dinero.De
dinero

  pub fn De(unidades: view I64, centimos: view I64) -> Dinero with no_alloc, no_io
      `dinero.De(12, 5)` son 12,05.
```

| Orden | Qué enseña |
|---|---|
| `nexo doc` | El proyecto de esta carpeta |
| `nexo doc dinero` | Una dependencia suya. Vale aunque tu programa esté a medias y no compile |
| `nexo doc std` | Los módulos de la biblioteca y lo que hay en cada uno |
| `nexo doc std.json` y `nexo doc std.json.Parse` | Un módulo entero, o solo una función |
| `nexo doc archivo.n Nombre` | De un archivo o una carpeta, lo que se llame así |
| `nexo doc … --all` | También lo privado y lo `pub(package)` |
| `nexo doc … --json` | Lo mismo para otro programa: cada parámetro con su tipo, el resultado, las promesas y la línea |

La documentación de algo es el comentario que lleva pegado encima, con `//` o con `///`. Si mezclas los dos, solo cuenta el
de tres barras, y así puedes dejar notas aparte. El primer comentario del archivo, con una línea vacía detrás, explica el módulo.

## Probar cosas en la consola

`nexo repl` ejecuta lo que escribes al momento, sin archivo ni `Main`. Recuerda tus variables y tus funciones.

```consola
nexo> let precio = 19.5
precio : F64
nexo> precio * 2.0
39.0 : F64
nexo> fn Doble(n: view I64) -> I64 {
  ...     return n * 2;
  ... }
nexo> Doble(21)
42 : I64
nexo> var xs = [3, 1, 2]
xs : List<I64>
nexo> edit xs.Sort()
nexo> xs
[1, 2, 3] : List<I64>
nexo> xs[9]
fallo: índice 9 fuera de rango (longitud 3) en entrada 8:1:1
nexo> xs.Len()
3 : I64
```

- Una expresión sin `;` al final enseña su valor y su tipo. Con `;` no enseña nada.
- Si queda algo abierto, sigue en la línea siguiente. `else` va en la línea de la llave que cierra: `} else {`.
- Valen las mismas reglas que en un archivo: lo que entregas con `move` ya no está, y lo que una closure tiene
  prestado no se toca. `?` también vale: si hay un error, lo escribe y la entrada acaba ahí.
- Una entrada con errores no se ejecuta. Si falla a mitad, lo que ya hizo queda hecho, sus variables desaparecen, y
  la consola dice cuáles de las anteriores se pierden por haberse quedado a medias.
- Puedes declarar otra vez una variable, una función o un tipo. Lo que ya estaba escrito sigue con la versión
  anterior, y un valor conserva el tipo con el que nació.

| Orden | Qué hace |
|---|---|
| `:type Doble(2)` | El tipo, sin ejecutar nada; de una función, su firma |
| `:effects Doble` | Si reserva memoria, escribe, lee o espera, y por qué; y qué puede prometer con `with` |
| `:cost Doble(2)` | En qué sitios del código puede reservar memoria. No mide tiempo |
| `:load hola.n` | Carga un archivo con sus módulos y sus dependencias. Después puedes llamar a `Main()` o a cualquier función |
| `:reset` | Cierra lo que haya abierto y empieza de cero |
| `:cancel` | Olvida lo que llevas escrito de una entrada |
| `:quit` | Sale. También vale el final de la entrada: Ctrl+Z e Intro en Windows, Ctrl+D en los demás |

Ctrl+C para lo que se esté ejecutando y conserva la sesión. Con `nexo repl < guion.txt` se ejecuta un guion, sin
indicadores. La consola no llama a librerías de C. Abierta en la carpeta de un
proyecto, ve sus dependencias y el propio proyecto por su nombre.

## Probar tu código

Una prueba es una función que se llama `Test` y, justo detrás, una mayúscula o un número: `TestEdad` o `Test3`. `Test` a secas
y `Testar` son funciones como las demás, y no se ejecutan. No lleva parámetros, o solo los que prepara
`test.Fixture`, y no devuelve nada o un `Result<(), E>`. Va junto al código que prueba, en cualquier
archivo o módulo, y por eso puede usar también lo privado. Falla si algo de dentro falla o si devuelve un error.

```nexo
use std.app;
use std.parse;
use std.test;

fn Edad(escrito: view String) -> Result<I64, app.Error> {
    let edad = parse.I64(escrito.Trim())?;
    if edad < 0 {
        return Err(app.Fail("la edad no puede ser negativa"));
    }
    return Ok(edad);
}

fn TestEdad() -> Result<(), app.Error> {
    AssertEq(Edad(" 42 ")?, 42);
    test.Check(Edad("-3").IsErr(), "admite edades negativas");
    return Ok(());
}

fn TestEdadVacia() {
    AssertEq(Edad(""), Ok(0));
}
```

```
$ nexo test edad.n
edad.n
  bien   TestEdad
  FALLA  TestEdadVacia
         AssertEq: Err(-9101) no es igual a Ok(0)
         --> edad.n:20:5
             AssertEq(Edad(""), Ok(0));

2 pruebas: 1 bien, 1 falla (0.03 s)
```

El nombre ya marca la prueba. Si necesita algo más, `@test` lo dice delante de ella:

```nexo
use std.test;

fn Media(suma: view I64, cuantos: view I64) -> I64 {
    return suma / cuantos;
}

@test(fails: "división por cero")
fn TestMediaDeNada() {
    Print(Media(10, 0));
}

@test(timeout: 5, memory: 200)
fn TestMediaGrande() {
    test.Check(Media(1000000, 10) > 0);
}
```

| Opción | Qué pide |
|---|---|
| `fails: "texto"` | Que falle o devuelva un error, y que el motivo lleve ese texto. Si acaba bien o falla por otra cosa, no vale |
| `timeout: 5` | Como mucho 5 segundos, diga lo que diga la orden |
| `memory: 200` | Como mucho 200 MB |

| Orden | Qué hace |
|---|---|
| `nexo test` | Las pruebas de todos los programas de la carpeta y de las que tiene dentro, menos las ocultas |
| `nexo test a.n carpeta` | Las de ese programa con sus módulos, y las de esa carpeta. También vale un módulo suelto |
| `nexo test --filter Edad` | Solo las que llevan `Edad` en el nombre |
| `nexo test --timeout 5 --memory 200` | Para la prueba que pase de 5 segundos o de 200 MB. Sin decirlo, 60 s y 1024 MB |
| `nexo test --net` | Deja usar la red, que en las pruebas está cerrada |
| `nexo test --json` | El resultado para otro programa: qué falló, dónde, por qué y qué escribió |

Termina con código 0 si todo va bien, 1 si algo falla o no compila y 2 si no hay nada que probar. Una función `Test…` que no
se puede ejecutar, porque lleva parámetros que no se pueden preparar o devuelve otra cosa, da un aviso.

- `AssertEq(a, b)` y `Fail("motivo")` están siempre. `std.test` añade `Check`, `NotEqual`, `Near` para decimales,
  `Contains`, y `Value` y `Error`, que sacan lo que hay en un `Result` y fallan si es lo contrario.
- Cada prueba corre en su propio proceso, una detrás de otra, sin nada en la entrada. Si una se cuelga o se cierra de
  golpe, las demás siguen. Lo que escribe solo se enseña si falla.
- Las rutas parten de la carpeta del archivo principal del programa. Para escribir archivos, `test.TempDir()` da una
  carpeta vacía que se borra al acabar.
- `test.StorageOf(texto)` dice dónde está un texto, para comprobar que un resultado no arrastra lo grande de lo que salió: si es de un literal, va dentro del
  valor o tiene búfer, cuál (`Id`) y cuántos bytes ocupa (`Capacity`). `IsLive()` contesta después si ese búfer sigue ocupado. Dos textos con el mismo `Id`
  comparten memoria, y un `Id` no se repite. Mirarlo no lo retiene, y un programa que no la usa no paga nada.
- Lo que una prueba necesita preparado lo recibe como parámetro, si su tipo implementa `test.Fixture`. `nexo test` lo
  prepara para cada prueba, aparte, y lo suelta al acabar; si el tipo tiene `impl Resource`, lo recoge. Si `Prepare` falla,
  la prueba falla y lo dice. Si la prueba se para de golpe, el proceso acaba sin recoger, pero la carpeta de `TempDir`
  se borra igual.
- Una prueba también puede ser `async fn TestPedidos()`, y esperar y lanzar tareas. Si todas se quedan esperando, falla y lo
  dice. Su tiempo y su memoria máximos son los de todas.
- Los programas con librerías de C se compilan antes, y una librería de C no tiene cerrada la red.

```nexo
use std.app;
use std.fs;
use std.test;

struct Datos {
    ruta: String;
}

impl test.Fixture for Datos {
    fn Prepare() -> Result<Datos, app.Error> {
        let ruta = "{test.TempDir()}/ventas.txt";
        fs.WriteText(ruta, "12\n8\n")?;
        return Ok(Datos(ruta));
    }
}

fn TestLee(datos: view Datos) -> Result<(), app.Error> {
    AssertEq(fs.ReadLines(datos.ruta)?, ["12", "8"]);
    return Ok(());
}
```

Un archivo que empieza por `// compile_fail NX-E0412` es una prueba de que ese programa **no** compila, y por ese
error: `nexo test` lo da por bueno si todos sus errores llevan ese código. Sirve para fijar lo que el lenguaje o una
librería tienen que rechazar.

`nexo test --doc` comprueba los ejemplos de la documentación: los bloques ```` ```nexo ```` de los `.md` y de los
comentarios de los `.n`. Cada uno es un programa completo. Si detrás hay un bloque ```` ```salida ````, tiene que
escribir justo eso; si no tiene `Main`, solo se comprueba que compile. Detrás de `nexo` se puede poner:

| Palabra | Qué pide |
|---|---|
| `compile_fail NX-E0102` | Que no compile, y por ese error |
| `no_run` | Que compile, sin ejecutarlo |
| `net`, `timeout=5`, `memory=200` | Lo mismo que las opciones, solo para ese ejemplo |

Los ejemplos de esta guía se comprueban así.

## Cambiar un programa sin pararlo

Si guardas un cambio mientras el programa corre, el cambio entra sin reiniciar: las variables, las conexiones y las tareas siguen como estaban. Vale para
`nexo run` y para un ejecutable de `nexo build`. No hay que pedirlo ni preparar nada en el código.

```text
$ nexo run servidor.n
Atendiendo en http://127.0.0.1:8080
recarga hecha: Atender
```

**Se cambia en marcha** el cuerpo de una función, un método o una closure, y el valor de una constante. También se añaden funciones, tipos,
constantes y archivos. Y lo que lleva dentro un `struct` o un `enum`, con los valores que ya hay: está en «Cambiar un tipo con el programa en marcha».

**Pide reiniciar** (`NX-E1701`), y sigue en marcha el programa de antes:

| Cambio | `cause` |
|---|---|
| Un trait: sus requisitos, uno nuevo o uno menos | `trait_reload_unsupported` |
| Un alias (`type A = …`) | `alias_reload_unsupported` |
| Quitar una función, un tipo o una constante | `declaration_removed` |
| La firma de una función o el tipo de una constante | `signature_changed` |
| Un `with`, un `from(…)`, quién lo ve (`pub`, `pub(package)`), o los atributos o parámetros de un tipo | `contracts_changed` |
| Lo que lleva un tipo, si hay un valor vivo que no se puede convertir | `frame_layout_changed` |
| Lo mismo, si su `Upgrade` dio `Err` o falló | `upgrade_failed` |

Si el programa nuevo no compila, salen sus errores y sigue el anterior.

**Cuándo se nota.** El cambio entra al momento, todo a la vez, y desde entonces quien llama a una función llama a la nueva. Lo que está a medias:

- **Un bucle**, como el de un servidor o el de una tarea que no acaba: termina la vuelta con el código de antes y empieza la siguiente con el
  nuevo, con sus variables. Lo de antes del bucle no se repite. Si no se puede seguir en el bucle nuevo, porque usa una variable que se crea antes
  de entrar en él y no estaba, o porque ahora hay más bucles o menos a su lado, esa función sigue con su código hasta que acabe, y un aviso lo dice.
- **Lo que no está en un bucle, y un `gen` empezado**, acaban con el código de antes.

**Para un programa que lo lee**, `nexo run --json programa.n` escribe en la salida de errores una línea por aviso, `{"reload": …}`:
`applied` (con `functions`, y `converted` si cambió un tipo), `waiting` (un cambio de tipo espera a que acabe algo: `types` y `reason`; al entrar sale
`applied`), `kept` (una función en marcha sigue con lo de antes: `function` y `reason`), `restart` (con `cause`, `changed_fields` y
`changes`), `invalid` (con `errors`, como los de `check --json`) o `unchanged`. Después de `applied`, la siguiente llamada ya es a la función nueva.

**Un ejecutable** hace lo mismo, con esto suyo:

- Empieza siempre con el código con que se construyó, y toma los cambios que se guarden mientras corre. Para que se queden, constrúyelo otra vez.
- Una función corta puede ir copiada dentro de quien la llama: cambia cuando quien la llama empieza otra vuelta o se la vuelve a llamar.
- No lleva las partes de Nexo ni de C que no usa. Si el cambio pide una, como la red o los hilos en un programa que no los tenía, pide reiniciar: hay que
  construirlo otra vez.
- Los avisos salen igual; en JSON, con la variable de entorno `NEXO_RELOAD=json`.

**Solo se recarga donde se construyó**, con el mismo usuario y mientras estén el código y `nexo`: `nexo build` deja en su caché con qué se hizo, y el
ejecutable lo busca al empezar. En cualquier otro equipo no lo encuentra y corre como uno normal: no mira archivos, no abre puertos y no acepta código de
nadie. Quien pueda escribir en tu código o en esa caché puede cambiar el programa en marcha; en un servidor donde eso importe, constrúyelo sin recarga.

**Para quitarla**: `nexo build --no-hot programa.n`, y `nexo run --no-hot programa.n` si no quieres que mire los archivos. Un módulo de Python no la lleva.

### Cambiar un tipo con el programa en marcha

En `nexo run` y en los ejecutables. Se convierten todos los valores vivos de ese tipo, estén donde estén, y entonces entra el código nuevo. O no se toca ninguno.

**Solo, sin escribir nada:** cambiar el orden de los campos o de las variantes, quitar un campo (si hay que cerrarlo, se cierra), añadir una variante, y
quitar una que no lleve ningún valor. Y cualquier cambio, si en ese momento no hay valores de ese tipo.

**Con una función:** un campo nuevo, u otro tipo en uno que ya estaba. El tipo de antes se deja escrito con otro nombre, igual que era, y se dice cómo se pasa:

```nexo
use std.reload;

struct UsuarioV1 {
    nombre: String;
    visitas: I64;
}

struct Usuario {
    nombre: String;
    visitas: I64;
    activo: Bool;
}

impl reload.Upgrade<UsuarioV1> for Usuario {
    fn Upgrade(old: view UsuarioV1) -> Result<Usuario, String> with no_block, no_suspend, no_io {
        return Ok(Usuario(old.nombre, old.visitas, old.visitas > 0));
    }
}

fn Main() {
    match Usuario.Upgrade(UsuarioV1("Ana", 3)) {
        Ok(u) => {
            Print("{u.nombre} {u.activo}");
        },
        Err(e) => {
            Print(e);
        }
    }
}
```

```salida
Ana true
```

Si falta la función, el aviso trae escrito lo que hay que poner. Si lleva dentro otro tipo que también cambia, el de antes va con el de antes: `ds: List<DireccionV1>`, y
se convierte llamando a su `Direccion.Upgrade(d)?`. Cuando el cambio ha entrado, los `V1` y sus `impl` se pueden borrar.

- **Si una conversión da `Err` o falla**, no cambia ninguna, no se cierra nada y el programa sigue como estaba. El aviso dice el motivo.
- **Si algo está usando por dentro un valor que se hace de nuevo**, o una función en marcha no puede seguir en la nueva, el cambio espera, y el programa sigue
  mientras con lo de antes. Un `edit` al valor entero no estorba.
- **Piden reiniciar:** un tipo con algo que cerrar que necesite `Upgrade`, porque habría dos; uno que sea la clave de un `Map`; y uno en una región o en un bloque de
  `std.mem`.

En un ejecutable hay dos diferencias. Con un valor de ese tipo en una región o en un bloque de `std.mem`, en vez de pedir reiniciar, espera a que ya no lo haya. Y espera también si
hay un `gen` empezado, o una función en mitad de una cuenta larga o de algo de fuera que no acaba. El aviso dice a qué espera; si eso no va a acabar nunca, reinicia el programa.

## Dar forma al código

`nexo fmt` escribe todos los programas igual: sangría de cuatro espacios, una sentencia por línea y `;` donde
toca. Solo cambia espacios y puntuación que no significa nada: los comentarios, los nombres, los números, los
textos y los paréntesis quedan como los escribiste.

| Orden | Qué hace |
|---|---|
| `nexo fmt a.n b.n` | Da forma a esos archivos |
| `nexo fmt carpeta` | A todos los `.n` de la carpeta y de las que tiene dentro, menos las ocultas |
| `nexo fmt carpeta --check` | No escribe nada. Dice cuáles no tienen la forma y termina con código 1 |
| `nexo fmt a.n --fix-names` | Además cambia los nombres que no siguen la convención, en todo el programa |
| `nexo fmt a.n --add-contracts` | Además escribe los contratos que faltan, sin prometer nada |

```
struct Punto{x:I64,y:I64}
fn Suma(p:view Punto)->I64{return p.x+p.y;}   // las dos
```

pasa a ser

```nexo
struct Punto {
    x: I64;
    y: I64;
}

fn Suma(p: view Punto) -> I64 {
    return p.x + p.y;
} // las dos
```

- Un archivo con errores de sintaxis no se toca, y ves el error de siempre.
- No se parte ni se mira el ancho de las líneas: una lista escrita en varias vuelve a una sola. Si quieres
  conservarla por filas, pon un comentario al final de una fila o encima.
- Entre declaraciones queda una línea vacía; varias `use` o `const` seguidas pueden ir juntas. Dentro de un
  bloque se respetan las líneas vacías que pongas, de una en una.
- `if a then { value: 1; } else { value: 2; }` se abrevia a `if a then 1 else 2`, salvo que haya un comentario.
- Los saltos de línea de Windows y la marca UTF-8 inicial se aceptan. El resultado lleva saltos `LF` y va sin marca.
- También avisa de los nombres que no siguen la convención: tipos, funciones y lo público y lo del paquete en `PascalCase`;
  variables, parámetros y campos o constantes privados en `camelCase`; módulos en minúsculas. No los cambia si no
  se lo pides, pero con `--check` cuentan como fallo. Un `_` delante de una variable que no usas está bien.

### Corregir los nombres

`nexo fmt principal.n --fix-names` cambia cada nombre donde se declara y donde se usa, también en los módulos, en los
argumentos con nombre y dentro de `"{…}"`. Dale el archivo principal, o la carpeta. Los comentarios no los toca.

```
principal.n:3:4: `leer_todo` ahora es `LeerTodo`, en 4 sitios
```

Antes de escribir vuelve a comprobar el programa: cada nombre tiene que referirse a lo mismo y el código, ser igual.
Si un nombre nuevo ya existe, taparía a otro o quedaría tapado, no cambia **ningún** archivo y te dice cuál es y con qué
choca. Cámbialo tú y repite. Tampoco cambia nada si el programa tiene errores, o si un módulo lo usa otro programa que
no le has dado: pásalos juntos.

Hay nombres que deja como están, y lo dice, porque cambiarlos cambiaría lo que hace el programa:

- Los de un tipo con `@derive(Format)` o `@derive(JsonEncode)`, que salen en pantalla o en el JSON. Un campo con
  `@json(name: "…")` ya no depende de su nombre en el JSON, y se puede cambiar.
- Una función que pasaría a llamarse `Main`, o `Test…` y sería una prueba.
- Los módulos: cambia tú el nombre del archivo.

### Añadir los contratos

Sin `with` en una función `pub`, o en una función recibida, un programa no compila. `--add-contracts` lo escribe donde falte con
`unrestricted`: no promete nada, así que el programa hace lo mismo. Con `--check` solo dice dónde falta.

## La biblioteca

| Módulo | Para qué |
|---|---|
| `std.console` | `Println`, `Print`, `PrintError`, `ReadLine`, `ReadBytes`, `WriteBytes`, `Flush`, `Ask`, `InputIsTerminal`, `OutputIsTerminal`, `ErrorIsTerminal` |
| `std.process` | Otros programas: `New`, `Arg`, `Run`, `Output`, `Start` |
| `std.env` | `Get`, `Path`, `Paths`, `CurrentDir`, `TempDir`, `Program`, `IsWindows` |
| `std.cli` | Argumentos y opciones declarados, con su ayuda: `New`, `Parse`, `ParseFrom`, `Exit`, `Status`; sueltos, `Args`, `Paths` y `Get` |
| `std.fs` | `ReadText`, `ReadLines`, `WriteText`, `WriteLines`, `AppendText`, `ReadBytes`, `WriteBytes`, `AppendBytes`, `OpenRead`, `OpenWrite`, `OpenNew`, `Exists`, `IsDir`, `Size`, `ListDir`, `CreateDir`, `Delete`, `DeleteDir`, `Rename`, `RealPath`, `Modified`, `CopyRights`; y lo mismo con `Path`, para las rutas que no son texto |
| `std.core` | De `I64` a otro entero, con error si no cabe: `U8`, `U32`, `I32`…; y `FillArray`, `MakeArray`, `CopyArray`, `FillList`, `MakeList` y `Each` |
| `std.parse` | De texto a número: `I64`, `U64`, `F64`, `F32`, `LooseF64`, `LooseF32` |
| `std.text` | `Join`, `Fixed`, `General`, `ReadF64`, `ReadF32`, `NumberAt`, `ScalarAt`, `FromI64`, `FromF64`, `FromScalars`, `FromBytes`, `CheckUtf8`, `IsLetter` |
| `std.map` | `New`, para crear un `Map` |
| `std.table` | `Table`, por filas (`Aos`) o por columnas (`Soa`) |
| `std.memory` | Listas en una región: `NewList`, `CopyList`, `Free` |
| `std.atomic` | Un número que cambian varias tareas a la vez: `New`, `Load`, `Store`, `Cas`, `FetchAdd`, `FetchSub` |
| `std.mem` | Bloques de memoria sin iniciar, para un `unsafe mod`: `Allocate`, `Init`, `Take`, `Free`. En cualquiera, `SizeOf` y `AlignOf` |
| `std.alloc` | De dónde sale la memoria: `Allocator`, `Heap` y `NewBudget` |
| `std.persistent` | Versiones que comparten memoria: `PersistentList`, `PersistentMap` e `History` |
| `std.shared` | `Shared`: un valor que comparten varias copias hasta que una lo cambia |
| `std.arena` | Nodos con identificadores que caducan: `New`, `Insert`, `Get`, `Edit`, `EditTwo`, `Remove` |
| `std.math` | `Min`, `Max`, `Abs`, `Sqrt`, `Pow`, `Floor`, `Ceil`, `Round`, `Sin`, `Cos`, `Ln`, `Fma`, `Fmod`, `Hypot`, `Log1p`, `Expm1`, `Frexp`, `Ldexp`, `NextAfter`, `IsFinite`, `Bits`, `Bits32`… |
| `std.time` | `UnixMillis`, `Ticks`, `CpuTicks`, `FromUnixMillis` |
| `std.random` | Números al azar repetibles: `New`, `Below`, `Between` |
| `std.log` | Registro con niveles y campos: `Console`, `File`, `Memory`, `Hide` para secretos |
| `std.json` | `Encode`, `EncodePretty`, `Decode`, `Parse` |
| `std.http` | `Bind`, `Serve`, `Get`, `Post`, `Send`, `UrlEncode`; `NewClient`, que reutiliza conexiones; para `async`, `Attend`, `AttendAsync`, `GetAsync`, `PostAsync`, `SendAsync`, y por partes `AttendParts`, `Open` y `Upload` |
| `std.net` | Conexiones TCP: `Listen`, `Connect`; para `async`, `Open` y `Next` |
| `std.tls` | En quién se confía, `Trust`, y con qué certificado se sirve, `Identity` |
| `std.task` | Trabajos `async`: `Run`, `Sleep`, `Yield`, `All`, `Timeout`, `NewMutex`, `NewChannel`, `Actor` |
| `std.test` | Pruebas: `Check`, `NotEqual`, `Near`, `Contains`, `Value`, `Error`, `TempDir`, `Fixture`, y `StorageOf` para ver dónde está un texto |
| `std.app` | Errores: `Error`, `Fail`, `Describe`, `Report` |
| `std.reload` | `Upgrade`: pasar un valor vivo al tipo nuevo, al cambiar un programa en marcha |

`nexo doc std.json` enseña un módulo con sus firmas y explicaciones, y `nexo doc std.prelude`, lo que está siempre.

## Programas de ejemplo

En `ejemplos/`, los cortos: contar palabras, sumar un CSV, una lista de tareas, buscar en carpetas, adivinar un
número y un servidor web con notas. Y los largos, de los que se puede copiar cómo se hace algo:

| Programa | De qué es modelo |
|---|---|
| `interprete.n` | Leer un lenguaje: tokens, árbol y ejecución, con errores que dicen la línea |
| `inventario/` | Varios módulos, CSV, un trait propio y un informe |
| `sitio/` | De Markdown a HTML: recorrer carpetas, plantillas y un recurso que avisa si algo se interrumpe |
| `rutas.n` | Genéricos y traits con tipo asociado: cola de prioridad y A*; un árbol en una arena; una región |
| `registros.n` | Leer un registro grande, agrupar y ordenar por una clave; compresión Huffman, bit a bit |
| `lista/` | Una colección propia con memoria pedida a mano, y con un tope de bytes |
| `sha256.n` | Leer archivos cualesquiera, operaciones de bits y tablas calculadas al compilar |
| `tablero.n` | API JSON que guarda en un archivo, con su cliente y sus pruebas sin red |
| `calculo.n` | Cálculo largo: operadores propios, matrices, un trazador de rayos y tablas |
| `hoja.n` | Hoja de cálculo: fórmulas, valores guardados y ciclos entre celdas |
| `maquina.n` | Ensamblador y máquina virtual, con límites y su pila en una región |
| `cache.n` | Clave y valor por TCP, con caducidad; el reloj es un trait, y las pruebas usan uno de mentira |
| `particulas.n` | Repartir un cálculo entre los procesadores: cada tarea lee el estado anterior y da su parte del nuevo |

Y tres aplicaciones enteras, en `ejemplos/validacion`. Cada una tiene un `sencilla.n` y un `main.n`, que es la misma después de
pedirle más; lo que calculan está escrito una vez, en `nucleo.n`:

| Aplicación | De qué es modelo |
|---|---|
| `envios/` | Una orden: leer, validar, agrupar e informar. Campos en una región que se reutiliza, códigos de salida y un módulo para Python |
| `almacen/` | Un servidor con estado: apartar mientras se espera a otro servidor, devolver lo apartado si se cancela, límites, leer una versión mientras se sigue vendiendo, HTTPS. `carga.n` lo pone a prueba |
| `tela/` | Una simulación: el mismo bucle sin reservas por filas o por columnas, puntos con identificador que se pueden quitar, y otra tarea que dibuja |

En `sha256.n`, el ejecutable lee unos 200 MB por segundo. En `calculo.n`, el ejecutable tarda lo mismo que C en simular cuerpos, y también en multiplicar matrices, aunque
comprueba cada índice y cada cuenta. `medidas/calculo.c` es lo mismo en C. En `ejemplos/paquetes` hay un programa que usa una librería,
y en `ejemplos/python`, un módulo para Python.

## Lo que todavía no hay

En la biblioteca: CSV, expresiones regulares, compresión, HTTP/2 y WebSocket. Tampoco un sitio de donde bajar paquetes: las dependencias son carpetas de
tu disco. Un mapa entero no se puede imprimir ni comparar: se recorre con `Entries()`.

En el lenguaje: tuplas, textos de varias líneas, números en hexadecimal y `%` con decimales (está `math.Fmod`).
