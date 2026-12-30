# Programas objetivo

Los 29 programas que se pusieron como meta antes de tener compilador: 15 de los primeros ADR, y los demás de F5, de F0-0004 y del roadmap.

**Funcionan los 29.** Con `nexo run` y como ejecutable dan lo mismo, y lo comprueba `pruebas/comparar.n` con su `.in`, su `.out` y la carpeta `datos`. EX02,
que es un servidor, va en `pruebas/red.n`, y el 21, que pide entrada, tiene su copia en `pruebas/programas`.

| ID | Archivo | Procedencia | Qué prueba |
|---|---|---|---|
| 01 | 01_integer_limits.n | F0-0002 sec. 11; límites I64 | límites I64 comprobados |
| 02 | 02_nested_copy.n | F0-0002 sec. 11; copia profunda de arrays | arrays anidados y copia |
| 03 | 03_resource_transfer.n | F0-0002 sec. 11; transferencia de recursos | MockResource y move |
| 04 | 04_return_cleanup.n | F0-0002 sec. 11; limpieza al retornar | limpieza de recursos |
| 05 | 05_shadow_scope.n | F0-0002 sec. 11; sombreado de ámbito | ámbitos y shadowing |
| 06 | 06_result_ok.n | F0-0002 sec. 11.8; Result | Result y propagación ? |
| 07 | 07_result_error.n | F0-0002 sec. 11.8; Result | propagación tipada de Err |
| 08 | 08_array_update.n | F0-0002 sec. 11.4; arrays | copia y escritura indexada |
| 09 | 09_mock_request.n | F0-0002 sec. 11.6; MockRequest | petición simulada y Result |
| 10 | 10_mock_write.n | F0-0002 sec. 11.6; MockWriteI64 | escritura simulada |
| 11 | 11_ex04_generador.n | EX04 reducido; F0-0003 sec. 11 | generador, Result, recursos y escritura simulada |
| 12 | 12_option_match.n | F0-0003 sec. 3 y 6; Option | Option y selección exhaustiva |
| 13 | 13_option_none.n | F0-0003 sec. 3; Option | None y match |
| 14 | 14_closure_capture.n | F0-0003 sec. 4; closure síncrona | captura y llamada de closure |
| 15 | 15_generator_sum.n | F0-0003 sec. 5 y 9; generador | yield, Next y recorrido |
| 16 | 16_primos.n | F0-0005 sec. 11 (F5-P01) | operadores, while y funciones |
| 17 | 17_criba.n | F0-0005 sec. 11 (F5-P02) | arrays y control de flujo |
| 18 | 18_collatz.n | F0-0005 sec. 11 (F5-P03) | operadores y bucles |
| 19 | 19_ordenacion.n | F0-0005 sec. 11 (F5-P04) | arrays y actualización |
| 20 | 20_busqueda_binaria.n | F0-0005 sec. 11 (F5-P05) | selección y arrays |
| 21 | 21_aplicacion_registros.n | F0-0004 sec. 11; aplicación de referencia | líneas, registros nominales, Result, acumulación y texto |
| 22 | 22_texto_bytes.n | F0-0004 sec. 11.1; A01 | texto y bytes |
| 23 | 23_texto_parseo.n | F0-0004 sec. 11.1; A02 | texto y parseo |
| 24 | 24_texto_arrays.n | F0-0004 sec. 11.1; A03 | String y arrays |
| 25 | 25_tipo_nominal.n | F0-0004 sec. 11.1; A04 | struct y enum nominales |
| 26 | 26_ex01_herramienta.n | EX01 del roadmap; sec. EX01, CLI/archivo no simulados en los ADR | programa completo EX01 |
| 27 | 27_ex02_http_json.n | EX02 del roadmap; sec. EX02, HTTP/JSON sin interfaz simulada | programa completo EX02 |
| 28 | 28_ex03_simulacion.n | EX03 del roadmap; sec. EX03, Table/f32/genéricos sin reemplazo simulado | programa completo EX03 |
| 29 | 29_ex04_generador_roadmap.n | EX04 del roadmap; sec. EX04, u32/u64 y consola sin equivalente completo | programa completo EX04 |

## Los del roadmap

- EX01 y EX04 están en la sintaxis de F0-D15 y usan `std.cli`, `std.fs`, `std.parse` y `std.console`.
- EX03 usa un `Array` en lugar de `Table`.
- EX02 usa `std.http` y `std.json`.

El prototipo de F0, que ejecutaba 17 de ellos, salió de `main` el 30 de diciembre de 2026.
