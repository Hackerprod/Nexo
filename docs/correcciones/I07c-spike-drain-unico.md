# I07c — spike acotado: drenaje como único emisor de E1303

**Veredicto C: DESCARTADO. Sin PASS.** Una sola tanda sobre `origin/main` `86be04e`, rama `i07c-drain-unico-spike`, commit de código `26742a4`. La puerta mecánica falla en una regresión de núcleo reproducible; se detuvo allí, antes del gate D12 y los barridos, conforme a la regla de parada. No se modificaron tests ni `main`.

## Cambio y orden

`if_finish_join` coloca sus errores inmediatos E1303/E0102 en `ObligationKind::Join`; el drenaje de `Checker::function` los emite. Se quitó `truncate_pending_joins`. El drenaje conserva **el orden de registro de las obligaciones**, que sigue el recorrido de comprobación de hojas, en vez de ordenar por `found.start`: el ADR §4.1.2 (párrafo de orden fuente y N(d)) dice expresamente que comparar offsets iniciales no basta. Se reutiliza `emitted_sites`; no se añadió reserva por consumidor, libro de igualdades ni bit `legacy`. Parche conservado en `D:/nexo-work/spike-out/spike.patch` (SHA-256 `ef1034acbd7ef2607fb7cdb65904c96089ab0ae2c9590e6c9b918eb00c55b8f2`).

## Evidencia en orden

El binario main proviene del clon de integración en `86be04e`, cuya puerta completa terminó verde; release SHA-256 `4054170b4fd88479ebdd083757ba42cbb778fb936880dfb1855fad59493fad1e`. Se guardaron 51 salidas JSON de la línea base en `D:/nexo-work/spike-out/baseline/direct/`. El candidato release compiló en `D:/nexo-work/target-spike` bajo `heavy-lock` y tiene SHA-256 `42541dc4beb915f57b853f14e2975ab31c4c0ec2e61b27c542d8dc40e1c58ee7`.

| Conjunto | Línea base main | Candidato |
|---|---:|---|
| D1–D3 | 3 JSON | No evaluado: parada en puerta |
| Contraejemplos B | 17 JSON | No evaluado |
| Residuales de 852 | 12 JSON | No evaluado |
| Filas D6 | 15 JSON | No evaluado |
| Mínimos 127/160/159/162 B | 4 JSON | No evaluado |
| Auditoría 852; barrido 100.000 | No exigidos en paso 1 | No evaluados |

`validate.sh`: formato y clippy pasaron; `nextest` debug ejecutó 1.564/2.243 pruebas (1.563 pasaron, 1 falló) y canceló las 679 restantes. Release y `f5-stack65.py` no se ejecutaron. Log: `D:/nexo-work/spike-out/validate.log`, SHA-256 `b84c54b3b882bd5d39d45140f90c9b0b673a8fcec18a7cce3c427394c28ac510`. D12 (20 corpus, 151.188 filas), clases A/D/A-unmodeled, auditoría 852, D14 y `/MAP` quedaron sin ejecutar por esa misma parada.

**Primer fallo:** `i07c_deferred_mutation_cases::m00218_keeps_union_code`, fuente protegida `tests/fixtures/i07c_deferred_cases/indexed_union_code_change.n` (111 B; SHA-256 `7ee554e389e07b99642a0a6ac9bacb7a0b4281386c28dda299f829b7dd3c4c58`):

```nexo
fn Main(){let c=true;let ar=[1];var w=(if true then {return;} else {return;});w[if c then 1 else ar][w<[]]=1;}
```

Con `check --profile f0-0002-b-v2 --format json`, main emite `NX-E1303` en `ar` `[97,99)` (`I64`/`Array<I64>`) y `NX-E0103` en `[]` `[103,105)`; el candidato sustituye el primero por `NX-E0102/type_mismatch` **en el mismo span**, y conserva E0103. Salidas completas: `D:/nexo-work/spike-out/first-failure/{main,candidate}.json`. El test exige E1303; el oráculo RD no modela la asignación de esta fuente (`unmodeled: parser`), de modo que la prueba protegida y el diferencial main/candidato son la evidencia de esta divergencia. La coexistencia de un Join diferido y un error inmediato en el mismo sitio, junto con la deduplicación por `emitted_sites`, explica plausiblemente la sustitución de código; esta causa precisa no se aisló con una segunda variante.

**Mejora demostrada:** ninguna; los conjuntos de efecto no llegaron a medirse. **Empeoramiento demostrado:** cambia el código diagnóstico normativo en el caso anterior. Corregir la prioridad causal y la propiedad del sitio requeriría otra tanda o maquinaria que este spike prohíbe; se entrega el fallo sin parche adicional.
