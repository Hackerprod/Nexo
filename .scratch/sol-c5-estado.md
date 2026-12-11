# F5-L06b — estado de Sol c5 (2026-12-10)

Rama `f5-b3b-l06b`; base `e313c1bc8541f8ddfc7ed3b0118d77a5454158e8`; referencia `origin/main@61eb1395a2ffc85711f1977067732586c1558005`. El trabajo se hizo en un clon nuevo en D:, sin modificar el diff ajeno del árbol original.

- `2188b894236fc9e77a4544d95a5e78e402be45ef`: el consumidor unario reconoce la variable diferida ya concretada por el contexto `I64`/`Bool`; regresiones de `-x`, `not x`, `[a]`, alias diferido, `for` anidado y barrera L08. Publicado fast forward.
- `81c7ff9a2bf6385057aa7609d918fec5709ec910`: matriz de iterandos y negativos exactos de tipo y E0103. Publicado fast forward.
- `52b9cdcf42c477352399a943d544d43203faa97e`: corrección de la adjudicación de cuatro firmas en `Pending.md`. Publicado fast forward.
- Pruebas dirigidas del árbol actual: `f0005_l06b` 12/12 debug; `cargo fmt --check`, `git diff --check` y el self-test de `f5_sweep` sin fallos.
- Primera puerta completa en clon limpio sobre `2188b89`: exit 0, debug 2.334/2.334, release 2.336/2.336, `option_match126` y `result_match126` 5/5 a 65 KiB. Esta puerta precede a las pruebas nuevas de `81c7ff9`; no fundamenta el cierre del árbol final.
- Identidad congelada: 226 `.n` × 3 perfiles × `check`/`run` × debug/release, 2.712 comparaciones y 5.424 invocaciones, cero diferencias. Corpus SHA-256 `b0bbae86ae6820dd88bfc4102517da7305a1dc68078678e4b4577640cda1dece`.
- Barrido `f5_sweep` completo: 15.017 fuentes, perfil `f0-0005-b-v1`, semilla 20261210; 15.007 iguales, 24 mejoras, 16 eventos brutos de pérdida E0103 (cuatro programas × cuatro modos) adjudicados como transición esperada por D' r1 con gemelos y F0-0002 §4.1.2/F0-0005 §8.2. Cero `internal_error`, divergencias o diferencias sin explicar. El clasificador llama esas 16 pérdidas «NETA (bloqueante)»; su salida se conserva sin editar. Corpus SHA-256 `d8c6b6c21de03d5a16a918e2a8d1d9dc7b94136d8b9a457c3c089b27b188ff12`; resultados SHA-256 `f5105915157bfed5eb042711791bf0eff2ee8e421ebbb5365cfc466fd31894b4`.
- `/MAP` con rustc 1.99.1: `drive=22.352 B`, `resume_non_match=33.368 B`, pareja 55.720 B y margen +10.840 B ante 66.560 B, igual a `main`; mapa SHA-256 `3b0df88a6d19bde6de9be8a4326ef145671b1942871a96df7f558c3dcb1ae6d5`.
- Mutación terminada (pasada única, perfil `default`, suites debug/release): `t12`, `l03`, `l11`, `m04`, `m05`, `m15`, `m19`, `m24`, `m27`, `t05`, `t06`, `l02`, `l08`, `unary_neg` y `unary_not` murieron por fallo de prueba en ambos perfiles. En `t12`, `l03` y `l11` terminó la suite completa de cada perfil; los demás pararon en el primer fallo. Los 15 archivos quedaron restaurados por SHA-256 y el clon de mutación limpio. Manifiesto SHA-256 `c9a12bb819ee7a323b188d6785bdc243b8d60f835eabd4514a1fd9abf7ff3420`.

Pendiente: puerta final sobre el árbol completo en clon limpio y registrar su resultado. No se declara PASS de D ni D', ni aprobación de fase.
