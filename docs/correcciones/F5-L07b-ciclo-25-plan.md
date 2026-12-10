# F5-L07b ciclo -25 — plan

## Alcance y causa raíz

Corregir el taint de ramas fallidas de `match` que se extiende a toda función F5. La causa comprobada en `src/check/types.rs` es que `MatchStage::Done` marca taint cuando `value_failed` sin comprobar si la expresión forma parte de un operando de intrínseca de Array. Esto suprime diagnósticos de usos escalares posteriores que `main` emite.

## Requisitos y mecanismo

- Conservar el taint causal solo dentro del recorrido de operandos de `Push`, `Pop`, `JoinArrays` y `Len`, incluidos nodos anidados y grupos.
- La delimitación será un hecho de visita heredado por los hijos del operando; no cambiará el `CheckContext` semántico ni las llamadas ajenas a las intrínsecas.
- El hecho de alcance reutilizará el sitio de llamada ya registrado en su visita padre; `i07c_structural_invariants::c0_span_key_audit_is_line_independent_and_rejects_unreviewed_uses` debe seguir verde.
- Mantener la supresión de E0103 espurio para `JoinArrays(match ...)` contaminado.
- Añadir identidad exacta con main para el `match` contaminado sin arrays seguido de condición, índice, llamada, reasignación, literal Array y otro `match`.
- Cubrir el nombre `Note` en la guarda diferida de `pending_f5` y añadir un test con una intrínseca dentro del objetivo de la barrera.
- Registrar como equivalentes/nominales `y03`, `y04`, `y22`, `y23`, `y26`, `y27`; comprobar un testigo de `y25`.
- Restaurar únicamente los textos documentales de `main` alterados durante el merge `5537423`; conservar contenido propio L07b y añadir las deudas solicitadas.
- Revisar la entrada añadida a `LOWERING_BASELINE`; revertirla si es redundante. Si se conserva, justificar el sitio L08 que representa y registrar por separado el ancla obsoleta que hace fallar la autoprueba en `main`.

## Pruebas y evidencia exigida

- Regresión exacta para los seis usos escalares y positivos de control.
- Contraejemplo `Note` y objetivo anidado de la barrera.
- Auditor C0 de `span_key` después de crear el hecho de alcance.
- Generador propio de al menos 12.000 programas escalares, identidad con binario de `main` en check/run.
- Mutación solo de los archivos cambiados y veredicto por fallo de test; justificar supervivientes sin programa.
- Barrido `f5_sweep` completo de `main` con al menos 15.000 fuentes, semilla nueva, perfil runtime por defecto.
- `scripts/validate.sh` completo en clon limpio; usar `heavy-lock.py` antes de barrido, compilación fría o puerta.

## Efectos laterales y límites

La marca de visita no altera un diagnóstico por sí sola. Se propaga solo a descendientes de un operando de intrínseca y se consulta al cerrar `match`. No se toca `docs/adr/F0-0002-second-slice.md`; no se reescribe historial ni se usa force push. Los informes internos no sustituyen veredictos de D o D'.

## Orden

1. Completar la delimitación del taint y sus regresiones.
2. Corregir guarda, test de barrera y documentación solicitada.
3. Ejecutar pruebas dirigidas, mutaciones, generador diferencial y barrido con cerrojo.
4. Commit de la solución; clonar ese commit limpiamente en D: y pasar la puerta completa; después push fast-forward a `f5-b3b-l07b` y verificar HEAD remoto.
