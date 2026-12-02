# F0-0005 H1: resultado lógico Bool como operando derecho

Estado de implementación. Rama `f5-h1-and-or-derecho`, base `origin/main` en `a24cf4771c8681187f1bfcabf84edd6b19a47a0c`. Esta nota registra observaciones y derivaciones; no cambia `Pending.md` ni declara cerrada la validación.

## Reproducción en main

El primer binario release de base se compiló desde el clon limpio en `a24cf47` (`D:/nexo-work/target-f5-h1/release/nexo.exe`, SHA-256 `BFD41E762A02F7BBDB02DEC7062E9EDB78DDC78AE445854D8BB1BD57C476AA85`; luego fue reemplazado por el binario corregido). Se ejecutaron `nexo check case.n --profile f0-0005-b-v1 --format json` y `nexo run case.n --profile f0-0005-b-v1 --format json`, con `RUST_BACKTRACE=1`. En ambos, `case.n = fn Main(){let x=0+(true and true);}` sale 2. La respuesta JSON fue `{"schema_version":1,"profile_id":"f0-0005-b-v1","outcome":{"kind":"driver_error","reason":"internal_error"},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[]}`. En modo texto: stdout vacío y stderr `nexo-driver:internal_error`; el CLI no expone backtrace ni span.

Se repitió `check` y `run` para los 19 perfiles CLI de `ReducedProfile::from_id` (304 invocaciones) sobre cada fuente de esta tabla. Los ocho dan exit 2 e idéntico JSON `internal_error` solo en `f0-0005-b-v1`; los otros 18 perfiles no lo producen. Para cada fila se usó el comando literal `nexo {check|run} case.n --profile {profile} --format json`.

| Caso | Contenido exacto de `case.n` |
|---|---|
| suma | `fn Main(){let x=0+(true and true);}` |
| multiplicación | `fn Main(){let x=1*(true and true);}` |
| resta con `or` | `fn Main(){let x=1-(true or true);}` |
| comparación `<` | `fn Main(){let x=1<(true and true);}` |
| igualdad `==` | `fn Main(){let x=1==(true and true);}` |
| condición `if` | `fn Main(){if 1<(true and true){}}` |
| condición `while` | `fn Main(){while 0<(true and true){}}` |
| extremo de `for` | `fn Main(){let t=true;for i in 0..<(t and t){}}` |

Los controles con el lógico a la izquierda y con `not` no producen `internal_error`. La matriz de 304 invocaciones, con perfil, fuente, comando, exit y respuesta JSON por fila, está en `D:/nexo-work/f5-h1-out/initial-out/main-h1-all-profiles-check-run.json`.

Para la comparación final se compiló otra vez `a24cf47` en worktree detached y aislado: `D:/nexo-work/target-h1-baseline/release/nexo.exe`, SHA-256 `6C25E211C07D315DFAA839AD8B1588972D721815789C13B49F6A582123F33A85`. Ese worktree está limpio y su `HEAD` es `a24cf4771c8681187f1bfcabf84edd6b19a47a0c`; el hash difiere del primer binario por estar compilado en otra ruta. Se comprobaron también los casos D': agrupaciones arbitrarias, `..=`, `or` y `1+(1+(t and t))`. `origin/main` y `origin/f5-b2b-l05b` tienen código productivo idéntico; su diferencial son documentos y artefactos de validación.

## Causa raíz comprobada

En `src/check/types.rs`, `Checker::drive` termina `and/or` en `Frame::LogicalRight` y reingresa el resultado Bool como `PrecomputedType::Whole`. `check_against_context_one` clasificaba cualquier `Whole` como `ContextUse::Propagated`; por tanto, no comparaba ese Bool con el contexto I64 que el operador padre asignó a su operando derecho. `finish_binary_right` recibía `Ok(Bool)` y, para aritmética/rango, confiaba en `right_result?` antes de devolver el resultado nominal I64.

El caso concreto usa el camino `BinaryRight` porque el operando izquierdo (`0` o `1`) ya es I64 y no está diferido. No entra directamente en `BinaryDeferredRight`. El defecto resultante llega al verificador IR: `src/ir/verify.rs:951` devuelve `Err("operand type")` cuando los temporales de una operación binaria tienen tipos distintos; `src/ir/lower.rs:1452` lo convierte en `CompileError::InvalidIr`, y el driver lo publica como `internal_error`. No hay `unreachable!`, `expect`, `unwrap` ni pánico en esta ruta.

El lado izquierdo funciona porque `Frame::Binary` valida primero su resultado y registra el NX-E0102 sobre el primer operando incompatible; no depende del resultado contextual de `LogicalRight`. `not` usa su continuación unaria y conserva el chequeo normal del contexto. No encontré una laguna del ADR en esta regla.

## Derivación normativa de los diagnósticos

ADR F0-0005 §2.1 define `and/or: Bool × Bool → Bool`; la aritmética requiere I64 y los comparadores/equidad comparan el derecho con el tipo izquierdo. §2.2 requiere Bool en ambos operandos lógicos. §9.2.2 fija el primer operando incompatible de izquierda a derecha y los campos de NX-E0102; F5-B09 fija I64 para los extremos del rango y usa `for i in 1..<true` como literal. D01 fija que un rango almacenado se rechaza antes de lower.

| Fuente | Primario / `found_type` | `expected_type` | Relación adicional |
|---|---:|---|---|
| `fn Main(){let x=0+(true and true);}` | `[19,32)` = `true and true` | I64 | ninguna |
| `fn Main(){let x=1<(true and true);}` | `[19,32)` = `true and true` | I64 | `expected_type` `[16,17)` = `1` |
| `fn Main(){let t=true;for i in 0..<(t and t){}}` | `[35,42)` = `t and t` | I64 | ninguna |

Los tres son `NX-E0102/type_mismatch`, `types/types.check`, `found_type=Bool`, `data={"expected_type":"I64","found_type":"Bool"}`, `cause_chain=[]`, `feature_id=null`; `related_spans` contiene solo `found_type` en los dominios intrínsecos y el par ordenado `expected_type`,`found_type` en comparaciones. El JSON de las pruebas usa `file=case.n` y compara la respuesta completa. En fuentes almacenadas/condicionales con `..<` o `..=`, D01 conserva NX-E0006 sobre el token del rango antes de revisar sus operandos; como iterando directo de `for`, aplica el NX-E0102 de F5-B09 al extremo.

## Corrección y pruebas añadidas

La condición final en `src/check/types.rs` convierte `Whole` en `ContextUse::Compare` solo para `and/or` de F5 cuando el contexto espera I64 y el hecho tiene rol `Expression` (el operando derecho del binario). El rol excluye selectores y otros contextos; el filtro de I64 evita comparar resultados lógicos en contextos Bool válidos. El solver y el tipo de `and/or` no cambian. Una primera condición más amplia alteró una regresión de selector; se estrechó al contexto binario derecho y `contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli` volvió a pasar sin editarlo.

Se añadieron cuatro pruebas a `tests/f0005_b1b.rs`: los 11 operadores aritméticos, de comparación y de igualdad con `and/or` a la derecha en `let`, condiciones y extremos de `for`; ambos operadores de rango en almacenamiento/condición y como extremo directo de `for`; controles de lógico a la izquierda, `not`, agrupación/nesting y positivos implementados. Comparan JSON exacto en `check` y `run`. El prefijo del archivo de pruebas coincide byte por byte con `HEAD`; no se editó ninguna prueba existente, no se añadió `span_key` y `Pending.md` permanece intacto.

Mutación inversa final (todas sobre el mismo regresor): revertir el guard, limitarlo al rol `Operator` (izquierda) y omitir `or`. Las tres pruebas fallaron con `internal_error` en el primer caso que debía detectar el cambio (`and`, `and` y `or`, respectivamente). Tras cada restauración, `src/check/types.rs` recuperó SHA-256 `C64FF1920B3EE035E57D3B0826A648B8B078E433713D7049DB2B0C2A6589C61F`; se invalidó mtime y recompiló antes de probar la siguiente variante.

Puerta completa final: `scripts/validate.sh` exit 0; debug 2.253/2.253 y release 2.255/2.255 (selección `default`). `f5-stack65.py`: `option_match126` y `result_match126`, ambas 5/5 a 65 KiB. Medición `/MAP` del test debug `suite-791882f5ead36622.exe` (exe SHA-256 `27FC64D6EF854BA7D54749A99FD3AC3F6895AC850C4B3011307A2622F4AB413C`, mapa SHA-256 `4BC271D204507924762566A68871780DDDC91C8C71F5EC5BC7F05EBAD61290D0`): `drive=25.520 B`, `resume_non_match=33.208 B`, pareja `58.728 B`, margen `+7.832 B` frente a 66.560 B; `enter_for=504 B`. Clippy `-D warnings`, formato y selección de tests incluidos en la puerta. La matriz manual debug recorrió 184 combinaciones y dio 0 discrepancias. RD debug/release: 152/152 cada uno, 0 diferencias informativas. Auditor C0: PASS, 240 sitios más 2 altas ya revisadas; no hubo altas de `span_key`. `scripts/objetivo.py`: 15/29.

## Identidad de 20.000 fuentes

El generador reproducible está en `docs/validation/F0-0005-H1-identity-generator.py` (SHA-256 `5CD0120C802DFFA7F7C39787DF85E24EE6F1A573AD9A4E14AA6AE4399DFDAE89`). Compara `check --profile f0-0005-b-v1 --format json` entre el binario base `a24cf47` (SHA-256 `6C25E211C07D315DFAA839AD8B1588972D721815789C13B49F6A582123F33A85`) y el corregido (SHA-256 `3F5A3EDADBDE65D90A73187A70BCDB7AA2FAFC337A1D52CF8D74FD053A978106`). Resultado: 20.000 fuentes; 10.000 sin `and/or` como RHS, 0 diferencias exactas; 10.000 con `and/or` en el RHS H1, las 10.000 diferencias son el JSON completo de `driver_error/internal_error` a `NX-E0102/type_mismatch`, expected I64/found Bool, span y relaciones transcritos del ADR; 0 mismatches. Informe JSON SHA-256 `3C63B84E5CAD693FEAC816E7BDB4DDD936E19839120AD1F08F01209FBE9C78C1`.

Al ampliar exploratoriamente el generador apareció además un patrón que no cumple esa transformación: `fn Main(){let t38=true;for i in 0..<(1<(t38 and t38)){}}`. `a24cf47` ya lo rechaza con `NX-E0102`, pero el primario es la comparación completa `[37,52)`; el binario corregido lo ancla al primer incompatible `t38 and t38` `[40,51)` y añade `expected_type` `[37,38)`. Hubo 1.274 fuentes de esa forma entre las 10.000 variantes RHS de aquella exploración; todas cambiaban el primario desde un diagnóstico existente, no desde `internal_error`. Es el mismo resultado lógico Bool bajo contexto I64 y coincide con F0-0005 §§2.1/9.2.2; las parejas exactas de comparadores en extremo `for` lo cubren. El generador final acota su conjunto de identidad a las conversiones de `internal_error` H1 para que su criterio de cero diferencias ajenas sea comprobable; por ello, la cifra 10.000 RHS no afirma que no existan otros cambios diagnósticos en contextos anidados ya rechazados.

## Publicaci?n

La rama `f5-h1-and-or-derecho` se public? sin force en `origin`; HEAD remoto verificado: `e429555a2e0026d427536795e9b2182571aa817e`. Incluye la soluci?n `b9f7ed5a17819a345bb66c215a8367f5c7f8c671` y el fixup de evidencia `e429555a2e0026d427536795e9b2182571aa817e`. `Pending.md` y `docs/adr/F0-0002-second-slice.md` siguen intactos. El detalle de fecha y SHA tambi?n se a?adi? a `.scratch/luna-c0c1-estado.md`.
