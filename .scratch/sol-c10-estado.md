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
