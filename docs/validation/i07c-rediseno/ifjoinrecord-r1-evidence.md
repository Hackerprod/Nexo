# IfJoinRecord R1: registro pasivo, en validación

Base C2: `5609909`; el producto previo conserva el blob C2 de `types.rs`.
R1 añade identidad `(ConsumerId, OccurrenceId)`, referencia, testigo,
igualdades compatibles del journal, reserva diagnóstica con tres estados,
ancla de forma, estado y vista `legacy` permanente. G1–G4 no están activos.

La evidencia de la tanda 72, en `D:/nexo-work/sol/r1/`, corresponde al árbol
de código cuyos SHA-256 son `types.rs` `d1c529086ce31e53e2e33c0ab87d7623859e5e4987448c6430584ef93e044eaf`
y `i07c_c0_span_audit.py` `9201e7447b7416cfd88c14d73c7b50b79684a8e35d7405764199bdf87b3eafbe`.
Ambos coinciden con el clon de validación `C:/nexo-work/val/i07c-r1`.

| Comprobación | Resultado |
|---|---|
| Identidad C2/R1 release | 20 corpus, 151.188 filas; 60.100 variadas (60.087 únicas); 18.000 de B (17.850 únicas); código de salida, stdout y stderr idénticos |
| Límite `match` y exteriores | 103 + 7 salidas idénticas, incluidos perfiles debug |
| Contrato propio y discriminadores | 8/0/2; 34 pares sin diferencia |
| `validate.sh` en clon limpio | debug 2.232/2.232, release 2.234/2.234; fmt, Clippy, selección y pila 65 KiB verdes |
| `/MAP` rustc 1.99.1 | pareja `drive` + `resume_non_match` 61.816 B; margen 4.744 B sobre 65 KiB |
| R9 | `verify_r9_contract.py` sin fallos |

El reporte de identidad `r1-identity-gate.json` tiene SHA-256
`3c2af0881ab6583f328502be3e8a7dc81a38a407356ec9c566cf4eaefa043569`.
El log completo `validate-full-r2.log` tiene SHA-256
`efd8c00ffc31978e45e2564a494c0b5b270c492f5b71cfed2162114ffebca3a0`.
Los binarios release C2/R1 tienen SHA-256 `5152b0dbffd583a5cb1415d47a2bad4f7285c7d1c188cae542ae5334425025ed`
y `4065a5a039b492bdf822878420928508c3f033703fd6d2637755fdb599ae501c`.

## D14 y excepción D20

Patrón de lecturas N=500/4.000/8.000, medición `perf-fair.json` (SHA-256
`68e75e622497e89f802d295e18eae477599e27e86ef082fdd4e6499a6816b33d`):

| N | main s | C2 s | R1 s | R1/C2 |
|---:|---:|---:|---:|---:|
| 500 | 0,187 | 0,346 | 0,379 | 1,095 |
| 4.000 | 6,073 | 17,527 | 18,046 | 1,030 |
| 8.000 | 24,583 | 107,860 | 111,038 | 1,029 |

El cociente 8.000/4.000 de R1 y C2 es ≈6,15 en ambos; R1 no altera
el exponente medido respecto a C2. R1/main es 4,52× en N=8.000 y no
alcanza el objetivo general de ~3×. La decisión D20 del coordinador permite
publicar R1 porque el sobrecoste sobre C2 queda bajo el 10 %; exige medir
cada commit posterior y corregir la deuda antes del gate final de C6.
La deuda y su dueño constan en `.scratch/pendientes-c3-notas.md` del
coordinador. Esta excepción no equivale a PASS del corte.
