# C3a continuación 65: bloqueantes D12 reproducibles (sin PASS)

El gate release con `--previous` C2 exacto (SHA de `main`
`585880cdec018073f72a93b32945b64c2daee6d759e789d0d04c8890aa6ea680`)
recorrió el primer corpus completo: 3.000/3.000 filas iguales a C2 tras
acotar la captura de origen. En el segundo corpus
`b-projections-t5-2026112402`, la primera pasada del candidato W1 dio
8 A, 26 A-unmodeled y 196 D. Se detuvo la puerta al primer corpus fallido.

Una variante local posterior, con captura de origen acotada, dio **2.998/3.000**
salidas idénticas a P2a en ese corpus. Las 2 diferencias fueron
fila 389 (mejora B) y fila 1296 (D). No se completó el gate global de esta
variante ni se atribuye a P2a el resto de los fallos de la primera pasada.
El primer corpus de esta variante había sido idéntico a C2 en
3.000/3.000, por eso el gate corto D12 de 1.000 fuentes variadas no los
había detectado. Los programas de abajo se obtuvieron por reducción
automática conservando la clase D o A-unmodeled del oráculo, ejecutando
`check --profile f0-0002-b-v2 --format json` y rechazando candidatos de
sintaxis accidental. El SHA es de la fuente ASCII exacta.
En las tres reducciones P1a y P2a dan salidas idénticas, y C2 coincide
con `main`: la primera divergencia de esa familia está en P1a, no en el
refactor P2a.

## P2a: D, corpus 2 fila 1 — 195 B

SHA-256 `751df13162a67f44386f61f03b84c35733265ee895f26a41921f021b5acc1027`.

```nexo
fn Main(){let p=true;let ar=[];var q=[];var r=[];var s=[];let a0=[(if 1then(if p then(if p then q[0]else r[0])else(if q then q else r)) else (if ar then ([r]) else (if p then[0] else q[0]))),r];}
```

El oráculo exige E0103 `[28,30)`, `[37,39)`, `[46,48)`, `[55,57)`
y E0102 `[70,71)`. P2a omite dos E0103, añade E0102 `[118,119)`
y E1303 `[125,126)`/`[154,157)`. La causa se inicia antes de W1:
la rama P1a que convierte el `if` de condición contaminada en `Tainted`
no separa su ausencia de los deberes de constructor y de los resultados
parciales de continuaciones anidadas.

## P2a: D, corpus 2 fila 39 — 222 B

SHA-256 `5e4e780b731b307000058e02d89cbbbe91d5f4e5d4697e890f7e4fe1e097af5d`.

```nexo
fn Main(){let p=true;let ar=[];let aar=[[1]];var q=[];var r=[];var s=[];let a0=[(if p then(if p then(if ar then[0]else r[0])else(if p then[r] else q)) else (if p then (if p then s else aar) else (if p then [r] else r)))];}
```

El oráculo da E0103 `[28,30)` y E1303 `[185,188)`; P2a conserva
el primero y añade E1303 `[215,216)` después de la incompatibilidad
causal. También existe antes de W1.

## P2a: A-unmodeled, corpus 2 fila 26 — 202 B

SHA-256 `23bccf08e2a3d17d12183d899681edec9bd25bdf5a23c9622cefb14d09a6a53b`.

```nexo
fn Main(){let p=true;let ar=[1];var q=[];var r=[];var s=[];let a0=[q,(if 1then(if p then[r]else ar)else(if p then[] else s))];let a1=(if p then (if 1 then [q,r] else ar) else (if p then true else ar));}
```

La salida P2a coincide en firma con la derivación del oráculo, pero el
oráculo marca la fuente como no modelada y el gate exige conservación de
`main`. Se requiere adjudicación independiente antes de contarla como
mejora; no se etiqueta defecto de núcleo por esa coincidencia sola.

## W1: cambio D propio, corpus 2 fila 1296 — 201 B

SHA-256 `5423dca034efe78115c96c5aad3809c1d049bfc522e2f0d04dcc607d440478a8`.

```nexo
fn Main(){let p=true;let ar=[1];var q=[];var r=[];var s=[];let a0=[(if 1then(if p then(if 1then[]else[]) else (if p then [q] else ar)) else (if p then s[0] else (if p then [r] else 1))),r];s=[[true]];}
```

El oráculo exige cuatro E0103 (`[38,40)`, `[47,49)`, `[95,97)` y
`[101,103)`) y dos E0102 (`[71,72)` y `[90,91)`), sin E1303.
P2a y W1 añaden E1303 `[181,182)`; W1 cambia su origen relacionado
de `[151,155)` a `[77,133)`. La reducción conserva tanto la clase D
como la diferencia W1↔P2a. Es un cambio de salida no adjudicado en
un programa ya erróneo; conservar el origen del primer `if` ausente no
basta para decidir qué deber compuesto posee el fallo. El intento local de
propagar explícitamente contaminación de condición conservó W1/W1a y
eliminó tres D del primer corpus, pero dejó esta fila D. La versión
publicada `1fe17df` y el intento local no se aceptan como referencia.

**Decisión de trabajo:** volver a P2a mientras se revisa el mecanismo
único de `ResultStatus`/deber de constructor para la familia de P1a y W1.
No se modifica el esperado ADR ni se declara PASS. C3 permanece abierto;
corpus completo, fuzz amplio, D14, validate.sh y pila no evaluados.
