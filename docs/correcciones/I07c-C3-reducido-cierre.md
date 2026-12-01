# I07c C3 reducido — cierre de alcance, sin PASS

Base R1 `f78289d`; producto C3 `b682833` = registro pasivo R1 + H1
de C2 + vista D5. D5 es **no-op observable**: B halló C3 = R1 en
≈100.000 programas, 852 filas y 103 firmas, con vista = flags en
44.609/44.609 usos; cero mejoras, pérdidas, altas falsas o retiradas.
La vista cubre toda rama cuyo valor sea `if` y estructura C6. Tras
extraer `enter_if`, dos series de pila 65 KiB: C3 0/210, R1 15/210,
CPU 34–35 %; Wilson 95 % por serie en `c3-stack-rate-*-c87.json`.
Cuota C2 = C3 en
15/16/17 y cinco fronteras L±1 (13/12/9/8/30), con E0003 en L+1
(`c3-c87-quota*.json`). H1: diez fuentes C2 = C3 y solo E0103 retiradas
frente a `main` (`c3-c87-h1.json`); B r35 acreditó 95/95 H1.

**Defectos conocidos declarados, sin parche C3:** G1/G2 pierden la cadena
base–selector–elemento y el dueño de reserva al posponer una igualdad.
Repros D1–D3 (133/126/152 B) están en `c3-r2-r38-counterparts.json` del
commit `e0d28ea`; el mínimo de proyección de 164 B pierde E1303
`[152,155)` y añade `[145,146)`. Los **17 registros de B r35** son:
dos de la muestra (`b-projections-2026112403.json:1866`,
`b-projections-2026112401.json:1222:alpha`); cinco del corpus
(`2026112401:1222`, `t5-2026112402:265/1801/2721`, `2026112403:1866`,
todos con prefijo `b-projections-`); y diez extras del anexo
`b35-g1-contraejemplos.md` (los cinco IDs `*.json:N` anteriores y sus
cinco variantes `:alpha`). Hay duplicados por fuente entre esos
registros, conservados como observaciones distintas. Los **12 residuales
de 852** son las cuatro filas
`b-projections-2026112401:2853`,
`b-projections-t5-2026112402:1954/2557/2567`, sus cuatro formas
`*.json:N` y sus cuatro `:alpha`; fuentes/SHA y oráculo en
`e0d28ea:c3-g1g2-derivation-inputs.json` (`ablation`).

G3: dos ciclos retirados; D21:59 exige E1303 `[202,207)`
Array<I64>/Bool, origen `[184,185)`; ambos dieron `[213,214)`
Bool/Array<I64>. G4-8: el ciclo añadió E1303 `[89,91)` y conservó
`[97,98)` frente al único E0103 `[38,40)` del oráculo. Son dependientes
de G1/G2: ningún parche integrado. Las 232 fuentes históricas son
frontera de investigación, no regla; revisión en la campaña siguiente,
**fuera de I07c**.

**Contrato abierto:** filas propias v16-D16 C3 18/74 dirigidas, 5/45
matriz, 4/13 congeladas: cero fallos (`c3-c87-owned.json`); objetivo
previo P5 24/5/9 no acreditado. D15/D16 llevan M2, RS1, W1/W1a, SB,
W2, atomic_78, W0, F06 y duplicados a **C4**. RC1/ST1, vistas
compuestas, 15 D6 `match` (5,7,37,57,59,62,65,67,68,69,71,72,78,79,102),
cinco T5-array (1089,1217,1373,1421,1559), restantes P5 y dos H
(`s7021993:2024`, `s9908255:2902`) se proponen para **C6**; B debe
validar la reasignación antes de cambiar el contrato. G1/G2/G3/G4 y
proyecciones quedan **fuera de I07c**. Puerta
`validate.sh` en clon limpio: exit 0, 2.233/2.235 tests debug/release y
pila integrada 5/5 ambas (`c3-c87-validate.json`). Gate de 20 corpus:
151.188 filas, A/D/A-unmodeled/H-divergent = 0; **FAIL en las 15 D6**
enumeradas, únicos fallos (`c3-c87-cross.json`). Sondas finales: D5
103/103, sitios 852/852 sin pérdida/alta/retirada, M1 2/2 y T5 0/5
(`c3-c87-short-gates.json`). D14 C3/C2-PERF = 1,0925, seis salidas
idénticas (`c3-c87-d14.json`); `/MAP` 58.824 B, margen 7.736 B
(`c3-c87-map.json`). No se declara PASS.
