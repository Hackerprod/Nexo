# F5-L06b — estado de Sol c5 (2026-12-10)

Rama `f5-b3b-l06b`; base `e313c1bc8541f8ddfc7ed3b0118d77a5454158e8`; referencia `origin/main@61eb1395a2ffc85711f1977067732586c1558005`. El trabajo se hizo en `D:/nexo-work/sol-l06b-c5`, sin modificar el diff ajeno de `C:/projects/Nexo`.

- `2188b894236fc9e77a4544d95a5e78e402be45ef`: el consumidor unario reconoce la variable diferida ya concretada por el contexto `I64`/`Bool`; regresiones de `-x`, `not x`, `[a]`, alias diferido, `for` anidado y barrera L08. Publicado fast forward.
- `81c7ff9a2bf6385057aa7609d918fec5709ec910`: matriz de iterandos y negativos exactos de tipo y E0103. Publicado fast forward.
- `52b9cdcf42c477352399a943d544d43203faa97e`: corrección de la adjudicación de cuatro firmas en `Pending.md`. Publicado fast forward.
- Pruebas dirigidas del árbol actual: `f0005_l06b` 12/12 debug; `cargo fmt --check`, `git diff --check` y el self-test de `f5_sweep` sin fallos.
- Primera puerta completa en clon limpio `D:/nexo-work/sol-l06b-c5-gate` sobre `2188b89`: exit 0, debug 2.334/2.334, release 2.336/2.336, `option_match126` y `result_match126` 5/5 a 65 KiB. Esta puerta precede a las pruebas nuevas de `81c7ff9`; no fundamenta el cierre del árbol final.
- Identidad congelada: 226 `.n` × 3 perfiles × `check`/`run` × debug/release, 2.712 comparaciones y 5.424 invocaciones, cero diferencias. Corpus SHA-256 `b0bbae86ae6820dd88bfc4102517da7305a1dc68078678e4b4577640cda1dece`; resultados en `D:/nexo-work/evidence/sol-l06b-c5/identity226/`.
- Barrido `f5_sweep` de 15.017 fuentes, perfil `f0-0005-b-v1`, en ejecución. Los 17 ejes For Array dirigidos: 7 iguales, 24 mejoras, 16 eventos de pérdida E0103 (cuatro programas × cuatro modos) que D' r1 adjudicó como transición esperada al inferir el elemento desde el cuerpo; cero `internal_error` o divergencias. El clasificador bruto llama esas 16 pérdidas «NETA (bloqueante)» y su salida se conserva sin editar en `D:/nexo-work/evidence/sol-l06b-c5/sweep-for-array/`.

Pendiente: terminar barrido general, `/MAP`, mutaciones con suite completa debug/release, puerta final sobre el último commit en clon limpio y registrar las cifras finales. No se declara PASS de D ni D', ni aprobación de fase.
