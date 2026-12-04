# I07c P0 — informe de reapertura (Tanda 2 en curso)

**Veredicto provisional B: PARCIAL; sin PASS.** Base `main` `978e138`; referencia `i07c-p0-ref`; árbitro D36: derivación manual, relación metamórfica sobre controles que modela `scripts/i07c_rd_oracle.py` (blob `d6fa0fa`) y `scripts/f5_oracle` donde aplique. El oráculo no se modifica. B revisa el diseño y este protocolo en una ronda separada. Tanda 1 ya cuenta para el máximo de tres.

El protocolo tiene un límite comprobado: `fn Main(){let t=true;var a=[];let x=a[(not t)];}` devuelve `sintaxis fuera del subconjunto: esperaba ')' vi 't' @43`; `fn Main(){let t=true;var a=[];let x=a[t];}` sí devuelve NX-E0102/I64/Bool [38,39), además de E0103 [27,29). Por tanto `a[(not t)]` no puede citarse como salida del oráculo. El control `let x:I64=t` también devuelve E0102/I64/Bool. Los cinco canarios lógicos se derivan de F0-0005 §§2.1, 8.1, 9.2 y F0-0002 §4.1.2; la relación cambia el primario al operando lógico completo. Los cuatro flujos L07b no modelados se comparan literalmente con `main` y se prohíbe `internal_error`.

Diez muestras metamórficas independientes (fuentes y salida literal del oráculo en `D:/nexo-work/p0-out/d36-controls.json`). Cada candidato sustituye el primer `[t]` por `[t and t]`; la derivación manual conserva E0102/type_mismatch, `expected_type=I64`, `found_type=Bool` y relación found_type en el primario indicado. Los demás C de cada control siguen siendo independientes.

| Muestra | Contexto | E0102 control | E0102 candidato derivado |
|---|---|---:|---:|
| M1 | `var a=[];x=a[t]` | [38,39) | [38,45) |
| M2 | `var a=[1];x=a[t]` | [39,40) | [39,46) |
| M3 | `var a=[];x=a[t];a=[1]` | [38,39) | [38,45) |
| M4 | `let a=[];x=a[t]` | [38,39) | [38,45) |
| M5 | `let a=[1];x=a[t]+1` | [39,40) | [39,46) |
| M6 | `var a=[[]];x=a[0][t]` | [43,44) | [43,50) |
| M7 | `let a=[[1]];x=a[0][t]` | [44,45) | [44,51) |
| M8 | `var a=[[]];x=a[0][t];a=[[1]]` | [43,44) | [43,50) |
| M9 | `let a=[1];x=a[t];y:I64=t` | [39,40) | [39,46) |
| M10 | `let a=[1];x=a[t];y=a[t]` | [39,40) | [39,46) |

| Conjunto y criterio fijado | Medición | Estado |
|---|---:|---|
| 5 canarios de proyección → NX-E0102 | 5/5 derivados; ejecutable pendiente | NO EVALUADO |
| L07b D4, D5, Pop/Push, R1 | esperado: ADR o identidad con main sin `internal_error`; ejecutable pendiente | NO EVALUADO |
| 852 fuentes: pérdida / alta falsa / retirada indebida = 0 | 5 fuentes congeladas coinciden con el oráculo; gate pendiente | NO EVALUADO |
| 20 corpus, 151.188 filas | gate pendiente | NO EVALUADO |
| 209 pruebas de zona y `validate.sh` debug/release | puerta pendiente | NO EVALUADO |
| TYPES 65 KiB 5/5 y margen ≥ +1.000 B | medición pendiente | NO EVALUADO |
| D1–D3, 17 de B y 12 residuales de 852 | medición pendiente | NO EVALUADO |
| D14 lecturas N=8.000 ≤ 1,10 × main | medición pendiente | NO EVALUADO |
| `scripts/f5_sweep`, base main | clasificador pendiente | NO EVALUADO |

S1–S5 coinciden 5/5 con el oráculo y las cinco fuentes congeladas de 852 coinciden 5/5. Esto solo valida los casos que modela. F4 permanece fuera de alcance: es un defecto de `Binary` sin proyección.
