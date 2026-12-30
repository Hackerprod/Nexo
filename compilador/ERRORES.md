# Los errores de Nexo, uno por uno
Cada error del compilador lleva un código, `error[NX-E0105]`. Aquí está qué significa, un programa que lo da y el mismo programa arreglado. Esto es lo que
enseña `nexo explain NX-E0105`; con `--json`, para otro programa, y sin código, la lista entera.

## NX-E0000: Fallo del compilador

El compilador ha llegado a algo que no debería ocurrir. No es culpa del programa: guarda el código que lo provoca y cuéntalo en las incidencias de Nexo.

## NX-E0001: Un carácter, número o texto mal escrito

Hay algo que ni siquiera forma una palabra del lenguaje: un carácter que Nexo no usa, un número con letras o con `_`, o un texto sin cerrar en su línea. Los nombres llevan letras sin acento, cifras y `_`; dentro de un texto y de un comentario vale cualquier letra.

```nexo compile_fail NX-E0001
fn Main() {
    let n = 1_000;
}
```

```nexo
fn Main() {
    let n = 1000;
    Print(n);
}
```

## NX-E0002: Aquí se esperaba otra cosa

El código no sigue la forma del lenguaje: falta o sobra un símbolo, o una palabra no va en ese sitio. El mensaje dice qué se esperaba y qué hay. Mira también justo antes de lo señalado: lo que falta suele estar ahí.

```nexo compile_fail NX-E0002
fn Main() {
    let xs: List<I64> = [1, 2;
}
```

```nexo
fn Main() {
    let xs: List<I64> = [1, 2];
    Print(xs);
}
```

## NX-E0003: Demasiado grande o demasiado profundo

El programa pasa de un límite que protege al compilador o a la pila: un valor enorme, un tipo con demasiados campos, código anidado demasiadas veces, una función genérica que se llama con tipos cada vez mayores o una constante que cuesta demasiado de calcular. Pon lo grande en una `List`, que vive aparte, o parte el código.

```nexo compile_fail NX-E0003
fn Suma(xs: view Array<I64, length: 5000000>) -> I64 {
    return xs[0];
}

fn Main() {}
```

```nexo
fn Suma(xs: view List<I64>) -> I64 {
    return xs[0];
}

fn Main() {
    Print(Suma([1, 2]));
}
```

## NX-E0004: El archivo no se puede leer

Un archivo del programa no existe, no se deja leer o no es texto UTF-8. Mira la ruta y los permisos, o guárdalo como UTF-8 desde tu editor.

## NX-E0005: Falta un `;`

Cada instrucción acaba en `;`. Dos en la misma línea sin él no se pueden separar.

```nexo compile_fail NX-E0005
fn Main() {
    let a = 1 let b = 2;
}
```

```nexo
fn Main() {
    let a = 1;
    let b = 2;
    Print(a + b);
}
```

## NX-E0006: Todavía no está disponible

La idea se entiende, pero esta versión de Nexo no la admite en ese sitio. El mensaje dice cómo escribirlo de otra forma.

```nexo compile_fail NX-E0006
enum Vacio {}

fn Main() {}
```

```nexo
enum Estado {
    Listo
}

fn Main() {
    let e = Estado.Listo;
}
```

## NX-E0101: Este nombre no existe

No hay nada con ese nombre a la vista: ni una variable, ni una función, ni un tipo, ni un módulo. Puede ser una errata, algo que falta importar con `use`, o una variable de un bloque que ya acabó. Si hay un nombre parecido, la ayuda lo propone.

```nexo compile_fail NX-E0101
fn Main() {
    let total = 3;
    Print(totl);
}
```

```nexo
fn Main() {
    let total = 3;
    Print(total);
}
```

## NX-E0102: El tipo no es el que hace falta

Se da un valor de un tipo donde se espera otro, o se usa algo como lo que no es. Nexo no convierte por su cuenta: escribe la conversión, como `F64(n)`, `I64(x)` o `"{n}"`, o cambia el tipo que se pide.

```nexo compile_fail NX-E0102
fn Doble(n: view I64) -> I64 {
    return n * 2;
}

fn Main() {
    Print(Doble("4"));
}
```

```nexo
fn Doble(n: view I64) -> I64 {
    return n * 2;
}

fn Main() {
    Print(Doble(4));
}
```

## NX-E0103: No se sabe de qué es la lista vacía

`[]` no dice qué tipo de elementos lleva, y aquí nada más lo dice. Escribe el tipo de la variable.

```nexo compile_fail NX-E0103
fn Main() {
    let xs = [];
}
```

```nexo
fn Main() {
    let xs: List<I64> = [];
    Print(xs.Len());
}
```

## NX-E0104: Un nombre repetido

En el mismo sitio hay dos cosas que se llaman igual: dos funciones de un módulo, dos variables de un bloque, dos campos o dos nombres de un patrón. Cambia uno.

```nexo compile_fail NX-E0104
fn Main() {
    let n = 1;
    let n = 2;
}
```

```nexo
fn Main() {
    var n = 1;
    n = 2;
    Print(n);
}
```

## NX-E0105: Esto no se puede cambiar

Solo cambia lo que se declara con `var`, lo que se recibe con `edit` y lo que es tuyo. Un `let`, lo recibido con `view` y lo compartido se leen. Declara la variable con `var`, o pide el parámetro con `edit`.

```nexo compile_fail NX-E0105
fn Main() {
    let n = 1;
    n = 2;
}
```

```nexo
fn Main() {
    var n = 1;
    n = 2;
    Print(n);
}
```

## NX-E0107: El número no cabe en su tipo

Un número escrito en el código se sale de lo que admite su tipo. Un `U8` va de 0 a 255; un `I64` llega a unos nueve trillones. Usa un tipo mayor.

```nexo compile_fail NX-E0107
fn Main() {
    let n: U8 = 256;
}
```

```nexo
fn Main() {
    let n: U16 = 256;
    Print(n);
}
```

## NX-E0110: Eso lo pone el lenguaje

Algunas capacidades y métodos no se escriben ni se llaman a mano: `Copy` y `SuspendSafe` los tiene todo valor que puede tenerlos, y `Close` se ejecuta sola. Quita la línea. Para cerrar algo antes de tiempo, usa `Drop`.

```nexo compile_fail NX-E0110
@derive(Copy)
struct Punto {
    x: I64;
}

fn Main() {}
```

```nexo
struct Punto {
    x: I64;
}

fn Main() {
    let a = Punto(1);
    let b = a;
    Print(a.x + b.x);
}
```

## NX-E0111: Los argumentos no encajan

Faltan o sobran argumentos, uno lleva un nombre que la función no tiene, o se da dos veces. Los que no llevan nombre van primero y en orden; los demás, con el suyo.

```nexo compile_fail NX-E0111
fn Area(ancho: view I64, alto: view I64) -> I64 {
    return ancho * alto;
}

fn Main() {
    Print(Area(2, altura: 3));
}
```

```nexo
fn Area(ancho: view I64, alto: view I64) -> I64 {
    return ancho * alto;
}

fn Main() {
    Print(Area(2, alto: 3));
}
```

## NX-E0112: `Main` no vale como entrada

Un programa empieza en `fn Main()`. No lleva parámetros, no es `async` y devuelve nada o un `Result<(), E>`. Los argumentos se leen con `cli.Args()`, y lo `async` se ejecuta con `task.Run`.

```nexo compile_fail NX-E0112
fn Main(args: view List<String>) {
    Print(args);
}
```

```nexo
use std.cli;

fn Main() {
    Print(cli.Args().Len());
}
```

## NX-E0113: No se puede deducir el tipo

Falta algo para saber un tipo: el argumento de tipo de una función genérica, o el de un valor que no lo dice solo. Escríbelo.

```nexo compile_fail NX-E0113
fn Vacia<T>() -> List<T> {
    return [];
}

fn Main() {
    let xs = Vacia();
}
```

```nexo
fn Vacia<T>() -> List<T> {
    return [];
}

fn Main() {
    let xs = Vacia<I64>();
    Print(xs.Len());
}
```

## NX-E0114: Un resultado que nadie mira

Un `Result` puede llevar un error, un trabajo `async` no empieza hasta que alguien lo espera, y una tarea se cancela si nadie se queda con ella. Mira el resultado con `?` o con `match`, espera el trabajo con `await`, o di que no te importa con `Drop(…)`.

```nexo compile_fail NX-E0114
fn Guarda() -> Result<(), I64> {
    return Err(1);
}

fn Main() {
    Guarda();
}
```

```nexo
fn Guarda() -> Result<(), I64> {
    return Err(1);
}

fn Main() {
    match Guarda() {
        Ok(_) => {},
        Err(e) => {
            Print("no se pudo: {e}");
        }
    }
}
```

## NX-E0115: `?` en una función que no devuelve un fallo

`?` sale de la función con el error, así que la función tiene que devolver un `Result`, o una `Option` si lo que lleva `?` es una `Option`. Cambia lo que devuelve, o mira el error ahí mismo con `match` o con `.Or(…)`.

```nexo compile_fail NX-E0115
fn Lee() -> Result<I64, I64> {
    return Ok(1);
}

fn Main() {
    Print(Lee()?);
}
```

```nexo
fn Lee() -> Result<I64, I64> {
    return Ok(1);
}

fn Main() -> Result<(), I64> {
    Print(Lee()?);
    return Ok(());
}
```

## NX-E0201: Esto no se puede copiar

Un archivo, una conexión o cualquier tipo con limpieza propia tiene un solo dueño: si se copiara, se cerraría dos veces. Entrégalo con `move`, o préstalo con `view` o `edit`.

```nexo compile_fail NX-E0201
struct Puerta {
    n: I64;
}

impl Resource for Puerta {
    fn Close(self: edit) with no_suspend {}
}

fn Main() {
    let a = Puerta(1);
    let b = a;
}
```

```nexo
struct Puerta {
    n: I64;
}

impl Resource for Puerta {
    fn Close(self: edit) with no_suspend {}
}

fn Main() {
    let a = Puerta(1);
    let b = move a;
    Print(b.n);
}
```

## NX-E0202: Se usa algo que ya se entregó

Después de `move`, o de `Drop`, la variable ya no tiene su valor. Pasa también si se entrega dentro de un bucle: en la segunda vuelta ya no está. Úsala antes de entregarla, entrega una copia, o vuelve a darle un valor.

```nexo compile_fail NX-E0202
fn Guarda(xs: move List<I64>) -> I64 {
    return xs.Len();
}

fn Main() {
    let xs = [1, 2];
    Print(Guarda(move xs));
    Print(xs.Len());
}
```

```nexo
fn Guarda(xs: move List<I64>) -> I64 {
    return xs.Len();
}

fn Main() {
    let xs = [1, 2];
    Print(xs.Len());
    Print(Guarda(move xs));
}
```

## NX-E0412: Se promete `no_alloc` y se reserva memoria

La función, o algo a lo que llama, pide memoria. El mensaje dice el camino hasta ahí. Quita la promesa, recibe ya hecho lo que haga falta, o trabaja sobre un sitio que te presten con `edit`. `nexo check --costs` enseña todos los sitios.

```nexo compile_fail NX-E0412
fn Dobles(xs: view List<I64>) -> List<I64> with no_alloc {
    return xs.Map(fn(x: view I64) -> I64 {
        return x * 2;
    });
}

fn Main() {
    Print(Dobles([1, 2]));
}
```

```nexo
fn Dobla(xs: edit Slice<I64>) with no_alloc {
    for i in 0..<xs.Len() {
        xs[i] = xs[i] * 2;
    }
}

fn Main() {
    var xs = [1, 2];
    Dobla(edit xs);
    Print(xs);
}
```

## NX-E0413: Se promete `no_block` y puede quedarse esperando

La función, o algo a lo que llama, puede esperar a algo de fuera: un archivo, una conexión, un cerrojo o quien lee la consola. `Print` cuenta: en una tubería llena espera. Quita la promesa, o devuelve el dato y que lo escriba otro.

```nexo compile_fail NX-E0413
fn Avisa(n: view I64) with no_block {
    Print(n);
}

fn Main() {
    Avisa(1);
}
```

```nexo
fn Aviso(n: view I64) -> String with no_block {
    return "van {n}";
}

fn Main() {
    Print(Aviso(1));
}
```

## NX-E0414: Se promete `no_suspend` y puede pararse a medias

La función espera con `await`, avanza un generador o hace un trabajo recibido, y ahí puede dejar paso a otras tareas. Quita la promesa, o recibe el resultado ya esperado.

```nexo compile_fail NX-E0414
async fn Dato() -> I64 {
    return 1;
}

async fn Suma() -> I64 with no_suspend {
    return await Dato() + 1;
}

fn Main() {}
```

```nexo
use std.task;

async fn Dato() -> I64 {
    return 1;
}

async fn Suma() -> I64 {
    return await Dato() + 1;
}

fn Main() {
    Print(task.Run(Suma()));
}
```

## NX-E0415: Se promete `no_io` y se habla con el exterior

La función, o algo a lo que llama, escribe, lee, abre o cierra algo de fuera del programa, o mira la hora. Una función con `no_io` solo calcula. Quita la promesa, o saca esa parte.

```nexo compile_fail NX-E0415
fn Suma(a: view I64, b: view I64) -> I64 with no_io {
    Print("sumando");
    return a + b;
}

fn Main() {
    Print(Suma(1, 2));
}
```

```nexo
fn Suma(a: view I64, b: view I64) -> I64 with no_io {
    return a + b;
}

fn Main() {
    Print("sumando");
    Print(Suma(1, 2));
}
```

## NX-E0416: Se promete `no_heap_alloc` y se pide memoria al sistema

Con `no_heap_alloc` la función puede ocupar sitio en una región ya abierta, pero no abrir una ni crear listas o textos nuevos fuera de ella. Recibe la región como parámetro.

```nexo compile_fail NX-E0416
use std.memory;

fn Junta() -> I64 with no_heap_alloc {
    region r(capacity: 100) {
        return 1;
    }
}

fn Main() {}
```

```nexo
use std.memory;
use std.memory.Region;

fn Junta<R: Region>(r: view R) -> I64 with no_heap_alloc {
    var xs = memory.NewList<I64>(using: r);
    edit xs.Push(1);
    return xs.Len();
}

fn Main() {
    region r(capacity: 100) {
        Print(Junta(r));
    }
}
```

## NX-E0417: El contrato está mal escrito

Detrás de `with` van promesas como `no_alloc`, `no_block`, `no_suspend` y `no_io`, cada una una vez, o `unrestricted`, que va sola. En un trabajo `async` y en una función recibida, cada operación dice las suyas: `call(no_io)`.

```nexo compile_fail NX-E0417
fn Suma(a: view I64) -> I64 with no_io, no_io {
    return a + 1;
}

fn Main() {
    Print(Suma(1));
}
```

```nexo
fn Suma(a: view I64) -> I64 with no_alloc, no_io {
    return a + 1;
}

fn Main() {
    Print(Suma(1));
}
```

## NX-E1101: La closure usa algo que no captura

Una closure puede decir entre corchetes qué coge de fuera y cómo: `view` lo mira, `edit` lo cambia, `copy` se lleva una copia y `move` se lo queda. Si los pone, van todos. Añade el que falta, o quita los corchetes: entonces mira lo que use.

```nexo compile_fail NX-E1101
fn Main() {
    let base = 10;
    let f = fn [](x: view I64) -> I64 {
        return x + base;
    };
    Print(f(1));
}
```

```nexo
fn Main() {
    let base = 10;
    let f = fn [copy base](x: view I64) -> I64 {
        return x + base;
    };
    Print(f(1));
}
```

## NX-E1102: Una captura o un parámetro repetidos

La closure nombra dos veces lo mismo entre lo que captura y lo que recibe. Quita uno, o cámbiale el nombre al parámetro.

```nexo compile_fail NX-E1102
fn Main() {
    let base = 10;
    let f = fn [copy base, copy base]() -> I64 { return base; };
    Print(f());
}
```

```nexo
fn Main() {
    let base = 10;
    let f = fn [copy base]() -> I64 {
        return base;
    };
    Print(f());
}
```

## NX-E1104: Algo prestado que saldría de donde vive

Una vista, una closure que mira variables o algo de una región no puede durar más que lo que mira. Aquí se guarda, se entrega o se devuelve a un sitio que dura más. Guarda una copia, como `xs.ToList()`, o captura con `copy` o `move`.

```nexo compile_fail NX-E1104
use std.task;

fn Main() {
    let xs = [1, 2];
    let m = task.NewMutex<Slice<I64>>(xs);
}
```

```nexo
use std.task;

fn Main() {
    let xs = [1, 2];
    let m = task.NewMutex(xs);
    with m.Lock() as dentro {
        Print(dentro.Len());
    }
}
```

## NX-E1105: Ya está prestado

Mientras alguien mira un valor, nadie lo cambia; y mientras alguien lo cambia, nadie más lo toca. Aquí las dos cosas coinciden. Acaba antes con el préstamo, trabaja sobre una copia, o apunta lo que hay que cambiar y hazlo después.

```nexo compile_fail NX-E1105
fn Main() {
    var xs = [1, 2];
    for x in xs {
        edit xs.Push(x);
    }
}
```

```nexo
fn Main() {
    var xs = [1, 2];
    let antes = xs;
    for x in antes {
        edit xs.Push(x);
    }
    Print(xs);
}
```

## NX-E1107: La llamada tiene que decir que cambia o que consume

Quien cambia el objeto se llama con `edit`, y quien se lo queda, con `move`: así se ve en cada llamada. Añade la palabra delante.

```nexo compile_fail NX-E1107
fn Main() {
    var xs = [1];
    xs.Push(2);
}
```

```nexo
fn Main() {
    var xs = [1];
    edit xs.Push(2);
    Print(xs);
}
```

## NX-E1109: Esto no puede ir a otro hilo

En una región con `executor: migrable` las tareas van de un hilo a otro, y no todo lo admite: un generador, algo de una librería de C, o un trabajo del que no se sabe qué lleva dentro. Lanza la tarea en una región sin `migrable`, o dale solo valores que sí puedan ir.

```nexo compile_fail NX-E1109
async fn Caso(f: move Future<I64>) {
    region r(capacity: 0, executor: migrable) {
        let h = r.Spawn(move f);
        await move h;
    }
}

fn Main() {}
```

```nexo
use std.task;

async fn Dato() -> I64 {
    return 1;
}

async fn Caso() {
    region r(capacity: 0, executor: migrable) {
        let h = r.Spawn(Dato());
        Print(await move h);
    }
}

fn Main() {
    task.Run(Caso());
}
```

## NX-E1110: Un generador no guarda préstamos

Un generador sigue vivo después de la llamada que lo crea, así que se queda con lo que recibe: no puede tener algo de otro, ni dar algo que mire dentro de él. Pide sus parámetros con `move`.

```nexo compile_fail NX-E1110
gen fn Uno(xs: view List<I64>) -> I64 {
    for x in xs {
        yield x;
    }
}

fn Main() {}
```

```nexo
gen fn Uno(xs: move List<I64>) -> I64 {
    for x in xs {
        yield x;
    }
}

fn Main() {
    for x in Uno([1, 2]) {
        Print(x);
    }
}
```

## NX-E1111: `?` en una closure sin tipo de vuelta

`?` sale de la closure, no de la función en que está escrita, así que hay que saber qué devuelve. Escríbelo.

```nexo compile_fail NX-E1111
fn Lee(n: view I64) -> Result<I64, I64> {
    return Ok(n);
}

fn Main() {
    let f = fn(n: view I64) {
        Lee(n)?;
    };
    f(1);
}
```

```nexo
fn Lee(n: view I64) -> Result<I64, I64> {
    return Ok(n);
}

fn Main() {
    let f = fn(n: view I64) -> Result<I64, I64> {
        return Ok(Lee(n)? + 1);
    };
    Print(f(1));
}
```

## NX-E1112: En algo público faltan operaciones de una función recibida

Quien usa algo público no ve su código, así que el tipo de una función recibida o guardada dice qué promete al crearla, copiarla, llamarla y soltarla: `create`, `copy`, `call` y `drop`. `nexo fmt --add-contracts` las escribe.

```nexo compile_fail NX-E1112
pub struct Boton {
    pub Accion: dyn (Call() -> () with {call(no_io)});
}

fn Main() {}
```

```nexo
pub struct Boton {
    pub Accion: dyn (Call() -> () with {create(unrestricted), copy(unrestricted), call(no_io), drop(unrestricted)});
}

fn Main() {}
```

## NX-E1113: Una closure de un solo uso donde se piden más

Una closure que entrega lo que capturó solo se puede llamar una vez, y aquí se pide una que se pueda llamar varias. Pide `CallOnce` si solo la llamas una vez, o no entregues lo capturado.

```nexo compile_fail NX-E1113
fn Dos<F: Call() -> List<I64> with {call(unrestricted)}>(f: move F) -> I64 {
    return f().Len() + f().Len();
}

fn Main() {
    let xs = [1];
    let f = fn [move xs]() -> List<I64> {
        return move xs;
    };
    Print(Dos(move f));
}
```

```nexo
fn Dos<F: Call() -> List<I64> with {call(unrestricted)}>(f: move F) -> I64 {
    return f().Len() + f().Len();
}

fn Main() {
    let xs = [1];
    let f = fn [move xs]() -> List<I64> {
        return xs;
    };
    Print(Dos(move f));
}
```

## NX-E1114: Falta qué promete llamar a la función recibida

Si el requisito de una función recibida lleva contrato, tiene que decir qué pasa al llamarla: `call(…)`. Con `call(unrestricted)` no promete nada.

```nexo compile_fail NX-E1114
fn Aplica<F: Call() -> () with {drop(no_io)}>(f: view F) {
    f();
}

fn Main() {
    Aplica(fn() {});
}
```

```nexo
fn Aplica<F: Call() -> () with {call(unrestricted), drop(no_io)}>(f: view F) {
    f();
}

fn Main() {
    Aplica(fn() {});
}
```

## NX-E1201: `await` fuera de una función `async`

Solo una función `async` puede esperar un trabajo sin parar a las demás tareas. Hazla `async`, o ejecuta el trabajo entero con `task.Run`.

```nexo compile_fail NX-E1201
async fn Dato() -> I64 {
    return 1;
}

fn Main() {
    Print(await Dato());
}
```

```nexo
use std.task;

async fn Dato() -> I64 {
    return 1;
}

fn Main() {
    Print(task.Run(Dato()));
}
```

## NX-E1202: Un trabajo `async` tiene que decir qué promete

En una función `async` pública, y donde se guarda o se recibe un `Future` sin saber cuál, el contrato dice qué pasa al prepararlo, hacerlo, cancelarlo y soltarlo: `create`, `resume`, `cancel` y `drop`. `nexo fmt --add-contracts` lo escribe.

```nexo compile_fail NX-E1202
struct Caja {
    f: Future<I64>;
}

fn Main() {}
```

```nexo
struct Caja {
    f: (Future<I64> with {create(unrestricted), resume(unrestricted), cancel(unrestricted), drop(unrestricted)});
}

fn Main() {}
```

## NX-E1204: Algo prestado para cambiarlo cuando la función se para

En `await` y en `yield` la función se para y otros pueden mirar lo suyo, así que no puede tener a medias un cambio. Acaba con el préstamo antes de pararte.

```nexo compile_fail NX-E1204
gen fn Cuenta() -> I64 {
    var x = 0;
    var suma = fn [edit x]() {
        x += 1;
    };
    yield 1;
    edit suma();
}

fn Main() {}
```

```nexo
gen fn Cuenta() -> I64 {
    var x = 0;
    yield 1;
    x += 1;
    yield x;
}

fn Main() {
    for n in Cuenta() {
        Print(n);
    }
}
```

## NX-E1205: Un trabajo `async` que usa algo que acaba antes que él

Un trabajo recuerda lo que se le presta hasta que termina. Aquí se devuelve, se guarda o se lanza, y lo prestado ya no estará. Espéralo en la misma función, o dale el valor con `move`.

```nexo compile_fail NX-E1205
async fn Largo(x: view String) -> I64 {
    return x.ByteLen();
}

fn Prepara() -> Future<I64> {
    let x = "hola";
    return Largo(x);
}

fn Main() {}
```

```nexo
use std.task;

async fn Largo(x: move String) -> I64 {
    return x.ByteLen();
}

fn Prepara() -> Future<I64> {
    let x = "hola";
    return Largo(move x);
}

fn Main() {
    Print(task.Run(Prepara()));
}
```

## NX-E1206: `async` y generador a la vez

Una función `async` espera, y un generador da valores de uno en uno. No se pueden juntar. Para dar valores según llegan entre tareas, usa un canal: `task.NewChannel`.

```nexo compile_fail NX-E1206
async gen fn Datos() -> I64 {
    yield 1;
}

fn Main() {}
```

```nexo
gen fn Datos() -> I64 {
    yield 1;
}

fn Main() {
    for x in Datos() {
        Print(x);
    }
}
```

## NX-E1210: `?` en una tarea que pudo cancelarse

Esperar una tarea lanzada con `Spawn` da `Completed(…)` o `Cancelled`, y `?` no sabe qué hacer con lo segundo. Míralo con `match`.

```nexo compile_fail NX-E1210
async fn Dato() -> I64 {
    return 1;
}

async fn Caso() -> Result<I64, I64> {
    region r(capacity: 0) {
        let h = r.Spawn(Dato());
        let n = await move h?;
        return Ok(n);
    }
}

fn Main() {}
```

```nexo
use std.task;

async fn Dato() -> I64 {
    return 1;
}

async fn Caso() -> Result<I64, I64> {
    region r(capacity: 0) {
        let h = r.Spawn(Dato());
        match await move h {
            Completed(n) => {
                return Ok(n);
            },
            Cancelled => {
                return Err(1);
            }
        }
    }
}

fn Main() {
    Print(task.Run(Caso()));
}
```

## NX-E1212: Una tarea de otra región

Cada tarea pertenece a la región que la lanzó, y solo esa puede cancelarla. Usa el nombre de su región.

```nexo compile_fail NX-E1212
async fn Dato() -> I64 {
    return 1;
}

async fn Caso() {
    region r(capacity: 0) {
        let h = r.Spawn(Dato());
        region s(capacity: 0) {
            s.RequestCancel(h);
        }
        Print(await move h);
    }
}

fn Main() {}
```

```nexo
use std.task;

async fn Dato() -> I64 {
    return 1;
}

async fn Caso() {
    region r(capacity: 0) {
        let h = r.Spawn(Dato());
        r.RequestCancel(h);
        Print(await move h);
    }
}

fn Main() {
    task.Run(Caso());
}
```

## NX-E1213: `yield` fuera de un generador

`yield` da un valor y se queda esperando a que pidan el siguiente: eso solo lo hace una `gen fn`.

```nexo compile_fail NX-E1213
fn Pares() {
    yield 2;
}

fn Main() {}
```

```nexo
gen fn Pares() -> I64 {
    yield 2;
    yield 4;
}

fn Main() {
    for x in Pares() {
        Print(x);
    }
}
```

## NX-E1302: Una rama no entrega su valor

Cuando un `if … then … else` o un `match` se usa como valor, cada rama entre llaves lo da con `value:`. Aquí una acaba sin darlo, o `value:` está donde no hay nada a lo que entregar.

```nexo compile_fail NX-E1302
fn Precio(socio: view Bool) -> I64 {
    return if socio then {
        Print("socio");
    } else 10;
}

fn Main() {
    Print(Precio(true));
}
```

```nexo
fn Precio(socio: view Bool) -> I64 {
    return if socio then {
        Print("socio");
        value: 8;
    } else 10;
}

fn Main() {
    Print(Precio(true));
}
```

## NX-E1303: Las ramas dan tipos distintos

Todas las ramas de un `if` o un `match` usado como valor dan el mismo tipo. Convierte uno de los dos.

```nexo compile_fail NX-E1303
fn Main() {
    let x = if true then 1 else "dos";
}
```

```nexo
fn Main() {
    let x = if true then "1" else "dos";
    Print(x);
}
```

## NX-E1304: A un `match` le falta un caso, o le sobra

Un `match` contempla todos los valores posibles, y cada caso tiene que poder alcanzarse. El mensaje dice cuál falta. `_` vale para todos los demás, pero entonces el compilador no avisará cuando añadas uno.

```nexo compile_fail NX-E1304
fn Main() {
    let o = Some(1);
    match o {
        Some(x) => {
            Print(x);
        }
    }
}
```

```nexo
fn Main() {
    let o = Some(1);
    match o {
        Some(x) => {
            Print(x);
        },
        None => {
            Print("nada");
        }
    }
}
```

## NX-E1305: La condición de un caso hace algo más que mirar

Lo que va tras el `if` de un caso puede ejecutarse aunque el caso no salga elegido, así que solo compara: ni cambia nada, ni escribe, ni reserva. Calcula el valor antes del `match`.

```nexo compile_fail NX-E1305
fn Main() {
    match 3 {
        x if "{x}".ByteLen() == 1 => {
            Print("corto");
        },
        _ => {}
    }
}
```

```nexo
fn Main() {
    let n = 3;
    let corto = "{n}".ByteLen() == 1;
    match n {
        x if corto => {
            Print("corto: {x}");
        },
        _ => {}
    }
}
```

## NX-E1308: Es privado

Sin `pub`, algo solo se ve en su módulo; con `pub(package)`, en su proyecto. Usa la función pública que haga lo mismo, o hazlo público si el módulo es tuyo.

```nexo compile_fail NX-E1308
use std.arena.Id;

fn Main() {
    let id = Id<I64>(1, 0, 1);
}
```

```nexo
use std.arena;

fn Main() {
    var a = arena.New<I64>();
    let id = edit a.Insert(5);
    Print(a.Get(id));
}
```

## NX-E1309: Un nombre importado dos veces

Un `use` trae un nombre que ya está en el módulo, sea lo mismo o sea otra cosa. Quita la línea que sobra, o dale otro nombre con `as`.

```nexo compile_fail NX-E1309
use std.fs;
use std.fs;

fn Main() {}
```

```nexo
use std.fs;
use std.time as reloj;

fn Main() {
    Print(fs.Exists("nada.txt"));
    Print(reloj.Ticks() > 0);
}
```

## NX-E1310: Algo público no lo dice todo, o nombra algo privado

Lo público se usa sin ver su código: tiene que decir qué promete con `with`, aunque sea `unrestricted`, y de quién es lo que devuelve prestado; y todo lo que nombra se tiene que poder nombrar desde fuera. `nexo fmt --add-contracts` escribe los contratos que faltan.

```nexo compile_fail NX-E1310
pub fn Suma(a: view I64, b: view I64) -> I64 {
    return a + b;
}

fn Main() {
    Print(Suma(1, 2));
}
```

```nexo
pub fn Suma(a: view I64, b: view I64) -> I64 with no_alloc, no_block, no_suspend, no_io {
    return a + b;
}

fn Main() {
    Print(Suma(1, 2));
}
```

## NX-E1311: Las dependencias no cuadran

Algo de `nexo.toml` o de `nexo.lock` no encaja: dos paquetes con el mismo nombre, uno que se necesita a sí mismo, una versión que no es la fijada o un paquete que se usa sin pedirlo. Arregla `nexo.toml`. Si el cambio de versión es el que quieres, ejecuta `nexo lock`.

## NX-E1312: Ni el trait ni el tipo son tuyos

Un `impl` va en el proyecto que declara el trait o en el que declara el tipo: si no, dos librerías podrían hacerlo a la vez de forma distinta. Envuelve el tipo en un `struct` tuyo.

```nexo compile_fail NX-E1312
impl PartialEq for List<I64> {
    fn Equals(self: view, o: view List<I64>) -> Bool {
        return true;
    }
}

fn Main() {}
```

```nexo
struct Notas {
    xs: List<I64>;
}

impl PartialEq for Notas {
    fn Equals(self: view, o: view Notas) -> Bool {
        return self.xs.Len() == o.xs.Len();
    }
}

fn Main() {
    Print(Notas([1]) == Notas([2]));
}
```

## NX-E1313: Ya lo implementa

Un tipo implementa cada trait una sola vez, con `@derive` o con `impl`. Deja uno de los dos.

```nexo compile_fail NX-E1313
@derive(PartialEq)
struct Punto {
    x: I64;
}

impl PartialEq for Punto {
    fn Equals(self: view, o: view Punto) -> Bool {
        return self.x == o.x;
    }
}

fn Main() {}
```

```nexo
@derive(PartialEq)
struct Punto {
    x: I64;
}

fn Main() {
    Print(Punto(1) == Punto(1));
}
```

## NX-E1314: Hay más de uno con ese nombre

El método viene de dos traits o de dos extensiones, y no se sabe cuál quieres. Dilo entero, con el nombre del trait delante, o importa solo uno.

```nexo compile_fail NX-E1314
trait Corto {
    fn Texto(self: view) -> String;
}

trait Largo {
    fn Texto(self: view) -> String;
}

fn Di<T: Corto and Largo>(x: view T) -> String {
    return x.Texto();
}

fn Main() {}
```

```nexo
trait Corto {
    fn Texto(self: view) -> String;
}

trait Largo {
    fn Texto(self: view) -> String;
}

fn Di<T: Corto and Largo>(x: view T) -> String {
    return Corto.Texto(x);
}

fn Main() {}
```

## NX-E1315: Una extensión sin activar

Un módulo añade ese método a un tipo que no es suyo, y solo vale donde se pide. La ayuda dice la línea que falta, que tiene la forma `use extension modulo.Tipo;`.

## NX-E1316: Esto no se puede calcular al compilar

Una constante y un valor por defecto se calculan al compilar: no pueden leer, escribir, ni guardar algo que haya que cerrar. Calcúlalo en `Main` y pásalo.

```nexo compile_fail NX-E1316
use std.time;

const arranque: I64 = comptime time.Ticks();

fn Main() {
    Print(arranque);
}
```

```nexo
use std.time;

fn Main() {
    let arranque = time.Ticks();
    Print(arranque > 0);
}
```

## NX-E1317: Falta devolver un valor

La función dice que devuelve algo y hay un camino que llega al final sin hacerlo. Lo último de una función no se devuelve solo: escribe `return`.

```nexo compile_fail NX-E1317
fn Doble(n: view I64) -> I64 {
    n * 2;
}

fn Main() {
    Print(Doble(2));
}
```

```nexo
fn Doble(n: view I64) -> I64 {
    return n * 2;
}

fn Main() {
    Print(Doble(2));
}
```

## NX-E1318: Se devuelve o se guarda algo que mira a otro que acaba

El valor mira dentro de algo que desaparece al volver, o que quien llama no sabe que sigue prestado. Devuelve una copia, como `.ToList()`, o recibe con `view` lo que miras y dilo en la firma con `from`.

```nexo compile_fail NX-E1318
fn Primeros() -> Slice<I64> {
    let xs = [1, 2, 3];
    return xs[0..<2];
}

fn Main() {
    Print(Primeros());
}
```

```nexo
fn Primeros(xs: view List<I64>) -> Slice<I64> from(xs) {
    return xs[0..<2];
}

fn Main() {
    let xs = [1, 2, 3];
    Print(Primeros(xs));
}
```

## NX-E1319: La función se queda con algo y no lo dice

Un parámetro genérico puede llevar algo prestado. Si la función lo guarda en otro, quien llama tiene que saberlo: escribe `retains(valor, in: dónde)` en la firma.

```nexo compile_fail NX-E1319
fn Guarda<F>(sitio: edit Option<F>, v: move F) {
    sitio = Some(move v);
}

fn Main() {}
```

```nexo
fn Guarda<F>(sitio: edit Option<F>, v: move F) retains(v, in: sitio) {
    sitio = Some(move v);
}

fn Main() {
    var sitio: Option<I64> = None;
    Guarda(edit sitio, 1);
    Print(sitio);
}
```

## NX-E1320: `from` o `retains` no dicen lo que pasa

La firma dice de quién es lo prestado que da o guarda la función, y no es lo que hace el cuerpo: falta alguien, o se guarda en algo que no se puede cambiar. La ayuda dice la cláusula que toca.

```nexo compile_fail NX-E1320
fn Elige<T>(a: view List<T>, b: view List<T>) -> Slice<T> from(a) {
    return b[0..<1];
}

fn Main() {}
```

```nexo
fn Elige<T>(a: view List<T>, b: view List<T>) -> Slice<T> from(b) {
    return b[0..<1];
}

fn Main() {
    Print(Elige([1], [2]));
}
```

## NX-E1321: Falta un archivo o una carpeta del programa

`mod nombre;` busca `nombre.n` junto al archivo que lo escribe, y `nexo.toml` nombra el archivo principal y las carpetas de sus dependencias. Uno no está. Mira cómo se llama y desde dónde se cuenta la ruta: siempre, desde el archivo que la dice.

```nexo compile_fail NX-E1321
mod no_esta;

fn Main() {}
```

```nexo
fn Main() {
    Print("todo en un archivo");
}
```

## NX-E1322: Un método repetido

El tipo ya tiene un método con ese nombre, en otro `extend` o en el mismo. Nexo no elige por los argumentos: cambia el nombre de uno.

```nexo compile_fail NX-E1322
struct Caja {
    n: I64;
}

extend Caja {
    fn Mira(self: view) -> I64 {
        return self.n;
    }
}

extend Caja {
    fn Mira(self: view, mas: view I64) -> I64 {
        return self.n + mas;
    }
}

fn Main() {}
```

```nexo
struct Caja {
    n: I64;
}

extend Caja {
    fn Mira(self: view, mas: view I64 = 0) -> I64 {
        return self.n + mas;
    }
}

fn Main() {
    Print(Caja(1).Mira(mas: 2));
}
```

## NX-E1323: Un tipo que se contiene a sí mismo

El valor llevaría dentro otro igual, y ese otro, y no acabaría nunca. Pon una `List` en medio, que guarda sus elementos aparte, o usa una arena, que da un número por cada nodo.

```nexo compile_fail NX-E1323
struct Nodo {
    n: I64;
    siguiente: Option<Nodo>;
}

fn Main() {}
```

```nexo
struct Nodo {
    n: I64;
    hijos: List<Nodo>;
}

fn Main() {
    let a = Nodo(1, [Nodo(2, [])]);
    Print(a.hijos.Len());
}
```

## NX-E1324: Un generador no devuelve un valor al acabar

Los valores de un generador se dan con `yield`. `return;` lo termina, sin nada detrás.

```nexo compile_fail NX-E1324
gen fn Uno() -> I64 {
    yield 1;
    return 2;
}

fn Main() {}
```

```nexo
gen fn Uno() -> I64 {
    yield 1;
    yield 2;
}

fn Main() {
    for x in Uno() {
        Print(x);
    }
}
```

## NX-E1325: El patrón no tiene los datos de la variante

Un patrón nombra todos los datos de su variante, o pone `_` en los que no usa.

```nexo compile_fail NX-E1325
enum Forma {
    Caja(I64, I64)
}

fn Main() {
    match Forma.Caja(2, 3) {
        Forma.Caja(a) => {
            Print(a);
        }
    }
}
```

```nexo
enum Forma {
    Caja(I64, I64)
}

fn Main() {
    match Forma.Caja(2, 3) {
        Forma.Caja(a, _) => {
            Print(a);
        }
    }
}
```

## NX-E1326: `break` o `continue` fuera de un bucle

Solo tienen sentido dentro de un `for` o un `while`. Para salir de una función se usa `return`. Una closure escrita dentro de un bucle no es parte de él.

```nexo compile_fail NX-E1326
fn Main() {
    if true {
        break;
    }
}
```

```nexo
fn Main() {
    for i in 0..<10 {
        if i == 2 {
            break;
        }
        Print(i);
    }
}
```

## NX-E1327: Una constante que falla al calcularse

La constante se calcula al compilar, y ese cálculo falla: divide por cero, se sale de una lista o desborda. El error dice por qué y en qué línea.

```nexo compile_fail NX-E1327
fn Parte(n: view I64) -> I64 {
    return 100 / n;
}

const trozo: I64 = comptime Parte(0);

fn Main() {
    Print(trozo);
}
```

```nexo
fn Parte(n: view I64) -> I64 {
    return 100 / n;
}

const trozo: I64 = comptime Parte(4);

fn Main() {
    Print(trozo);
}
```

## NX-E1328: Las alternativas de un caso dan cosas distintas

Con `or`, el cuerpo es el mismo salga la alternativa que salga, así que todas dan los mismos nombres, con el mismo tipo y recibidos igual. Separa el caso en dos.

```nexo compile_fail NX-E1328
enum Dato {
    Numero(I64),
    Texto(String)
}

fn Main() {
    match Dato.Numero(1) {
        Dato.Numero(x) or Dato.Texto(x) => {
            Print(x);
        }
    }
}
```

```nexo
enum Dato {
    Numero(I64),
    Texto(String)
}

fn Main() {
    match Dato.Numero(1) {
        Dato.Numero(x) => {
            Print(x);
        },
        Dato.Texto(x) => {
            Print(x);
        }
    }
}
```

## NX-E1329: Demasiadas alternativas combinadas

Un caso con varios `or` unos dentro de otros vale por todas sus combinaciones, y si dan nombres, cada una se prepara aparte. Son demasiadas: sepáralo en varios casos.

## NX-E1401: El hueco de un texto está mal escrito

En un texto, `{…}` se cambia por el valor de lo que lleva dentro. Una llave suelta no se entiende: para escribir una llave, ponla doble, `{{` o `}}`.

```nexo compile_fail NX-E1401
fn Main() {
    Print("fin de bloque }");
}
```

```nexo
fn Main() {
    Print("fin de bloque }}");
}
```

## NX-E1402: El tipo no tiene eso

El valor no tiene un campo, un método o un tipo asociado con ese nombre. Puede ser una errata, o que el valor sea de otro tipo del que crees. La ayuda dice los que tiene, y `nexo doc std List` los enseña con lo que hacen.

```nexo compile_fail NX-E1402
fn Main() {
    let xs = [1, 2];
    Print(xs.Length());
}
```

```nexo
fn Main() {
    let xs = [1, 2];
    Print(xs.Len());
}
```

## NX-E1403: No se puede derivar o comparar

`@derive` escribe el código a partir de las partes del tipo, así que todas tienen que tener ya esa capacidad, y algunas piden otra: `Eq` va con `PartialEq`. Añade la que falta, o escribe el `impl` a mano.

```nexo compile_fail NX-E1403
@derive(Eq)
struct Punto {
    x: I64;
}

fn Main() {}
```

```nexo
@derive(PartialEq, Eq)
struct Punto {
    x: I64;
}

fn Main() {
    Print(Punto(1) == Punto(2));
}
```

## NX-E1404: El atributo no va ahí, o está mal escrito

Cada atributo tiene su sitio y su forma: `@derive` va delante de un `struct` o un `enum`; `@json`, encima de un campo; `@test`, delante de una prueba. Muévelo o quítalo.

```nexo compile_fail NX-E1404
@derive(Format)
fn Suma() {}

fn Main() {}
```

```nexo
@derive(Format)
struct Punto {
    x: I64;
}

fn Main() {
    Print(Punto(1));
}
```

## NX-E1501: El tipo no cumple lo que se pide

Una función genérica, un operador o un `for` piden que el tipo sepa hacer algo, y este no. Escribe su `impl` si el tipo es tuyo, derívalo si se puede, o usa otro tipo.

```nexo compile_fail NX-E1501
trait Precio {
    fn Vale(self: view) -> I64;
}

struct Pan {}

fn Cobra<T: Precio>(x: view T) -> I64 {
    return x.Vale();
}

fn Main() {
    Print(Cobra(Pan()));
}
```

```nexo
trait Precio {
    fn Vale(self: view) -> I64;
}

struct Pan {}

impl Precio for Pan {
    fn Vale(self: view) -> I64 {
        return 2;
    }
}

fn Cobra<T: Precio>(x: view T) -> I64 {
    return x.Vale();
}

fn Main() {
    Print(Cobra(Pan()));
}
```

## NX-E1502: El `impl` no hace lo que pide el trait

Falta un método, sobra uno, o su firma o su contrato no son los del trait. Un método puede prometer más que su trait, nunca menos.

```nexo compile_fail NX-E1502
trait Saludo {
    fn Texto(self: view) -> String;
}

struct Ana {}

impl Saludo for Ana {}

fn Main() {}
```

```nexo
trait Saludo {
    fn Texto(self: view) -> String;
}

struct Ana {}

impl Saludo for Ana {
    fn Texto(self: view) -> String {
        return "hola";
    }
}

fn Main() {
    Print(Ana().Texto());
}
```

## NX-E1503: Ese trait no puede ir en un `dyn`

Con `dyn` no se sabe qué tipo hay dentro hasta ejecutar, así que sus métodos no pueden depender de cuál es: ni recibir otro del mismo tipo, ni ser genéricos, ni dejar sin decir un tipo asociado. Dilo todo, o usa un genérico `<T: Trait>`.

```nexo compile_fail NX-E1503
fn Suma(xs: edit dyn Iterator) {}

fn Main() {}
```

```nexo
fn Suma(xs: edit dyn Iterator<Item: I64>) -> I64 {
    var total = 0;
    while true {
        match edit xs.Next() {
            Some(x) => {
                total += x;
            },
            None => {
                return total;
            }
        }
    }
}

fn Main() {}
```

## NX-E1601: Eso va en un módulo marcado como no comprobado

Llamar a C, pedir memoria a mano o decir cómo se guarda un tipo se cree sin comprobar, y por eso va aparte, en un archivo que se carga con `unsafe mod`. El resto del programa usa sus funciones con normalidad.

```nexo compile_fail NX-E1601
use std.mem;

fn Main() {
    let b = mem.Allocate<I64>(3);
}
```

```nexo
fn Main() {
    var xs: List<I64> = [];
    edit xs.Reserve(3);
    Print(xs.Len());
}
```

## NX-E1602: Eso no puede pasar a C, o venir de C

A una función de C solo cruzan números, `Bool`, textos, vistas de números, punteros de la propia librería y closures que reciban y den eso mismo. Lo demás se parte en esas piezas. La tabla entera está en la guía, en «Librerías de C».

## NX-E1603: Una regla de forma de una declaración

Los datos de una variante llevan nombre todos o ninguno; un módulo para Python necesita algo público que Python pueda usar; y `@storage` pide funciones con una forma exacta. La ayuda dice cuál.

```nexo compile_fail NX-E1603
enum Forma {
    Caja(I64, alto: I64)
}

fn Main() {}
```

```nexo
enum Forma {
    Caja(ancho: I64, alto: I64)
}

fn Main() {
    match Forma.Caja(2, alto: 3) {
        Forma.Caja(a, b) => {
            Print(a * b);
        }
    }
}
```

## NX-E1701: El cambio en marcha pide reiniciar

El programa que está corriendo no puede pasar a lo nuevo sin perder algo: cambió un tipo del que hay valores vivos y nada dice cómo convertirlos, o algo que solo se decide al arrancar. Sigue el programa de antes, entero. Reinícialo, o escribe un `reload.Upgrade`. La guía lo cuenta en «Cambiar un programa sin pararlo».
