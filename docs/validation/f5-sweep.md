# Barrido diferencial F5 (`scripts/f5_sweep/`)

Andamiaje de validación (no es oráculo normativo): compara un ejecutable **base** con uno **candidato** sobre fuentes generadas por ejes y
clasifica cada diferencia. Sirve para que el implementador lo ejecute antes de publicar y D/D' después, con el mismo corpus (semilla y SHA-256).
Solo usa binarios ya compilados; no compila ni toma el cerrojo pesado; usa como máximo 2 procesos (`--jobs` se recorta a 2).

## Uso
```
python -B -m scripts.f5_sweep.selftest
python -B -m scripts.f5_sweep.gen <semilla> [limite]            # recuento y SHA-256 del corpus, sin ejecutar
python -B -m scripts.f5_sweep.cli --base-debug B/debug.exe --base-release B/release.exe \
   --cand-debug C/debug.exe --cand-release C/release.exe --seed 1 --limit 2000 \
   --out D:/nexo-work/sweep-out/<corte> --transitions scripts/f5_sweep/transitions.json
```
Salida en `--out`: `meta.json` (semilla, SHA-256 del corpus y de los 4 ejecutables), `results.jsonl` (reanudable; una fila por programa con las 8
invocaciones: base/cand × debug/release × check/run), `report.json` y `report.md`. Perfil por defecto `f0-0005-b-v1` (`--profile`).
Los ejecutables deben ser copias privadas (otra sesión puede borrar o recompilar los de `target-*`).

## Ejes del generador (`gen.py`; 52.800 programas con la malla actual, semilla 1)
- **Roles de escritura/lectura indexada con valor** (`ROLES_RHS`, eje `rhs` ∈ {`1`,`true`}, compatible o no con el elemento): `widx_assign` `a[E]=R`,
  `widx_compound` `a[E]+=R`, `widx_nested_sel` `a[a[E]]=R`, `widx_2d_outer` `a[0][E]=R`, `widx_2d_first` `a[E][0]=R`, y las lecturas `ridx_2d_outer`/`ridx_2d_first`.
  Con elemento concreto y diferido. Expresiones F4 añadidas: `bad_add_r`, `bad_mul_r`, `bad_mod_or`, `q7`, `ctl_both` (control).
  `--roles` y `--exprs` restringen el corpus (el SHA-256 es el del corpus filtrado).
- **Rol** (18): `let` (sin tipo/I64/Bool), selector de lectura, de asignación y anidado `a[a[E]]`, condición de `if`/`while`, argumento de
  `Push`/`Print`, elemento de array, `Some`/`Ok`/`Err`, retorno de closure (I64/Bool), asignación y compuesta.
- **Expresión** (17): `and`/`or`/`not`/`and3`/mixta, comparaciones, aritmética, mal tipadas (`1+t`, `not 1`, `1 and t`) y los casos F4
  `(t and t)/(1<t+1)`, `(t or t)-(t<t+t)`.
- **Contenedor/elemento**: `[]` diferido, `[0]`, `[true]`, `[[]]`, `[[0]]` (concreto/diferido/anidado).
- **API**: ninguna, `Len`, `Pop`, `Push`, `JoinArrays`. **Anidamiento** 0–3 paréntesis.
El orden es determinista; `--limit` toma una muestra con `random.Random(seed)`. La identidad del corpus es su SHA-256 (`gen.corpus_sha`).

## Clasificación (`classify.py`)
Por programa y por invocación (debug/release × check/run), si la firma (tipo de resultado, diagnósticos código/subcausa/inicio de span, stdout) difiere:
| Categoría | Criterio |
|---|---|
| `internal_error nuevo` | el candidato da `internal_error`/timeout/salida no JSON y la base no |
| `perdida NETA (bloqueante)` | el candidato da MENOS diagnósticos **únicos** (código, subcausa, span; sin `NX-E0006`) que la base. Bloquea siempre y **no admite regla alguna** (ni `allow_loss`: `validate_rules` rechaza `allow_net_loss`); solo una PERMUTA puede tener regla documentada |
| `perdida de diagnostico de base` | ninguno de los dos da `internal_error` y el conjunto de diagnósticos de la base (código, subcausa, inicio y fin del span primario; sin la barrera L08 `NX-E0006`) **no** está contenido en el del candidato. Es una regresión: **solo** la whitelistea una regla con `"allow_loss": true` explícito (por defecto NO); una regla de «adición» nunca la cubre |
| `mejora` | la base daba eso y el candidato no |
| `transicion esperada` | coincide con una regla de `transitions.json` (ejes + tipos de resultado), con su motivo |
| `correcto->distinto no explicado` | cualquier otra diferencia: **hay que clasificarla a mano contra el ADR** (mejora derivada o defecto) |
| `divergencia debug/release` | un mismo binario difiere entre perfiles de compilación |
| `divergencia check/run` | un mismo binario da diagnósticos distintos en `check` y `run` (se ignora la barrera L08 `NX-E0006`) |
| `igual` | sin diferencias |
`report.md` agrupa por rol y cambio (sin offsets) y muestra el **programa mínimo** (el más corto) de cada grupo. No hay oráculo: «correcto» significa
solo «sin `internal_error`»; el veredicto de cada diferencia sale del ADR. Las reglas de transición se añaden a `transitions.json` con
`id`, `why`, `match` (ejes), y opcionalmente `base_kind`/`cand_kind`; cada corte documenta las suyas.

## Ampliación B1 (D/D' de F5-F4)
- **Consumidores exteriores del selector** (`ridx_outer_*`, `widx_outer_comp_*`): `-a[E]`, `not a[E]`, `not (a[E] and t)`, `Len(a[E])`, `a[E][0]`, `a[E][0]+=a[0]`, `a[E][0]+=a[0][0]`, `a[E]+=a[0]` con contenedor 1-D y 2-D.
- **`and`/`or` como PADRE del izquierdo F4** (`b1_<op>_<izq>_<der>`: 24 expresiones): izquierdo ∈ `((t and t)-(1<t+1))`, `((t or t)-(t<t+t))`, `((t and t)/(1<t+1))`; derecho ∈ `(not 1)`, `(1==true)`, `(t>false)`, `(1+t)`. Repro B1 exacto: `fn Main(){let t=true;let x=((t and t)-(1<t+1)) or (not 1);}` (rol `let_init`, contenedor `none`).
- Contenedor `none` (sin `var a`) para los roles que no usan `a`: formas mínimas sin ruido de `NX-E0103`. Corpus semilla 1: 203.136 fuentes; restringir con `--roles/--exprs/--apis`.

## Ampliación D43 (match, for y consumidores de un Err)
Roles nuevos: `match_scrut1`/`match_scrut2` (scrutinee de `match` con 1 y 2 armas con errores en el cuerpo; patrones `true/false` si la expresión es Bool y `0/_` si es I64), `for_iter` (`for i in E..<3{…}`),
`call_arg` (`AssertEq(E,1)`), `ret_fn` (`fn G()->I64{…return E;}`), más los ya existentes (`if_cond`, `while_cond`, `some`, `closure_ret`, `widx_outer_comp_*`). Expresiones con `b`: `or_b_plus1` `(t or b)+1` y `and_b_plus1` (el prefijo añade `let b=false;`).
Repros D ronda 3 presentes: N1 `fn Main(){let t=true;match ((t and t)/(1<t+1)){0=>{let z=1+t;},_=>{let z=2+t;}}}` y N2 `var a=[[]];a[(t or b)+1][0]+=a[0][0];`.
La regla `L07b-push-fija-elemento` se retiró de `transitions.json`: con la pérdida neta bloqueante ya no puede aplicarse (base E0103+E0006 → cand solo E0006 es neta) y una whitelist que sobra es superficie para ocultar regresiones.

## Ampliación L07b (D/D')
Roles `ROLES_L07B` (554 fuentes, sin eje de expresión): `jn_left`/`jn_right` (`JoinArrays` con operando arbitrario en ambas posiciones), `jn_nested_l/r` (otra intrínseca anidada), `jn_reuse` (resultado reutilizado),
`push_x`, `push_pop_q` (`Push(edit q,Pop(edit a))`), `len_join`, `len_a`, `pop_a`, `pop_then_push`, `push_join_len`; operandos `[None]`, `[[]]`, `[1,true]`, `[Ok(1)]`, `a`, `JoinArrays(a,a)`, `Pop(edit a)`, `[Len(a)]`, `[2]`, `[true]`;
contenedores concretos (`int`, `bool`, `int2`), diferidos (`def`, `def2`) y CONTAMINADOS (`tainted1` `[1,true]`, `tainted2` `[1+true]`, `taintq`).
`transitions.json`/`L07b-barrera` queda acotada: `match.container` ∈ {bool,int,int2,none}, `src_requires` (la fuente usa Push/Pop/JoinArrays/Len) y `src_excludes` (sin `[]`, `None`, `Ok/Err` sin anotación `:Result<`, `[[]]`), y `added_codes` ∈ {NX-E0102, NX-E1105}; `lost_codes` vacío y `allow_loss` false. Los campos opcionales `src_requires`/`src_excludes` son expresiones regulares sobre la fuente.

## Cómo añadir una transición sin ocultar regresiones
Una regla de `transitions.json` explica diferencias esperadas de un corte; no puede ocultar una pérdida. Checklist antes de añadirla:
1. **¿Solo añade?** La regla describe diagnósticos que el candidato recupera o añade (código, subcausa y span que el ADR exige y la base omitía). Declara `match` con los ejes mínimos (rol, expresión) y, si procede, `base_kind`/`cand_kind`.
2. **¿Base ⊆ candidato?** Todo diagnóstico de la base (código, subcausa, span primario) debe seguir en el candidato. Si no, la diferencia sale como `perdida de diagnostico de base` y la regla **no** la cubre: es una regresión que se investiga, no una transición.
3. **¿`allow_loss` necesario?** Por defecto no. Solo si el ADR exige que desaparezca un diagnóstico que daba la base (p. ej. un error espurio), la regla lleva `"allow_loss": true`, `"adr"` (cláusula) y `"why"`; `validate_rules` rechaza una regla con `allow_loss` sin `adr` y `why`, y el selftest comprueba que ninguna regla real tiene `allow_loss` y que una fuente que cumple la regla pero pierde un diagnóstico sigue clasificada como pérdida.
4. Acota la regla (ejes, no «toda la familia») y verifica con el arnés que el recuento de `perdida de diagnostico de base` es 0 antes de integrar; documenta en la nota del corte las transiciones añadidas con su cláusula del ADR.

## Límites y uso previsto
- Un `internal_error nuevo`, una `divergencia` o una diferencia sin explicar bloquean hasta clasificarlas; la regla de la ampliación por rol es
  añadir ejes (p. ej. más constructores o closures) cuando un grupo aparezca.
- Para decidir un corte hay que usar como base el **commit inmediatamente anterior** compilado en `release` y `debug`.
- Piloto de humo (no es validación): semilla 1, 150 programas, SHA-256 del corpus `c1bd04bd95b91b0a7f5168a544f5bf831fd257f7d26a85a8ee84c1ad3d8c32bc`,
  base `target-f5-base` (commit no identificado, muy anterior) frente a `target-f5-h1b`: 568 diferencias sin explicar, 28 transiciones
  esperadas, 4 `internal_error` nuevos (`a[(t and t and t)]=1` con elemento diferido: canario conocido F5-H1B-SELECTOR-ELEMENTO-DIFERIDO).

## Caso de regresión F4 (2026-12-04)
D y D' hallaron que F5-F4 pierde un diagnóstico de la base: `fn Main(){let t=true;var a=[true];a[(t and t)/(1<t+1)]=1;}` da base `[49,55]` y candidato
`[37,49]` (se pierde el del valor `1`). La primera versión del clasificador lo etiquetó «transición esperada» porque la regla comparaba solo si el candidato
*añadía* diagnósticos. Corregido: la pérdida es clase propia. Verificado con base=`main` (`bd/br.exe`) y candidato F5-F4 (`cd/cr.exe`, `D:/nexo-work/val-f5/d-f4-bin/`),
semilla 1, `--roles widx_*,ridx_2d_*,index_read,index_assign,index_nested --exprs bad_arith_l,bad_or_l,bad_add_r,bad_mul_r,bad_mod_or,q7,ctl_both,and,or,not,cmp,arith --limit 2500`:
260 programas (1.040 invocaciones, las 4 por programa) con `perdida de diagnostico de base`, todos con `index_assign`/`widx_*` (escritura indexada) y expresión
`bad_arith_l`/`bad_or_l`/`bad_mul_r`/`bad_mod_or`/`q7`; 0 en los controles (`ctl_both`, `and`, `or`, `not`, `cmp`, `arith`, `bad_add_r`) y 0 en lecturas; 1.452 `igual`; 0 `internal_error nuevo`.

## Ejes D49 (rondas 15–16 de F5-L07b)

Roles `d49_<consumidor>` (intrínseca fallida `{F}` como operando) y `d49o_<operando>` (formas aisladas), combinados con:

- **Intrínsecas fallidas** (`D49_FAIL`): `Len(Pop(edit a[true]))`, `Len(Pop(edit a[1+true]))`, `Pop(edit b[true])`, `Len(JoinArrays(a,[1+true]))`, `JoinArrays(a,[1+true])`, `Push(edit a,true)`, `Push(edit a,Push(edit a,true))`, `Len([1+true])` (Len de constructor).
- **Consumidores** (`D49_ROLES`): `and`/`or`, condición de `if`/`while`, `match` (cualquiera, `Bool`, entero, `Option` → E1303/E1325), aritmética, comparación y comparación anidada, `not`, `-`, argumento de `Push`/`Len`, índice como operando, uso posterior sin arrays, brazo erróneo con uso posterior.
- **Operandos aislados** (`D49_OPS`): `Len(<constructor>)` (`[1]`, `[]`, `[1,true]`, `Some`, `None`, `Ok`, `[[1+true]]`), índice como operando de `Push`/`JoinArrays`, `(Some)(1)`, `(Ok)(1)`, `(Err)(1+true)`, `match` con escrutinio contaminado y brazo erróneo sin arrays / con `Len(a)` posterior.

Nota: la `if`-expresión (`let x=if (t){1}else{2};`) y el `match` como expresión **no están en la gramática oficial** (NX-E0002 en base y candidato), por eso no hay eje de operando `if`/`match`-expresión: solo sus formas de sentencia. Como siempre, una diferencia solo es bloqueante si la clasificación no la explica (pérdida neta, internal_error, divergencias); la paridad de diagnósticos derivados con el gemelo de función es deuda [C] de D49 (revisión 2026-12-19), no defecto de aceptación.

### Reglas D49 y spot-check (base 9552ecb vs cand 432386d, 231 programas, `f0-0005-b-v1`)

Reglas acotadas (`transitions.json`): `D49-barrera-E0102` (roles `d49_*`/`d49o_*`, añade solo NX-E0102), `D49-barrera-match` (roles con `match`: NX-E0102/E1304/E1325) y `D49-barrera-push-lectura-propia` (solo `Push(edit a,a[0])`/`Push(edit a,Len(a))`: NX-E1105, F5-N14). Todas: `allow_loss=false`, `lost_codes=[]` (NX-E0006 se excluye por construcción de `_full`), `base_has_codes=[NX-E0006]` (la base DEBE tener la barrera) y `cand_lacks_codes=[NX-E0006]`, sintaxis diferida excluida (`[]`, `Len(None)`/`[None]`, `[[]]`), adr F0-0005 §8.2 y §4.1. NX-E0103/NX-E0113/internal_error siguen sin regla (bloqueantes).
Resultado: 636 «correcto→distinto no explicado» → 636 «transición esperada», 0 internal_error, 0 pérdidas, 0 divergencias; el selftest cubre los negativos (E0103/E0113 añadidos, E1304/E1105 fuera de su rol, base sin barrera, candidato que conserva la barrera, fuente distinta, sintaxis diferida).
Spot-check manual (34 programas de 10 firmas distintas, muestreo con semilla 7, `debug/check`), con la regla del ADR (§4.1 firmas; selector de índice I64; operandos de `and` Bool; patrones `Some` solo sobre Option):
- `Len(Pop(edit a[true]))`, `…a[1+true]…` en let/aritmética/cmp/`match`/índice/`push_arg`/`ifx_*`/`matchx_*`: 1 NX-E0102 en el selector (índice no I64 / `1+true`), §4.1 Pop(a:edit Array<T>) e índice I64 ✔.
- `Push(edit a,true)` con `a=[1]` (como operando, escrutinio, brazo): NX-E0102 en `true` (value:move T, T=I64; T lo fija el literal del array) ✔.
- `JoinArrays(a,[1+true])…` (cmp, not, match, matchx): NX-E0102 en `1+true` ✔.
- `Len(Len(Pop(edit a[1+true])))`: E0102 type_mismatch del selector + E0102 not_indexable de Len sobre I64 (Len(view Array<T>)) ✔.
- `…and t`, `((…)<1)<2`, `if (…) then`, `match (…){true=>…}` con Len(...) I64: 2 NX-E0102 (selector + operando no Bool / comparación) ✔.
- `match (Len(Pop(edit a[true]))){Some(v)=>…}`: E0102 + NX-E1325 constructor_type (patrón Option sobre I64) ✔; `match (JoinArrays(a,[1+true])){true=>…}`: E1304 non_exhaustive + E0102 ✔.
- `Push(edit a,a[0])`: NX-E1105 active_borrow_conflict (F5-N14: lectura de `a` en el valor choca con el préstamo edit; `JoinArrays(a,[a[0]])` entra por valor y no lo da) ✔.
- `let t0=1+true; … Push(edit a,Push(edit a,true))` (and_r, neg, if/match expr): 1 E0102 de la base (t0) + 2 nuevos (valor Unit ≠ T y `true`≠I64) = 3 ✔ (paridad con el gemelo: deuda [C] D49).
Ninguno de los 34 se explica por accidente; informe completo en el directorio de salida del barrido.
