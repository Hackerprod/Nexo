# F5-L06b C10 — en validación

- Inicio: clon nuevo D:/nexo-work/sol-l06b-c10 desde origin/f5-b3b-l06b@81c314536ca514f863d70518e944bb324a9880cf; base origin/main@61eb1395a2ffc85711f1977067732586c1558005.
- Comando: git fetch origin; git clone --branch f5-b3b-l06b. Resultado: rama limpia, HEAD igual al remoto.
- Etapa pendiente: localizar y limitar unificación diferida fuera de For; regresiones exactas, sensibilidad, sweep, puertas y publicación.
- Logs: D:/nexo-work/sol-l06b-c10-logs/ (por crear).

## Etapa 1 — causa y cambio
- Comandos: `git diff origin/main..81c3145 -- src/check/types.rs`; `probe.py` con binarios de main y candidato r4. Resultado: `finish_let` une `let b=move a` al grafo diferido de `a` fuera de For; main rechaza el repro con NX-E0103/types.infer `[16,18)` y candidato r4 lo acepta. Otras variantes de `let`, llamada, `if`, `while` y closure muestran la misma familia. Log: D:/nexo-work/sol-l06b-c10-logs/probe.py.
- Cambio de trabajo: quitar solo la rama `moved_source_variable` de `finish_let`; se conserva su uso en `prepare_for_type`, que liga el elemento del `for`. Ocho casos de regresión exacta añadidos a `tests/f0005_l06b.rs` (ya registrado en suite.rs).
- Compilación: primer intento con heavy-lock exit 75, ocupado por sesión `d-l06br4-full-v05`; reintento pendiente. Log: D:/nexo-work/sol-l06b-c10-logs/build.log.
- Barrido ampliado: `moved_deferred_no_for` en `scripts/f5_sweep/gen.py`, nueve contextos × elementos `[]`/`[1]`; `python -B -m scripts.f5_sweep.selftest` exit 0.
- Pendiente: compilar con heavy-lock y comprobar todos los resultados; no hay veredicto de D/D'.

## Etapa 2 — interacción y solución
- Comandos: compilaciones `cargo build --locked --offline` con heavy-lock (logs `build.log`, `diagnose-build.log`, `fix-build.log`, `shape-build.log`); `probe-candidate.py`, `probe-ice.py`, `ice-grid.py` en D:/nexo-work/sol-l06b-c10-logs/.
- Diagnóstico comprobado con instrumentación temporal retirada: `InvalidIr("live unresolved index base")` en lowering, al perder `b` la forma Array. La copia de forma Array al destino de `move` usa elemento diferido nuevo y copia solo el elemento ya concreto; no une el elemento nuevo al origen. El lowering consulta disponibilidad de una raíz consumida antes de elevar el error de IR por índice sin tipo.
- Resultado en binario debug actual: repro exacto y otras 8 formas sin For rechazan NX-E0103/types.infer `[16,18)` (`call`: `[34,36)`); `move a; b[0]+1; -a[0]`, `not a[0]`, `a[0]+1` y `a[0]==1` rechazan NX-E0202/definitely_consumed en raíz `a`, sin internal_error.
- `cargo fmt --all`, `git diff --check`, self-test de `f5_sweep`, C0 `240 (+5 reviewed)` exit 0. Pruebas dirigidas y puerta completa pendientes.

## Etapa 3 — pruebas dirigidas y publicación parcial
- `cargo nextest run --locked --offline --profile default --retries 0 -E 'test(f0005_l06b)'` con heavy-lock: 25/25, exit 0; log D:/nexo-work/sol-l06b-c10-logs/targeted2.log. Primer intento 23/24 antes de corregir expectativa exacta de `not a[0]` vacío (`E0202` actual), log `targeted.log`.
- Registro `tests/suite.rs`: el módulo `f0005_l06b` ya está registrado (líneas 38-39); no se precisa un segundo registro.
- Pendiente: sensibilidad en copias con SHA, suites completas, sweep ≥15.000, RD, identidad, MAP, puerta completa en clon limpio y push final. Hito parcial listo para publicar como «en validación».

## Etapa 4 — puerta limpia inicial y corrección
- `sh scripts/validate.sh` en clon limpio `D:/nexo-work/sol-l06b-c10-clean@07ff7a5` con heavy-lock: FAIL dirigido en `i07c_structural_invariants::grouped_operands_keep_one_causal_primary` por una nueva expresión cruda `root.span().clone()` en lower.rs; nextest debug 1912 pasados, 1 fallido, 436 sin ejecutar. Log D:/nexo-work/sol-l06b-c10-logs/fullgate.log. Ningún resultado de esta puerta se cuenta como éxito.
- Corrección: `parse::expression_primary_span(root)` en la comprobación de disponibilidad; conserva `[52,53)` para la raíz Name y evita una nueva expresión de span crudo. `python -B scripts/i07c_span_audit.py --self-test-names-effects-lowering` exit 0, baseline lower 81/81 y grupos 8/8; `--names-effects-lowering` exit 0.
- `python -B scripts/i07c_span_audit.py --self-test` completo mostró un baseline histórico de types.rs no actualizado (línea 7078) en el árbol c10; no fue el test de la puerta. Puerta completa corregida pendiente.

## Etapa 5 — puerta completa verde
- Clon limpio `D:/nexo-work/sol-l06b-c10-clean` en `06ca11c92aa2df908652f4d29833ff0f1f827ce7`; `python -B scripts/heavy-lock.py run --session sol-l06b-c10-fullgate2 -- sh scripts/validate.sh`: exit 0, `rustc 1.99.1`, fmt, Clippy `-D warnings`, selección nextest completa, debug 2349/2349 (75 omitidos), release 2351/2351 (76 omitidos), `option_match126` y `result_match126` 5/5 a 65 KiB; log D:/nexo-work/sol-l06b-c10-logs/fullgate2.log, SHA-256 F27F612A2C8AF791F8A8454254489618E65154B2A5CD1A5B8AA9D5E665AA969C.
- Pendientes nominales: mutaciones propias, RD 152/152, identidad 2712, `/MAP`, `f5_sweep` ≥15000 y cierre documental. El éxito mecánico no es PASS de D ni D'.

## Etapa 6 — sensibilidad y simplificación
- Copia de mutación `D:/nexo-work/sol-l06b-c10-mut@07d64df` con target propio y heavy-lock. `move-union` reintroduce aceptación sin For: MUERTO por fallo de `moved_empty_array_without_for_keeps_constructor_rejection` (nextest default, exit 100). `lose-array-shape` reintroduce error interno: MUERTO por fallo de `moved_deferred_array_projection_reports_consumption_for_every_operator` (exit 100). Logs D:/nexo-work/sol-l06b-c10-logs/mutants/. `types.rs` restaurado por SHA-256 CE66C0904903E7865BA75A13EF8A128038FDD38CB200CA9E3A01F92CB6E37722 tras cada variante.
- `lose-consumed-diagnostic` pasó filtro y suites completas default debug 2349/2349 y release 2351/2351, sin programa distinguidor en repros adicionales; `lower.rs` restaurado por SHA-256 D07DD6D8998770BB66EC7115F47FC48BAD78434C06EFCC742C1B2FA7A3FA9F27. Con esa evidencia se retiró del producto la rama nueva de lower.rs; el archivo vuelve al SHA-256 histórico 2F05BCF302F17F3779115A1FFE7EAB8E9FE5B0FF02D9FB5DB1AB7D0023B9BB63.
- `f5_sweep` preliminar sobre el binario anterior: 5163 programas, perfil f0-0005-b-v1, 0 aceptaciones nuevas sin For, 0 internal_error nuevos, 0 divergencias; 8 marcas de pérdida neta son dos fuentes unarias que siguen rechazadas con NX-E0103 [16,18), con un segundo NX-E0103 de main que ya no se emite al conocer la forma del destino. Informe D:/nexo-work/sol-l06b-c10-logs/sweep/report.md. Se repetirá el barrido sobre el árbol final.
- `cargo fmt --check`, C0 240 (+5 reviewed), auditoría de lower 81/81 y self-test de sweep exit 0. Puerta completa final, RD/identidad binarios finales y MAP pendientes. Hito en validación por publicar.

## Etapa 7 — árbol final y puerta completa
- Publicado `73f06feaaf95f8de9d897752e09211c415e77799` en `origin/f5-b3b-l06b` sin force; `lower.rs` vuelve al blob de entrada. Clon limpio D:/nexo-work/sol-l06b-c10-clean en ese SHA.
- `python -B scripts/heavy-lock.py run --session sol-l06b-c10-finalgate -- sh scripts/validate.sh`: exit 0, fmt, Clippy `-D warnings`, debug 2349/2349, release 2351/2351, sondas TYPES `option_match126` y `result_match126` 5/5 a 65 KiB. Log D:/nexo-work/sol-l06b-c10-logs/finalgate.log.
- RD final con binarios debug y release de ese clon: 152/152 pares check/run en cada uno, 0 diferencias de snapshot; logs D:/nexo-work/sol-l06b-c10-logs/rd-debug-final.log y rd-release-final.log. C0 240 (+5 reviewed), log c0-final.log.
- Pendientes: identidad 2712, barrido final >=15000, MAP, comprobación documental y publicación del informe final. No se afirma PASS de validadores.
- Identidad final: `identity.py` sobre 226 archivos `.n` × 3 perfiles × check/run × debug/release = 2712 pares; 0 diferencias frente a binarios de `origin/main@61eb139`, exit 0. Logs D:/nexo-work/sol-l06b-c10-logs/identity-final.log y identity-final.json.

## Etapa 8 — marcos y documentación
- Compilación `/MAP` con `cargo test --lib --no-run --locked --offline`, rustc 1.99.1, perfil test con debuginfo, target aislado y heavy-lock: exit 0. `f5-frame-sizes.py` sobre el ejecutable y mapa exactos: `drive + resume_non_match = 55.720 B`, margen `+10.840 B` frente a 66.560 B; log D:/nexo-work/sol-l06b-c10-logs/map-final.log, mapa f5-final.map y compilación map-build.log.
- `git diff origin/main origin/f5-b3b-l06b -- RECOVERY.md HANDOFF.md Pending.md | rg '^-[^-]'`: 0 líneas borradas. `rg 'Ã|Â|�'` en archivos cambiados: 0 coincidencias. Clon de trabajo solo tiene modificado este estado.
- `f5_sweep` final en binarios de `73f06fe`, perfil `f0-0005-b-v1`, semilla 20261214, `--jobs 2`; primer tramo `--limit 2500` genera 2663 programas: 0 aceptaciones nuevas fuera de For, 0 errores internos nuevos, 0 divergencias check/run o debug/release. Ocho marcas de pérdida neta corresponden a dos fuentes unarias que permanecen rechazadas por el E0103 inicial; el segundo diagnóstico E0103 de main es dependiente de la inferencia que ya falló. Log D:/nexo-work/sol-l06b-c10-logs/sweep-final-2500.log e informe sweep-final/report.md.
- Pendiente: completar >=15000, adjudicar todas las categorías con el informe final y publicar estado.

## Etapa 9 — barrido final y cierre C
- `f5_sweep` reanudado en seis tramos (`--limit 2500,5000,7500,10000,12500,15000`), siempre con los cuatro binarios de main@61eb139 y candidato@73f06fe, `--profile f0-0005-b-v1`, semilla 20261214, `--jobs 2`: 15.149 fuentes únicas (15.150 filas; informe del arnés 15.163 clasificaciones), incluyendo 18 casos `moved_deferred_no_for`. Logs D:/nexo-work/sol-l06b-c10-logs/sweep-final-{2500,5000,7500,10000,12500,15000}.log, sweep-final/report.md y sweep-final-analysis.log.
- Análisis explícito de los resultados check/run en debug/release (`analyze-sweep.py`): 0 fuentes rechazadas por main y aceptadas por candidato sin For; 0 `internal_error` nuevos. El arnés informa 0 diferencias no explicadas, 0 divergencias check/run y 0 divergencias debug/release; 296 transiciones de For adjudicadas. Sus 8 marcas «pérdida NETA» son cuatro modos de cada una de `-b[0]` y `not b[0]`: main emite E0103 causal en `[]` y otro E0103 dependiente en el operando; candidato mantiene E0103 `[16,18)` y rechaza ambos programas. Las 4 «pérdidas de diagnóstico» son `not a[0]` tras consumir `a`: E0103 secundario de main pasa a E0202/definitely_consumed, sin aceptación. No se silenció el clasificador.
- Medidor objetivo con binario release final: 15/29, sin programa nuevo ejecutable; este corte corrige una violación de la barrera de aceptación previa a B4. Log D:/nexo-work/sol-l06b-c10-logs/objetivo-final.log.
- SHA-256 de log de puerta final: C0162C4E8B2EBB3F08841712C76780B91D2734269D30F44BD8B045E8AC11216D. SHA-256 del informe de barrido: 810EE7887A3F563AF6D944320367AD57F804B2B4274740EAD28C274714DA27B1. Todo el trabajo de producto está publicado en `73f06fe`; resta publicar este estado. No se declara PASS de D ni D'.
