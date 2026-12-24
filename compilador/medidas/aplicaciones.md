# Las tres aplicaciones de validación (F5, §7.3 y §7.6)

Están en `ejemplos/validacion`. Cada una tiene la versión sencilla, `sencilla.n`, y la del cambio que pide el plan, `main.n`. Medido el
24 de diciembre de 2026 en una máquina virtual Linux con cuatro procesadores a 2,1 GHz y clang 18, y en el PC del propietario, con
Windows. Los estudios con personas del §7 no se han hecho.

## Qué costó el cambio

| Aplicación | Sencilla | Cambio | Lo que no cambió |
|---|---|---|---|
| `envios` | Leer, validar, agrupar e informar | Campos en una región que se reutiliza, un error nuevo (guía repetida) y un módulo para Python | Las reglas de un envío y las cuentas, escritas una vez en `nucleo.n`. Las reglas pasaron de recibir una línea a recibir un `Campos` |
| `almacen` | Vender de una en una, con un mapa | Muchas ventas a la vez, región de petición, cancelación, límites y leer una versión mientras se vende | Las reglas del almacén, en `nucleo.n`, con un mapa normal o con uno persistente |
| `tela` | Dejar caer una tela, por filas | Por columnas, puntos con identificador que se quitan, bucle sin reservas y cuadros en otra tarea | El paso de cálculo, `nucleo.Paso`, igual para las dos disposiciones |

La interfaz que hubo que cambiar es la de `envios`: `LeerLinea(linea)` creaba una lista de textos, y reutilizar memoria pide decir dónde
van los campos. En las otras dos, el tipo de quien guarda ya era un parámetro.

## Tiempo y memoria

| Trabajo | Nexo | Referencia | Razón |
|---|---:|---:|---:|
| `envios`, un millón de líneas (27 MB) con un 2 % de malas | 1,15 s y 176 MB | Rust, 0,99 s y 156 MB | 1,16 en tiempo y 1,13 en memoria |
| `tela`, 90.000 puntos y 1.000 pasos, por filas | 2,21 s | C, 1,68 s | 1,32 |
| `tela`, lo mismo por columnas | 2,31 s | C, 2,22 s | 1,04 |
| `tela`, 300 puntos y 200.000 pasos, por filas | 0,99 s | C, 0,55 s | 1,79 |
| `tela`, lo mismo por columnas | 0,98 s | C, 0,70 s | 1,40 |

Son medianas de tres. El programa de Rust hace lo mismo de la forma habitual, y el de C, sin comprobar los índices. Las metas del plan
son 1,5 en la mediana y nada por encima de 2: la mediana es 1,32. La tela pequeña por filas es la peor: casi todo su tiempo son
los doce accesos por muelle, y Nexo comprueba los doce. En memoria no se pueden comparar: el C solo hace el cálculo, con 11 MB, y la
aplicación guarda además identificadores, cuerdas y cuadros, con 45 MB.

Leer envíos reutilizando la región fue un 13 % más rápido que creando una lista por línea.

## El almacén bajo carga

`carga.n` compra con muchos clientes a la vez, cada compra en una conexión nueva, mientras otros leen el informe. Cada venta aparta, pregunta el precio a otro servidor, que
tarda 5 ms, y vende. Se admiten 64 ventas a la vez.

| Clientes | Linux: ventas por segundo | mitad y 99 % | Windows: ventas por segundo | mitad y 99 % |
|---:|---:|---|---:|---|
| 50 | 7.141 | 6,7 y 9,3 ms | 567 | 75 y 211 ms |
| 800 | 9.097, de ellas un 10 % contestadas con «vuelve luego» | 73 y 88 ms | 795, un 5 % | 910 y 1.365 ms |

En los dos sistemas las cuentas cuadran siempre: lo vendido es lo que se contestó, y ningún informe leído a mitad descuadra.

Windows va mucho más lento porque abrir una conexión le cuesta allí entre 0,15 y 0,9 ms, y cada venta abre dos. No es de Nexo:
en ese PC, la misma petición hecha desde Rust tarda 0,38 ms. Lo que Nexo no hace todavía es reutilizar conexiones en el
cliente HTTP, que lo evitaría.

- **Memoria retenida.** Con 20.000 artículos, guardar las últimas 5.000 versiones ocupa 12 MB más que guardar una. Con 50 clientes y
  cinco lectores de versiones viejas, el servidor no pasó de 22 MB.
- **Latencia de soltar.** Cerrar con todo en marcha, 5.000 versiones guardadas y clientes comprando, tardó 50 ms, y no
  quedó nada apartado.
- **Informes largos.** Un informe de 20.000 artículos ocupa el hilo 35 ms en total, a trozos. Con cinco lectores sin parar, el 95 % de las ventas pasó de 9 a
  47 ms. Pedir las claves ordenadas es lo que más para a los demás, 3,5 ms seguidos.
- **Entradas malas.** Seis segundos con 24 hilos enviando basura, peticiones partidas, conexiones cortadas a mitad y cuerpos enormes, y 300 conexiones
  calladas: el servidor siguió, con 7 MB, sin una conexión abierta de más y con las cuentas bien.

## El error de coordinación sembrado

`servir --sembrar-fallo` mira si hay existencias, espera al transportista y después descuenta de lo que vio. Cada paso es correcto y
no hay carrera de memoria: el compilador no tiene nada que decir. `TestElFalloSembradoSeRepite` lo reproduce siempre, veinte de veinte,
porque las tareas de un hilo se turnan en el mismo orden; y desde fuera, `carga.n` termina con código 4. La versión buena
aparta antes de esperar, y si la petición se cancela, lo apartado vuelve solo.

Al hacer la tela apareció otro sin sembrar: si quien dibuja acababa por un error, el cálculo se quedaba esperando a que alguien
recibiera del canal. Quien recibe tiene que cerrar el canal al irse. Está en la guía.
