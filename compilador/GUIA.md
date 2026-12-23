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
    if unidades > 2 and precio < 20.0 { Print("Envío gratis"); } else { Print("Envío aparte"); }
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
    for i in 0..<numeros.Len() { numeros[i] *= 2; }
}

fn Main() {
    var numeros = [3, 1, 2];
    Doblar(edit numeros);
    edit numeros.Push(5);
    edit numeros.Sort();
    let copia = numeros;
    edit numeros.Clear();
    Print(copia);
    for n in copia { Print(n); }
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
            Forma.Circulo(centro, radio) => { value: 3.14 * radio * radio; },
            Forma.Caja(ancho, alto) => { value: ancho * alto; }
        };
    }
}

fn Main() {
    let formas = [Forma.Circulo(Punto(x: 0.0, y: 0.0), 2.0), Forma.Caja(3.0, 4.0)];
    for f in formas { Print(f.Area()); }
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
    if edad < 0 { return Err(app.Fail("la edad no puede ser negativa")); }
    return Ok(edad);
}

fn Main() {
    Print(Edad(" 42 "));
    Print(Edad("x").Or(18));
    match Edad("-3") {
        Ok(edad) => { Print(edad); },
        Err(error) => { Print(app.Report(error)); }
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
    for e in votos.Entries() { Print("{e.Key}: {e.Value}"); }
    Print(votos.Has("Eva"));
}
```
```salida
Ana: 2
Luis: 1
false
```

Se recorren en el orden en que se añadieron las claves.

## Consola y archivos

```nexo
use std.app;
use std.console;
use std.fs;

fn Main() -> Result<(), app.Error> {
    let nombre = console.Ask("¿Cómo te llamas? ")?;
    fs.AppendText("visitas.txt", "{nombre}\n")?;
    for linea in fs.ReadLines("visitas.txt")? { console.Println("- {linea}")?; }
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
struct Libro { titulo: String; paginas: I64; }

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

```nexo
use std.app;
use std.http;

fn Atender(req: view http.Request) -> Result<http.Response, app.Error> {
    if req.Path != "/" { return Ok(http.Response.Text(404, "No existe")); }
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
| `std.app` | Errores: `Error`, `Fail`, `Describe`, `Report` |

Cada función lleva su explicación en `std/<módulo>.n`.

## Programas de ejemplo

En `ejemplos/` hay seis: contar palabras, sumar un CSV, una lista de tareas, buscar en carpetas, adivinar un
número y un servidor web con notas.

## Lo que todavía no hay

HTTPS, varios hilos, archivos por partes (se leen enteros) y paquetes de terceros. Un mapa entero no se puede
imprimir ni comparar: se recorre con `Entries()`.
