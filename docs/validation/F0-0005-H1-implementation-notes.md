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

Fix2 corrects the root distinction in src/check/types.rs. LogicalRight now resumes as PrecomputedType::ContextualWhole, keeping completed logical results separate from Whole values whose context was already consumed. Before the visit is remapped to Operator, the original fact role is captured. The result is compared with any enclosing expected type only when its original fact was an Expression and a context exists; the expected type does not select the route. Selector facts and context-free results retain propagation. There are no operator/type/name/span filters and the deferred projection solver is untouched; and/or remains Bool x Bool -> Bool.

Fix1 added four tests in tests/f0005_b1b.rs for the 11 arithmetic/comparison/equality operators, ranges, controls, and exact JSON. Fix2 adds three tests: all six comparisons with Array/Option/Unit left operands in let, if, while, and direct for endpoints; Bool equality and ordering domains; and D's M12 two-operand counterexample in source order. Fix1's I64 cases cover operators, let/condition/for contexts, grouping, and 1+(1+(t and t)). The new tests are pure additions at the end of the file; no existing test was edited.

Fix1 inverse-mutant evidence (historical): reverting the guard, limiting it to Operator role, and omitting or each produced the expected internal_error in its directed regression. Fix2 M1 (restore Whole), M2 (require Operator role), and M3 (allow and but not or) each failed the new all-left-types regression under nextest default. Each source restore matched SHA-256 03c1c54af5cc904825cd7508b431b202933f647bff3f793152feb548e758777b.

M12 inverse mutation moves the tainted check before right_result? in finish_binary_right. With its regression temporarily removed, the mutant passed the complete default suite: debug 2,255/2,255 and release 2,257/2,257. With the test restored, the exact counterexample failed: the mutant emitted two NX-E0102 diagnostics where the test expects three, in check (run is the paired assertion). Source and tests were restored to SHA-256 03c1c54af5cc904825cd7508b431b202933f647bff3f793152feb548e758777b and b256c244bb175a69cdd63a2e8eb245962e1f02e746d7f45227bb834153e5a7a8, respectively; the final full gate was then rerun.

Fix1 full gate (historical): validate.sh exit 0; debug 2.253/2.253 and release 2.255/2.255; f5-stack65.py 5/5 in both probes; RD 152/152; C0 240 sites + 2 reviewed additions; objective 15/29. D reported H1 pair 59,080 B by /MAP (+7,480 B margin over 66,560 B). My earlier 58,728 B figure is reproduced below; do not transfer D's margin to fix2 without its artifact.

Fix2 final gate under heavy-lock: fmt and clippy -D warnings passed; nextest default debug 2,256/2,256, release 2,258/2,258; f5-stack65.py option_match126 and result_match126 each passed 5/5 at 65 KiB. RD 152/152 in debug and release, C0 audit 240 sites +2 reviewed, objective 15/29.

Fix2 canonical stack measurement via scripts/f5-frame-sizes.py and /MAP (rustc 1.99.1, dumpbin 14.44): lib-test drive=25,840 B + resume_non_match=33,240 B = 59,080 B, margin +7,480 B against 66,560 B. This is the artifact measured by f5-stack65.py. The suite executable is informational only: drive=25,520 B + resume_non_match=33,208 B = 58,728 B, margin +7,832 B. The prior unqualified 58,728 B figure described the suite executable, not the canonical lib-test. Recorded suite artifact SHA-256 values remain f09fc925bfde61b325db2dea00c6c161636611c088deb4a42856c96b2badc7f4 (exe) and e48067f510dc6a62f26790cff436e52823001ed8929263388318201f873ffbb1 (map); retained D suite pair (exe 27fc64d6ef854ba7d54749a99fd3ac3f6895ac850c4b3011307a2622f4ab413c; map 4bc271d204507924762566a68871780dddc91c8c71f5ec5bc7f05ebad61290d0) also gives 58,728 B. The earlier 59,080 B lib-test report did not retain its artifact hashes; it remains the canonical reading provided by D.

## Identidad fix1 (20.000) y fix2 (40.000) fuentes

El generador historico de fix1 estaba en `docs/validation/F0-0005-H1-identity-generator.py` (SHA-256 5CD0120C802DFFA7F7C39787DF85E24EE6F1A573AD9A4E14AA6AE4399DFDAE89). Compara `check --profile f0-0005-b-v1 --format json` entre el binario base `a24cf47` (SHA-256 `6C25E211C07D315DFAA839AD8B1588972D721815789C13B49F6A582123F33A85`) y el corregido (SHA-256 `3F5A3EDADBDE65D90A73187A70BCDB7AA2FAFC337A1D52CF8D74FD053A978106`). Resultado: 20.000 fuentes; 10.000 sin `and/or` como RHS, 0 diferencias exactas; 10.000 con `and/or` en el RHS H1, las 10.000 diferencias son el JSON completo de `driver_error/internal_error` a `NX-E0102/type_mismatch`, expected I64/found Bool, span y relaciones transcritos del ADR; 0 mismatches. Informe JSON SHA-256 `3C63B84E5CAD693FEAC816E7BDB4DDD936E19839120AD1F08F01209FBE9C78C1`.

Al ampliar exploratoriamente el generador apareció además un patrón que no cumple esa transformación: `fn Main(){let t38=true;for i in 0..<(1<(t38 and t38)){}}`. `a24cf47` ya lo rechaza con `NX-E0102`, pero el primario es la comparación completa `[37,52)`; el binario corregido lo ancla al primer incompatible `t38 and t38` `[40,51)` y añade `expected_type` `[37,38)`. Hubo 1.274 fuentes de esa forma entre las 10.000 variantes RHS de aquella exploración; todas cambiaban el primario desde un diagnóstico existente, no desde `internal_error`. Es el mismo resultado lógico Bool bajo contexto I64 y coincide con F0-0005 §§2.1/9.2.2; las parejas exactas de comparadores en extremo `for` lo cubren. El generador final acota su conjunto de identidad a las conversiones de `internal_error` H1 para que su criterio de cero diferencias ajenas sea comprobable; por ello, la cifra 10.000 RHS no afirma que no existan otros cambios diagnósticos en contextos anidados ya rechazados.

## Hallazgo preexistente F4

Exact source: `fn Main(){let t=true;let x=(t and t) / (t < t + t);}`. Base and fix2 produce the same output for check and run: exit 1, outcome rejected, two NX-E0102/type_mismatch diagnostics (both expected I64/found Bool); the error for the left operand (t and t) is omitted. In the literal source, the first diagnostic has primary [42,43) on `<` and found_type [40,41) on the comparison's left `t`; the second has primary/found_type [44,45) on the comparison's right `t`. No primary points to [28,36), the logical left operand. D reported this preexisting issue, independent of fix2; the `(not t)` control reports both errors. Coordinator records this in Pending.md; do not change it in H1.

## Fix2 identity run

The current generator SHA-256 is 0BC25859D7B3C567E037C139263C2F6533AC84D6C6600C062943D5A5351DA5D9. It produces 40,000 unique sources: 20,000 without and/or on the right and 20,000 with logical RHS. It ran against base a24cf47 and the fix2 release binary using four workers: 20,000 exact JSON identities and 20,000/20,000 expected internal_error-to-NX-E0102 transitions; zero mismatches. The prior report (created before executable hashes were added to the generator) has SHA-256 6382046db4d313047e1ced1fc92f9919f9a7633db200418cb0f3e94d1a868680. The 40k run used the same fix2 source and test blobs as the final tree (src/check/types.rs SHA-256 03c1c54af5cc904825cd7508b431b202933f647bff3f793152feb548e758777b; tests/f0005_b1b.rs SHA-256 b256c244bb175a69cdd63a2e8eb245962e1f02e746d7f45227bb834153e5a7a8). Those blobs were restored byte-for-byte and the full gate reran after the mutation campaign. The report did not embed executable hashes.

## Expanded span differential

D ran 6,144 unique sources: 32 wrappers x 6 comparisons x 4 concrete left expressions x 4 logical forms x 2 nesting depths. There were differences in 31 wrappers (5,952 sources): 1,536 internal_error-to-NX-E0102 changes and 4,416 previous diagnostics whose primary/found_type changed. D reported all 4,416 as ADR-conforming, with zero regressions and zero gaps. This affects every context expecting I64, including arithmetic, unary -x, I64 arguments, and nested comparisons; it is not limited to for endpoints. Reproduce sources with `python -B docs/validation/F0-0005-H1-span-grid.py --out <path>`, compare base/fix2 JSON for check and run, and classify using ADR F0-0005 sections 8.1 and 9.2.2. The generator SHA-256 is BEC5AC4E536E98DA85C425343FC7C2B2552D8B2A9BEBC1A93FD28D94A0A9FAD0. C regenerated 6,144 unique sources and verified set equality against D's retained input grid. The base/fix2 check/run classification and zero-regression result above are D's measurements.


## Publicacion fix1 (historical)

The previous evidence commit recorded fix1 publication at e429555a2e0026d427536795e9b2182571aa817e. Fix2 solution commit is 8083261; evidence fixup, push, and remote verification are pending.


### Fix2 publication

Fix2 solution commit 80832611f5cd49e9af82c8cea5173c531e444e05; evidence fixup a3b93424aa45912af0f8ebf7b4cf5b7343ea85ae. Both are published by fast-forward to origin/f5-h1-and-or-derecho; remote HEAD verified at a3b93424aa45912af0f8ebf7b4cf5b7343ea85ae. Pending.md and the ADR stay untouched. D/D-prima review and coordinator integration remain pending; this is not a PASS declaration.
