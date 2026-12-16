# F0-0005 B4/L08 — evidencia versionada de la ronda 1 y corrección

Base `origin/main@7736e618b742e5db5b71a445684af23a5eaf6f57`; candidato de la ronda 1 `origin/f5-b4-l08@d24a39488a4a4305583b8878b396478fa5d6058f`. Los informes independientes son `.scratch/val-f5/d-informe-b4l08-r1.md` y `.scratch/val-f5/dprima-informe-b4l08-r1.md`; este archivo conserva las cifras y comandos necesarios sin depender de esos archivos temporales.

## Ronda 1

- Puerta completa: `sh scripts/validate.sh` en clon limpio con `.git`, exit 0, 2.373/2.373 debug y 2.375/2.375 release; sondas TYPES 65 KiB 5/5 por programa. El blob de `scripts/validate.sh` coincide con `main@7736e61`.
- RD: `python -B scripts/i07c_rd_conformidad.py --verify <binario>`: 152/152 en debug y release. `/MAP`: `drive=22.352 B`, `resume_non_match=33.368 B`, pareja 55.720 B y margen +10.840 B ante 66.560 B.
- Identidad: `scripts/f5_sweep/historical_identity.py` recorrió 226 fuentes × tres perfiles × `check`/`run` × debug/release = 2.712 pares. **2.708 son idénticos byte a byte; los cuatro restantes son F5-P05**, que antes recibía NX-E0006/L07 `[431,435)` y ahora se acepta y ejecuta. El coordinador adjudicó esas cuatro transiciones como normativas: no se revierte la aceptación.
- Medidor: `python -B scripts/objetivo.py` registró 16/29 en `d24a394` frente a 15/29 en `main`; F5-P05 fue el avance y F5-P04 seguía en L07.
- C0: la auditoría completa y `--self-test` fallan en ambos árboles por el ancla obsoleta `src/check/types.rs:7078`, de la sesión i07c. La subauditoría de nombres, efectos y lowering informó `240 (+5 reviewed)`. La corrección de esa ancla pertenece a i07c; seguimiento 2026-12-19 en `Pending.md`.

## Defecto de núcleo confirmado por D' y corrección en curso

`fn Main(){var a:Array<I64>=[];Push(edit a,1);let s:Option<I64>=Some(1);}` debe dar `checked`/`unit`, pero `d24a394` devolvía NX-E0006/L07 `[30,34)` en ambos verbos y modos. La guarda de `src/check/pending_f5.rs` clasificaba `Some(1)` como diferido para toda la función; `src/check/types.rs` bloqueaba el `Push` ya tipado. El positivo de API Array del ADR §9.3 y F5-P04 (`corpus/objetivo/19_ordenacion.n`) pertenecen a la misma familia. La corrección y sus regresiones se describen en la enmienda del plan y en `tests/f0005_b4_constructor_context.rs`.

El medidor del árbol de trabajo corregido, ejecutado con `CARGO_TARGET_DIR=D:/nexo-work/sol-b4-c2-target python -B scripts/objetivo.py`, da **17/29**: F5-P04 ejecuta con stdout `[1, 2, 2, 4, 5]` y `[1, 2, 2, 4, 5, 8, 9]`. Este dato es de trabajo en curso; la puerta final y los diferenciales aún no se atribuyen a un commit publicado.

La puerta completa del árbol de trabajo corregido (`sh scripts/validate.sh`, target y temporales en `D:/nexo-work`, 24 workers, perfil `default` explícito dentro de la puerta) terminó exit 0: 2.376/2.376 debug, 2.378/2.378 release y 5/5 por sonda TYPES a 65 KiB. SHA-256 del log `d61f644bf9a15f32abbae169c93a804b90851e8732e0b44a390af6ff901d5e54`. Falta repetirla en clon limpio del commit publicado antes de entregar a D.
