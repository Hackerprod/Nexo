# Recarga en caliente, nivel H3: cambiar un tipo con valores vivos

**Aprobada por el propietario el 25 de diciembre de 2026 (UTC)**: primero en el intérprete y después en los ejecutables, sin indirección generalizada ni coste fijo, y
transaccional. Lo que hay hecho y en qué se aparta está en `compilador/CONTRATO.md`, «Recarga en caliente». Es el documento que pide D17 R42 antes de H3. H1, H1b y H2
cambian código y nunca datos.

## Qué se podría hacer

```nexo
struct Usuario { nombre: String; visitas: I64; }                  // antes
struct Usuario { nombre: String; visitas: I64; activo: Bool; }    // después
```

El programa en marcha tiene usuarios en listas, en mapas y en variables. H3 los convierte todos y sigue, o no toca ninguno.

## Lo que se convierte solo

No puede fallar, y no pide escribir nada:

1. Cambiar el orden de los campos o de las variantes: cada uno va con su nombre.
2. Quitar un campo. Si hay que cerrarlo, se cierra.
3. Añadir una variante a un `enum`.

Un campo con el mismo nombre y otro tipo, un nombre cambiado o un campo nuevo no se adivinan: hace falta la función de abajo. Un campo nuevo
puesto a cero sin decirlo sería un valor que nadie escribió.

## Lo que necesita una función

El tipo de antes se deja escrito con otro nombre, y se dice cómo se pasa. **No hay sintaxis nueva**, solo un trait en `std.reload`:

```nexo
struct UsuarioV1 { nombre: String; visitas: I64; }

impl reload.Upgrade<UsuarioV1> for Usuario {
    fn Upgrade(old: view UsuarioV1) -> Result<Usuario, String> with no_block, no_suspend, no_io {
        return Ok(Usuario(old.nombre, old.visitas, old.visitas > 0));
    }
}
```

- `UsuarioV1` tiene que ser igual al `Usuario` que está en marcha: mismos nombres, tipos y orden. Si no, el cambio se rechaza y se dice en qué difieren.
- Recibe el valor con `view`, así que el viejo sigue entero si algo falla. Por eso un tipo con algo que cerrar (un archivo, una conexión) solo
  admite los cambios que se hacen solos: no se puede tener dos veces.
- Cuando el cambio ha entrado, `UsuarioV1` y su `impl` se pueden borrar: nadie los usa.

## Todo o nada

1. En el mismo punto seguro que H1 se buscan los valores del tipo cambiado, desde las variables de cada función en marcha, las tareas y las listas constantes.
2. Se crean todos los nuevos aparte. Uno compartido (`Shared`, `Mutex`) se convierte una vez, y todos siguen compartiendo el mismo.
3. Si un `Upgrade` da `Err` o falla, o no hay memoria, se tira lo nuevo y sigue el programa de antes, con el motivo.
4. Si todo va bien, se cambian los valores y el código a la vez, y se sueltan los viejos.

Mientras dura, el programa está parado. Cuesta recorrer todo lo que tiene: con un millón de valores, del orden de lo que tarda en copiarlos.

## Cuándo pide reiniciar

- Algo mira por dentro un valor que cambia: una vista de una lista suya, o un `edit` a uno de sus campos. Un `edit` al valor entero sí vale en el intérprete.
- Es la clave de un `Map` o de un `Set` y cambia: su sitio depende de lo que lleva.
- Está en una región con sitio fijo y el nuevo no cabe.
- Está en una llamada `async` o `gen` parada: como en H1, el cambio espera a que acabe.
- Es un tipo de `@storage`, que lleva su memoria a mano.

## Intérprete y ejecutable

**Hecho el 25 de diciembre.** Al final cabe más de lo que se decía aquí: también lo que `Main` presta con `edit`, sin punteros de más ni coste fijo. Cómo, en
`compilador/CONTRATO.md`, «Recarga en caliente».

En el intérprete cada valor ocupa un sitio igual de grande, sea cual sea su tipo, y se puede cambiar donde está. En un ejecutable un tipo más grande no
cabe en su sitio: ni en la variable de una función que sigue en marcha ni dentro de otro `struct`. Como la recarga viene puesta en todo ejecutable, no
puede costar nada mientras no se usa. Hay dos salidas:

- **Convertir solo lo que se puede mover** (recomendado): lo que está en listas, mapas y `Shared`, y las variables de la función que está en su bucle. Si
  `Main` tiene el valor y se lo presta con `edit` a la función del bucle, pide reiniciar. Es un caso corriente, y ahí `nexo run` llega más lejos. No cuesta velocidad.
- **Guardar cada `struct` y `enum` detrás de un puntero.** Entonces vale lo mismo que en el intérprete, pero todo programa iría más despacio y reservaría
  más memoria, se use o no la recarga, y `no_alloc` dejaría de ser verdad. Solo cabría en `nexo build --debug`.

## Cómo se comprobaría

- Cada caso, en los dos motores, comparado con un programa limpio que empieza con los datos ya convertidos (D17 R46).
- Un `Upgrade` que falla en el valor número mil: nada ha cambiado, y cada archivo se cierra una sola vez.
- Programas al azar con tipos al azar, en AddressSanitizer.

## Lo que hay que decidir

1. **¿Función con el tipo viejo escrito, como arriba?** Recomendado: sí. La otra opción es quedarse solo con los cambios que se hacen solos, y es la mitad de trabajo.
2. **¿Primero solo en el intérprete?** Recomendado: sí, y el ejecutable después, con lo que se puede mover.
3. **¿Cuándo?** No bloquea nada: sin H3, un cambio de tipos pide reiniciar, que es lo que hace también C#.
