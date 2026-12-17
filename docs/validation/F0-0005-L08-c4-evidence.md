# F0-0005 L08 c4 — evidencia del testigo de `Push`

## Cierre de la comprobación del implementador

El [barrido factorial completo](F0-0005-L08-c4-push-sweep.md) terminó con exit 0: **302.400/302.400 fuentes únicas**, 24 trabajadores, 151.200 aceptaciones desde NX-E0103 en ambas bases, 151.200 conflictos NX-E0102 exactos desde NX-E0103 en ambas bases y **cero categorías inesperadas**. El JSON versionado contiene el SHA-256 del corpus, el desglose y el comando reproducible. La [sensibilidad](F0-0005-L08-c4-sensitivity.md) detectó 11/12 variantes por fallo de test; la superviviente nominal `early_ir_verification_omitted` queda como deuda [C] fechada para la siguiente campaña, sin declarar equivalencia. La segunda puerta completa, RD 152/152 por modo, identidad 2.704 + 8, `/MAP` +10.840 B y objetivo 17/29 constan abajo. **D y D' deben validar de forma independiente; F5 no está aprobada.**

## Segunda puerta completa sobre `5087685`

En un clon limpio con `.git` de `5087685a6a73431396bcdea1127cc4eb9502abcb`, `CARGO_BUILD_JOBS=24`, `NEXTEST_TEST_THREADS=24`, `CARGO_TARGET_DIR=C:/nexo-work/target-sol-b4-c4-gate` y rustc 1.99.1, `sh scripts/validate.sh` terminó con exit 0: fmt, Clippy `-D warnings`, selección nextest, 2.369/2.369 pruebas debug, 2.371/2.371 release y sondas TYPES `option_match126`/`result_match126` 5/5 cada una a 65 KiB. Log `D:/nexo-work/sol-b4-c4-gate-final2.log`, SHA-256 `efe8effaa4cfc9a11e5a22481e2395cbb9601aff685d075df12c0a41e1ca25e7`. Entre `3808d5c` y `5087685` solo cambiaron la documentación y la procedencia escrita por el informe de sensibilidad; el código de núcleo y las pruebas conservan el árbol verde anterior. El barrido de 302.400 fuentes sigue en ejecución; este hito no declara cierre ni PASS independiente.

Árbol de núcleo y pruebas `3808d5c106f7ae7a7a47e4261aa1b1abbdba0cd7`, rama privada `f5-b4-l08`; bases `main@7736e61` y `f5-b4-l08@d2cc7d0`. El coordinador resolvió F5-A03 conforme al ADR §10: `Push(edit a,v)` aporta el tipo del elemento de `[]`. El primer `1` fija `I64`; un `true` posterior produce NX-E0102/type_mismatch, primario `[46,50)`, `expected_type=I64`, `found_type=Bool` y origen `[31,32)`. Los negativos y positivos gemelos prueban orden, `Pop`, `JoinArrays`, control, closure, `Option`, `Result` y arrays anidados. El resultado diferido de `Pop`/`JoinArrays` conserva su variable del solver hasta que llega el testigo; la proyección anidada sigue los hijos del array correcto.

## Conformidad normativa

El [lector del ADR](../../scripts/f5_sweep/adr_conformance.py) extrajo los 92 IDs F5-A/B/N/P/H/S/T/Q/O de §§8–12. [Resumen](F0-0005-L08-c4-adr-conformance.md) y [resultado por fixture](F0-0005-L08-c4-adr-conformance.json): **74 PASA, 0 FALLA, 18 PENDIENTE-NORMATIVO** por `const` L09/L10; 96 casos base, 33 positivos ejecutables, 384 invocaciones base y 132 positivas. La repetición con los binarios finales del clon limpio no cambió el JSON versionado.

## Puerta y diferenciales terminados

`sh scripts/validate.sh` en clon limpio con `.git`, rustc 1.99.1, 24 workers y target aislado: exit 0; fmt, Clippy `-D warnings`, selección nextest, **2.369/2.369** tests debug, **2.371/2.371** release (`--profile default`), TYPES `option_match126` y `result_match126` 5/5 cada uno a 65 KiB. Log `D:/nexo-work/sol-b4-c4-gate-final.log`, SHA-256 `dc2465dd924e92d0ef531a5da47574c31163e8b9c349669070d5121b02e40880`. RD 152/152 pares `check`/`run` en cada modo, cero diferencias de snapshot. Objetivo 17/29.

`/MAP` del lib-test, perfil test con debuginfo: `drive=22.352 B`, `resume_non_match=33.368 B`, pareja 55.720 B, margen **+10.840 B** ante 66.560 B; ejecutable SHA-256 `dfa3cedcca88ce69b2e1dfd10256cae332c39781ad092913d4f20d9947105368`, mapa SHA-256 `227bbe88ea8fca8a96f78b17f046a296015dee3762ad02742b23998d2d4cc710`. C0: autoprueba y auditoría de `span_key` pasan, 240 sitios congelados + siete revisados. El ancla obsoleta `types.rs:7078` de la otra auditoría permanece anotada en `Pending.md`, sin reparación en este corte.

Identidad histórica: 226 fuentes `.n`, tres perfiles, `check`/`run`, debug/release, 2.712 pares. Frente a `main@7736e61`: **2.704 idénticos + ocho transiciones F5-P04/P05** autorizadas, cero inexplicados (SHA-256 del informe `32be65a91d5a498e7a0b383ec2ef699219d554a016e92663b5847184439648e5`). Frente a `d2cc7d0`: **2.712 idénticos** (SHA-256 `77493ef59d9f05adf8eae74884248216e539bcde39ba44abe5062877274f66da`). Informes completos en `D:/nexo-work/sol-b4-c4-identity-*-final.json`.

## Barrido y sensibilidad en curso

El barrido de 302.400 fuentes únicas y la última variante de sensibilidad siguen activos; se añadirá su resultado aquí al terminar. Este informe aún no fundamenta el cierre del tramo. La validación independiente D/D' continúa pendiente.
