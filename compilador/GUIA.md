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
| `nexo check hola.n` | Solo busca errores |
| `nexo repl` | Abre la consola: escribes código y ves el resultado, como en «Probar cosas en la consola» |
| `nexo fmt hola.n` | Le da la forma oficial, sin cambiar lo que hace |
| `nexo lsp` | Lo usa tu editor para ayudarte mientras escribes, como en «En tu editor» |
| `nexo test` | Ejecuta las pruebas de la carpeta, como en «Probar tu código» |
| `nexo build hola.n` | Crea un ejecutable. Necesita un compilador de C; en Windows valen las Build Tools de Visual Studio |

`run` es cómodo para probar. Para trabajos pesados usa `build`: el ejecutable va muchas veces más rápido.

## Valores y texto

`let` no cambia; `var` sí. El tipo se deduce, salvo en una lista vacía, donde hay que escribirlo.

```nexo
fn Main() {
    let precio = 19.5;
    var unidades = 2;
    unidades += 1;
    let compras: Array<String> = [];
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

- Los enteros son `I64` y los decimales `F64`. No se mezclan solos: se convierte con `F64(n)` o `I64(x)`.
- Un entero que se desborda, un índice fuera de rango o dividir por cero paran el programa y dicen la línea.
- Dentro de un texto, `{...}` admite cualquier expresión. Una llave literal se escribe `{{`.

Métodos de texto: `Trim`, `Split`, `Lines`, `Words`, `Contains`, `StartsWith`, `EndsWith`, `IndexOf`, `Replace`,
`ToUpper`, `ToLower`, `PadStart`, `PadEnd`, `Repeat`, `RemovePrefix`, `RemoveSuffix`. Están todos en
`std/prelude.n`.

## Leer, cambiar o quedarse con un valor

Cada parámetro dice qué hace con lo que recibe: `view` lo lee, `edit` lo cambia y `move` se lo queda. Al llamar
a algo que cambia un valor se escribe `edit`, y así se ve en el código quién puede tocar qué.

```nexo
fn Doblar(numeros: edit Array<I64>) {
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

## Tipos propios

```nexo
struct Punto {
    x: F64;
    y: F64;
}

enum Forma {
    Circulo(Punto, F64),
    Caja(F64, F64)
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
    let formas = [Forma.Circulo(Punto(x: 0.0, y: 0.0), 2.0), Forma.Caja(3.0, 4.0)];
    for f in formas {
        Print(f.Area());
    }
}
```
```salida
12.56
12.0
```

- `match` obliga a tratar todos los casos. También mira números y textos: `"salir" => { … }`, y `_` para el resto.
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

Si `Main` devuelve un error, el programa lo explica y termina con código 1, por ejemplo
`error: no existe el archivo o la carpeta: ventas.txt (-9201)`.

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
}
```
```salida
Ana: 2
Luis: 1
false
```

Se recorren en el orden en que se añadieron las claves.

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

fn Total<T: Precio>(cosas: view Array<T>) -> I64 {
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

Los métodos que `extend` añade a un tipo de otro módulo se activan donde se usan: `use extension mimodulo.I64;`.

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
fn Tabla() -> Array<I64> {
    var t: Array<I64> = [];
    for i in 1..=4 {
        edit t.Push(i * i);
    }
    return t;
}

const cuadrados: Array<I64> = comptime Tabla();

fn Main() {
    Print(cuadrados[1..<3]);
    let tope: U8 = 250;
    Print(tope.TryAdd(10));
    Print(tope.WrappingAdd(10));
    Print(tope.SaturatingAdd(10));
}
```
```salida
[4, 9]
Err(30)
4
255
```

- Una porción es una lista nueva. Salirse de la lista para el programa.
- `Try` da un `Result` (el 30 es el código de «no cabe»), `Wrapping` da la vuelta y `Saturating` se queda en el límite. Los tres valen para sumar, restar
  y multiplicar cualquier entero.
- Una constante se calcula al compilar. Por eso no puede leer archivos, escribir ni mirar la hora.

## Promesas de una función

`with` promete lo que una función no hará, y el compilador lo comprueba también en todo lo que llame.

```nexo
fn Media(xs: view Array<F64>) -> F64 with no_alloc, no_io {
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

`no_alloc` es no reservar memoria; `no_io`, no leer ni escribir fuera; `no_block`, no esperar. Sin `with` no se promete
nada.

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

## JSON y red

`@derive(JsonEncode)` permite convertir un tipo propio. Al leer, `Get` y `At` dan `Null` si algo no está, así que
se encadenan y se mira el valor al final.

```nexo
use std.app;
use std.json;

@derive(JsonEncode)
struct Libro {
    titulo: String;
    paginas: I64;
}

fn Main() -> Result<(), app.Error> {
    Print(json.Encode([Libro("Rayuela", 600)])?);
    let dato = json.Parse("{{\"autor\": {{\"nombre\": \"Julio\"}}}}")?;
    Print(dato.Get("autor").Get("nombre").AsText().Or("anónimo"));
    return Ok(());
}
```
```salida
[{"titulo":"Rayuela","paginas":600}]
Julio
```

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

Para pedir: `http.Get("http://127.0.0.1:8080/?nombre=Ana")?` da una respuesta con `Status`, `Body` y `Header(nombre)`.

- `127.0.0.1` solo atiende a este equipo; `0.0.0.0`, a toda la red.
- El servidor atiende las peticiones de una en una, y todo tiene un máximo de tamaño y de tiempo que se puede cambiar.
- Los cuerpos son texto UTF-8: todavía no se pueden enviar ni recibir imágenes. `https://` tampoco está.
- `std.net` da la conexión TCP sin HTTP. Conexiones y puertos se cierran solos.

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

@extern("panel_abrir") pub fn Abrir(titulo: view String) -> Panel;
extend Panel {
    @extern("panel_al_pulsar") pub fn AlPulsar<F: CallMut(view I32) -> ()>(self: edit, aviso: move F);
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
| `view Array<U8>` | `const uint8_t*`; el tamaño se pasa aparte |
| `Option<Panel>`, `Option<String>` | lo mismo, y `None` es `NULL` |
| `edit Option<Panel>` | `panel**`, donde C deja el puntero |
| `view F` o `edit F` de una closure | función y `void*`, para usarla durante la llamada |
| `move F` de una closure | igual, y C se la queda hasta que se cierre el recurso que crea o recibe esa función |

C recibe la closure como dos argumentos seguidos, la función y un `void*`, y devuelve ese `void*` como último argumento.
Una closure que cambia lo que capturó con `copy` o `move` guarda su propio estado entre avisos.

`nexo run` compila antes estos programas, así que necesita un compilador de C. No se admiten funciones con un número
variable de argumentos ni avisos desde otro hilo: para eso, escribe un archivo `.c` que haga de puente.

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
xs : Array<I64>
nexo> edit xs.Sort()
nexo> xs
[1, 2, 3] : Array<I64>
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
| `:load hola.n` | Carga un archivo con sus módulos. Después puedes llamar a `Main()` o a cualquier función |
| `:reset` | Cierra lo que haya abierto y empieza de cero |
| `:cancel` | Olvida lo que llevas escrito de una entrada |
| `:quit` | Sale. También vale el final de la entrada: Ctrl+Z e Intro en Windows, Ctrl+D en los demás |

Ctrl+C para lo que se esté ejecutando y conserva la sesión. Con `nexo repl < guion.txt` se ejecuta un guion, sin
indicadores. La consola no llama a librerías de C.

## Probar tu código

Una prueba es una función sin parámetros cuyo nombre empieza por `Test`. Va junto al código que prueba, en cualquier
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
se puede ejecutar, porque lleva parámetros o devuelve otra cosa, da un aviso.

- `AssertEq(a, b)` y `Fail("motivo")` están siempre. `std.test` añade `Check`, `NotEqual`, `Near` para decimales,
  `Contains`, y `Value` y `Error`, que sacan lo que hay en un `Result` y fallan si es lo contrario.
- Cada prueba corre en su propio proceso, una detrás de otra, sin nada en la entrada. Si una se cuelga o se cierra de
  golpe, las demás siguen. Lo que escribe solo se enseña si falla.
- Las rutas parten de la carpeta del archivo principal del programa. Para escribir archivos, `test.TempDir()` da una
  carpeta vacía que se borra al acabar.
- Lo que varias pruebas necesiten preparar va en una función normal que lo devuelva; si hay que recogerlo después,
  en un tipo con `impl Resource`.
- Los programas con librerías de C se compilan antes, y una librería de C no tiene cerrada la red. En macOS no se
  vigila la memoria.

`nexo test --doc` comprueba los ejemplos de la documentación: los bloques ```` ```nexo ```` de los `.md` y de los
comentarios de los `.n`. Cada uno es un programa completo. Si detrás hay un bloque ```` ```salida ````, tiene que
escribir justo eso; si no tiene `Main`, solo se comprueba que compile. Detrás de `nexo` se puede poner:

| Palabra | Qué pide |
|---|---|
| `compile_fail NX-E0102` | Que no compile, y por ese error |
| `no_run` | Que compile, sin ejecutarlo |
| `net`, `timeout=5`, `memory=200` | Lo mismo que las opciones, solo para ese ejemplo |

Los ejemplos de esta guía se comprueban así.

## Dar forma al código

`nexo fmt` escribe todos los programas igual: sangría de cuatro espacios, una sentencia por línea y `;` donde
toca. Solo cambia espacios y puntuación que no significa nada: los comentarios, los nombres, los números, los
textos y los paréntesis quedan como los escribiste.

| Orden | Qué hace |
|---|---|
| `nexo fmt a.n b.n` | Da forma a esos archivos |
| `nexo fmt carpeta` | A todos los `.n` de la carpeta y de las que tiene dentro, menos las ocultas |
| `nexo fmt carpeta --check` | No escribe nada. Dice cuáles no tienen la forma y termina con código 1 |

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
- También avisa de los nombres que no siguen la convención: tipos, funciones y lo público en `PascalCase`;
  variables, parámetros y campos o constantes privados en `camelCase`; módulos en minúsculas. No los cambia, pero
  con `--check` cuentan como fallo. Un `_` delante de una variable que no usas está bien.

## En tu editor

La extensión de VS Code está en `editor/nexo.vsix`, y `instalar.cmd` la deja junto a `nexo.exe`. Para instalarla, abre VS Code, entra en Extensiones, pulsa los tres
puntos de arriba, elige «Instalar desde VSIX…» y busca ese archivo. O, en una consola:

```
code --install-extension editor/nexo.vsix
```

Busca `nexo` en el PATH y donde lo deja `instalar.cmd`. Si está en otro sitio, escribe su ruta en el ajuste `nexo.ruta`.
Al abrir un `.n`:

| Haz esto | Y verás |
|---|---|
| Escribir | Los errores, subrayados: los mismos que da `nexo check`, con su código y su ayuda. Si cambias un módulo, también los de quien lo usa |
| Pasar el ratón por un nombre | Su declaración, su explicación, el contrato que promete y lo que hace hoy: si reserva memoria, lee, escribe o espera, y por qué |
| F12, o Ctrl y clic | Dónde se declara, también dentro de la biblioteca |
| Ctrl+Espacio, o un punto | Lo que puedes escribir ahí: campos, métodos, variables, módulos |
| Mayús+Alt+F | El archivo con la forma de `nexo fmt` |

- Funciona con el código a medio escribir: un error no quita la ayuda en el resto.
- Un archivo que otro carga con `mod` se mira dentro de su programa. Vale lo que hay en el editor, aunque no esté guardado.
- Si algo no contesta, mira «Ver › Salida › Nexo». «Nexo: Reiniciar la ayuda del editor», con Ctrl+Mayús+P, empieza de
  nuevo.

Para otro editor con LSP, la orden es `nexo lsp`, que habla por la entrada y la salida estándar. Todavía no cambia un
nombre en todo el programa, ni busca sus usos, ni aplica arreglos.

## La biblioteca

| Módulo | Para qué |
|---|---|
| `std.console` | `Println`, `Print`, `PrintError`, `ReadLine`, `Ask` |
| `std.cli` | Argumentos: `Args`, `Get`, `Positional`, `Require` |
| `std.fs` | `ReadText`, `ReadLines`, `WriteText`, `WriteLines`, `AppendText`, `Exists`, `IsDir`, `Size`, `ListDir`, `CreateDir`, `Delete`, `DeleteDir`, `Rename` |
| `std.parse` | De texto a número: `I64`, `F64` |
| `std.text` | `Join`, `Fixed`, `FromI64`, `FromF64`, `FromScalars`, `FromBytes` |
| `std.map` | `New`, para crear un `Map` |
| `std.math` | `Sqrt`, `Pow`, `Floor`, `Ceil`, `Round`, `Sin`, `Cos`, `Ln`… |
| `std.time` | `UnixMillis`, `Ticks`, `FromUnixMillis` |
| `std.random` | Números al azar repetibles: `New`, `Below`, `Between` |
| `std.json` | `Encode`, `EncodePretty`, `Parse` |
| `std.http` | `Bind`, `Serve`, `Get`, `Post`, `Send`, `UrlEncode` |
| `std.net` | Conexiones TCP: `Listen`, `Connect` |
| `std.test` | Pruebas: `Check`, `NotEqual`, `Near`, `Contains`, `Value`, `Error`, `TempDir` |
| `std.app` | Errores: `Error`, `Fail`, `Describe`, `Report` |

Cada función lleva su explicación en `std/<módulo>.n`.

## Programas de ejemplo

En `ejemplos/` hay seis: contar palabras, sumar un CSV, una lista de tareas, buscar en carpetas, adivinar un
número y un servidor web con notas.

## Lo que todavía no hay

HTTPS, varios hilos, archivos por partes (se leen enteros) y paquetes de terceros. Un mapa entero no se puede
imprimir ni comparar: se recorre con `Entries()`.
