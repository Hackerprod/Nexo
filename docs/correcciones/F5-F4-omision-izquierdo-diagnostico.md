# F5-F4-OMISION-IZQUIERDO — diagnóstico de la causa y cambio mínimo propuesto

Estado: **diagnóstico, sin implementación**. No modifica código de producto ni tests; no declara PASS. Base de código leída:
`origin/main` = `312d122` (`src/check/types.rs`, líneas citadas sobre ese blob). Binarios usados: los de `target-f5-h1b`
(debug SHA-256 `73349272…55B0`, release `C5DB7372…C10B`; H1b ya está integrado en `312d122`), perfil `f0-0005-b-v1`,
`check`/`run`, debug/release (resultados idénticos en las tres combinaciones probadas).
Hallazgo origen: `Pending.md` fila `F5-F4-OMISION-IZQUIERDO` (fecha límite 2026-12-09).

## 1. Hallazgo reducido

Con un operando izquierdo aritmético que es **`and`/`or`** (resultado `Bool`, dominio I64 incumplido) y un operando derecho cuyo
resultado queda **contaminado** (`Type::Tainted` con el hecho marcado), el compilador omite el NX-E0102 del operando izquierdo y emite
solo el defecto interno del derecho:

```
fn Main(){let t=true;let x=(t and t)/(1<t+1);}
  obtenido : NX-E0102 [40,41) `t`  (expected I64, found Bool)
  esperado : NX-E0102 [28,35) `t and t`  +  NX-E0102 [40,41) `t`
```

Discriminantes medidos (22 fuentes, ver §4 y los controles C1–C6):

| Eje | Omite el izquierdo | No lo omite |
|---|---|---|
| Izquierdo | `and`/`or` (incluso agrupado) | `not t`, `1<2`, `t==t`, `t`, `true`, `(t<t)` |
| Derecho | comparación/igualdad (`1<t+1`, `1==t+1`, `1<(t+1)`, `1<1+t`), `if`, `and`/`or` con un hijo defectuoso | aritmética/unario/índice/llamada con hijo defectuoso (`t+1`, `-(t+1)`, `a[t+1]`, `(t+1)*2`), comparación sin defecto (`1<t`, `1<2`) |
| Operador padre | `+ - * / %` (los cinco) | — |

Los otros casos citados en el Pending no son este defecto:
`let x=(t and t)+a[t and t];` con `a` concreta (`let a=[1]`) informa ambos errores; con `var a=[]` se omite el **selector**
(`a[t and t]`), no el izquierdo: es el canario de I07c `F5-H1B-SELECTOR-ELEMENTO-DIFERIDO` (§10.1), mecanismo distinto
(resolución de proyecciones diferidas). Igual para `1*(true or t)+a[(t or b)]` con `var a=[]`.

## 2. Causa raíz (traza, `src/check/types.rs` @ `312d122`)

Dos piezas se combinan; ninguna sola produce la omisión.

**Pieza A — el resultado de `and`/`or` no se compara con I64 en el sitio del operando.**
1. `enter_binary` (10664) visita el operando izquierdo de un operador aritmético bajo un hecho de rol `FactRole::Operator`
   (`child_fact(.., FactRole::Operator, ..)`, 10693-10699) con contexto esperado `I64`.
2. Un `and`/`or` termina en `Frame::LogicalRight` (11383-11407), que entrega su resultado como
   `PrecomputedType::ContextualWhole(Ok(Bool))`.
3. `check_against_context_one` solo compara un `ContextualWhole` con el esperado si el rol del hecho es
   `Expression | Statement | Selector` (`contextual_value`, 13268-13279); para `Operator` fija `ContextUse::Propagated`
   (13393-13399) y **no emite** el desajuste Bool↔I64 en el operando. (Los otros izquierdos, p. ej. `1<2`, `t`, `not t`,
   producen un `Err` en su propio sitio y entran por la rama `Err` de `Frame::Binary`, que registra el error del izquierdo
   — 11570-11610 — por eso no se omiten.)
4. El `Ok(Bool)` llega a `Frame::Binary` (11565): `numeric && left_type != I64 && !Deferred` → `left_domain_failed = Some(true)`
   (11632-11660) y se programa `Frame::BinaryIndependentRight` (11669-11680). La denuncia del izquierdo queda **delegada al
   manejador del operador** (`Expr::Binary`, rama `BinaryLeft`, `return Err(mismatch(primary_span(left), …"I64"…))`, 14086-14094).

**Pieza B — la «contaminación» del hermano derecho se confunde con la del izquierdo.**
5. Un derecho comparación cuyo propio hijo falla se traga el error: `finish_binary_right`, 15017-15033
   (`record_error(error); …; fact_mut(visit).tainted = true; return Ok(Type::Tainted)`). `if` y `and/or` hacen lo mismo con
   sus hijos. Una aritmética/índice/llamada defectuosa, en cambio, propaga `Err` y no marca el hecho.
6. En `Frame::BinaryIndependentRight` (11907-11950) `merge_child(binary_fact, visit, true)` (11926; `merge_child`:
   3777-3783 hace `parent.tainted |= child.tainted`) **suma la contaminación del derecho al hecho del operador antes de
   llamar** a `check_against_context_one(.. BinaryLeft{ independent_right: Some(right_failed) })` (11938-11947).
7. El manejador `BinaryLeft` interpreta ese `tainted` como «un hijo *izquierdo* ya registró su error»
   (comentario en 14069-14081: «suppress the operator error that would depend on the invalid left value») y **devuelve
   `Ok(I64)` sin emitir** el error de dominio del izquierdo (14069-14081 precede al `return Err(mismatch(..))` de 14088).

Resultado: el izquierdo es el primer operando incompatible (ADR) pero su diagnóstico no lo emite ni el sitio del operando
(pieza A) ni el operador (pieza B). El defecto es **preexistente** (idéntico antes de H1b: el hallazgo lo registró D/D').
La comprobación de que `and/or` es el único izquierdo afectado es empírica (fila «Izquierdo» de §1) y coincide con A: es el único
resultado que viaja como `ContextualWhole`.

## 3. Cambio mínimo propuesto (no implementado)

**Un cambio localizado en `Frame::BinaryIndependentRight` (`types.rs` 11925-11950):** el manejador `BinaryLeft` debe ver solo
la contaminación del *izquierdo*; la del derecho se suma después.

```text
let right_tainted = fact(visit).tainted;                 // ya existe (11925)
let left_tainted  = fact(binary_fact).tainted;           // NUEVO: antes de fusionar
merge_child(binary_fact, visit, true);                   // ya existe (11926)
fact_mut(binary_fact).tainted = left_tainted;            // NUEVO: el manejador BinaryLeft solo ve la del izquierdo
..check_against_context_one(.. BinaryLeft{independent_right: Some(right_failed)} ..)..  // ya existe
fact_mut(binary_fact).tainted |= right_tainted;          // NUEVO: restaurar la unión para el consumidor exterior
```

(≈ 3 líneas; sin estado nuevo ni cambio de firmas; el comportamiento exterior —`tainted` tras la operación— es el mismo que hoy).
Efecto: en `(t and t)/(1<t+1)` el manejador alcanza `return Err(mismatch(primary_span(left)…))` (14088) y el izquierdo se
denuncia; el defecto interno del derecho ya se había registrado (`finish_independent_binary_rhs`, 16558). El orden de
emisión coincide con el de los controles C3/C4 (izquierdo, luego derecho).

Alternativas descartadas:
- Igualar el rol del hecho (admitir `Operator` en `contextual_value`, 13268): arrastra el mecanismo de «sitios sintéticos»,
  altera la deduplicación y toca la zona de I07c; blast radius mayor para el mismo efecto.
- Dejar de propagar `tainted` del derecho al operador en `Frame::BinaryIndependentRight`: rompe la regla ADR de que un
  operando contaminado no cuenta como denuncia del dominio de la operación exterior (los selectores/consumidores posteriores
  dejan de ver la operación como contaminada).
- Distinguir por `and/or` en el manejador: sería un parche por patrón de fuente (AGENTS.md, principios de ingeniería).

## 4. Fuentes mínimas y resultado esperado según el ADR

Reglas del ADR usadas (esperados **transcritos de las reglas, no del binario**):
- **R1**, `F0-0005` §12 (trazabilidad A2 §13.17, fila completa, `docs/adr/F0-0005-operators-control-collections.md` ≈ l.1775): «`+ - * / %` … expected_type=I64; found_type=tipo concreto del **primer operando incompatible de izquierda a derecha** … Primario y relación found_type sobre ese operando; sin expected_type fuente».
- **R2**, `F0-0002` §4.1.2 (párrafo «Se mantienen las prioridades locales de §§4.6 y 13.17», `docs/adr/F0-0002-second-slice.md` ≈ l.357, bajo §4.1.2.5): solo se denuncia el primer operando incompatible con I64; «se comprueban además los defectos internos independientes del otro operando, sin una segunda denuncia del dominio de la misma operación».
- **R3**, `F0-0005` §8.1 (≈ l.567): «And/or/not exigen Bool; aritmética I64»; el resultado de `and/or` es `Bool` (§2.2), por lo que `t and t` como operando aritmético incumple el dominio.
- **R4**, `F0-0002` §4.1.2.5 / §13.9: un sitio independiente (defecto interno de un operando) se denuncia aunque el hermano esté denunciado; orden de emisión: izquierda a derecha (recorrido de §4.1.2.1).

Todas las fuentes empiezan `fn Main(){let t=true;let x=` y terminan `;}`; los offsets son de la fuente completa.

| ID | Expresión | Esperado (ADR) | Obtenido hoy (debug/release, check/run) | Tras el cambio |
|---|---|---|---|---|
| S1 | `(t and t)/(1<t+1)` | R1 `[28,35)` `t and t` (I64/Bool) + R2/R4 `[40,41)` `t` | solo `[40,41)` | ambos |
| S2 | `(t or t)/(1<t+1)` | `[28,34)` `t or t` + `[39,40)` `t` | solo `[39,40)` | ambos |
| S3 | `(t and t)+(1<t+1)` | `[28,35)` + `[40,41)` | solo `[40,41)` | ambos |
| S4 | `(t and t)-(1==t+1)` | `[28,35)` + `[41,42)` | solo `[41,42)` | ambos |
| S5 | `(t and t)*(1<(t+1))` | `[28,35)` + `[41,42)` | solo `[41,42)` | ambos |
| S6 | `(t and t)%(1<1+t)` | `[28,35)` + `[42,43)` | solo `[42,43)` | ambos |
| S7 | `(t and t)/(if t then t+1 else 2)` | `[28,35)` + `[48,49)` | solo `[48,49)` | ambos |
| S8 | `(t and t)/(1<(1<t+1))` | `[28,35)` + `[43,44)` | solo `[43,44)` | ambos |
| S9 | `(t and t)/(t and (1<t+1))` | `[28,35)` + `[47,48)` | solo `[47,48)` | ambos |
| S10 | `((t or t))/(1<t+1)` | `[29,35)` `t or t` (primario bajo agrupación, S6-COR) + `[41,42)` | solo `[41,42)` | ambos |
| S11 | `(t and t)/(1<t+1)+2` | `[28,35)` + `[40,41)` | solo `[40,41)` | ambos |
| Q7 | `let x:Bool=(t and t) / ((true == 1) + ((t and t) >= true));` | R1 `[33,40)` `t and t`; igualdad antes del dominio (`F0-0002` §4.1.2.5): `1` `[54,55)` expected Bool/found I64; dominio de `>=` en el operador `[70,72)` (F5-O09); el resultado de `/` es derivado (V) y no se compara con la anotación | `[54,55)` + `[70,72)` (2) | 3 diagnósticos |

Controles (no cambian con el cambio; fijan que el mecanismo es el descrito):

| ID | Expresión | Esperado | Obtenido hoy |
|---|---|---|---|
| C1 | `(not t)/(1<t+1)` | `[28,33)` `not t` + `[38,39)` `t` | ambos |
| C2 | `(1<2)/(1<t+1)` | `[28,31)` `1<2` + `[36,37)` `t` | ambos |
| C3 | `(t and t)/(1<t)` | `[28,35)` + `[40,41)` (`1<t`: tipos concretos distintos denuncian el derecho, `F0-0005` §8.1; el izquierdo lo denuncia R1) | ambos |
| C4 | `(t and t)/(t+1)` | `[28,35)` + `[38,39)` `t` | ambos |
| C5 | `(t and t)/(1<2)` | solo `[28,35)` (el derecho `Bool` es el segundo operando incompatible: R2) | solo `[28,35)` |
| C6 | `t/(1<t+1)` | `[27,28)` `t` + `[32,33)` `t` | ambos |

Nota de procedencia: la columna «Esperado» de S1–S11 se obtiene aplicando R1–R4 a la fuente (izquierdo `and/or` = primer
operando incompatible; defecto interno del derecho = sitio independiente); coincide con el comportamiento del binario en los
controles C1–C4 y C6 (misma regla, izquierdo no lógico), que es la comprobación cruzada. Q7: D (fix3) midió 3 diagnósticos en un
mutante que «se acerca más al ADR»; esta derivación explica por qué (el tercero es el izquierdo omitido).

## 5. Riesgos e interacciones

- **Zona I07c §10.1** (`docs/I07c-PENDIENTE.md`, `resolve_pending_projections` ≈ `types.rs:5226`): el cambio **no toca** la
  resolución de proyecciones ni `branch_accept`; solo cambia qué `tainted` ve el manejador `BinaryLeft`. El canario de I07c
  (`var a=[];a[true and true]=1;` → `internal_error`, selector con elemento diferido) es independiente y sigue abierto.
- **`tests/i07c_s4_context_regressions.rs`** (6 casos con la salida CLI completa fijada): por lectura, ningún caso reúne
  izquierdo `and/or` aritmético con derecho contaminado por tragado: `context_negative/positive` (`true+([r] or r)`: izquierdo
  literal `Bool`, entra por la rama `Err`), `index_selector` (izquierdo con base errónea, `tainted` propio del izquierdo),
  `assignment_rhs`/`statement_taint`/`if_branch_value` (sin aritmética con izquierdo lógico). Hay que **ejecutarlos** para
  confirmarlo; no se ha podido (no se compila en este encargo).
- **Cambia salida de programas ya rechazados** (más un NX-E0102 en los casos S*); no cambia programas aceptados. Requiere
  regresión nueva: S1 como test de CLI completo (check/run, debug/release) con el esperado de §4 transcrito del ADR, más C5 y
  C3 como guarda de no-duplicación.
- **Dedupe por operación**: el cambio no emite un segundo dominio de la misma operación (S1 emite el izquierdo y el
  defecto interno, no el dominio del derecho `1<t+1`); C5 fija que el derecho Bool no se denuncia.
- **Tamaño de pila (`drive`/`resume_non_match`)**: el cambio vive en el ayudante/rama de `Frame::BinaryIndependentRight`,
  fuera de los marcos medidos; aun así, `scripts/f5-frame-sizes.py` y `f5-stack65.py` deben repetirse (regla F5-pila-r1).
- **Flujo**: núcleo (diagnóstico del span primario de una regla) → defecto de núcleo bloquea (AGENTS.md); causa de una
  función y un archivo, pero con interacción de contaminación/hechos: **no es vía rápida**; Flujo B completo (A plan, B, C, D/D').

## 6. Reproducción

```text
nexo.exe check <fuente.n> --profile f0-0005-b-v1      # debug y release; run da lo mismo
```
Fuentes y salidas en `D:/nexo-work/sweep-f4/` (efímeras); esta tabla es la evidencia versionada.
