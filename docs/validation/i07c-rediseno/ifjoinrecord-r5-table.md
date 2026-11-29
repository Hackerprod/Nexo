# I07c C3 r5 — reparto D18 y bits D5 medidos

Las fuentes, SHA-256 y salidas completas de `main` están en `r8-match-main.json`. Los quince esperados completos D6 están en `r13-match-d6.json`. En las ocho filas nuevas, `ADR if aislado` es la derivación del oráculo sobre el `if` extraído, trasladada a offsets de `match`; el oráculo no modela el empalme `match` completo. La salida completa sigue siendo una obligación de diseño y validación, no una igualdad acreditada por esta tabla.

Bits: F=FailedJoin, P=PartialNormal, D=Deferred, V=Divergent, Q=PendingDomain, T=tainted, E=expected, X=Err; `—` indica valor sin `if`. La traza íntegra por pasada y tipo está en `ifjoinrecord-r5-main-bits.json`.

| Fila | ID | main completo (código@inicio) | Esperado ADR / contrato | Estado D18 | D5 main FPDVQTEX |
|---:|---|---|---|---|---|
| 0 | `rejilla1-union-propia-denunciada` | 0103@64, 0103@73, 1303@132 | =main | main exacto | `11000100` |
| 1 | `rejilla1-union-propia-pendiente-else` | 0103@64, 0103@73 | =main | main exacto | `11000000` |
| 2 | `rejilla1-union-propia-pendiente-then` | 0103@64, 0103@73 | =main | main exacto | `11100000` |
| 3 | `rejilla1-anidada-primera-pendiente` | 0103@64, 0103@73, 1303@169 | =main | main exacto | `01000100` |
| 4 | `rejilla1-anidada-primera-denunciada-externa-incompatible` | 0103@64, 0103@73, 1303@143, 1303@151 | =main | main exacto | `11000100` |
| 5 | `rejilla1-anidada-else-denunciada` | 0103@64, 0103@73, 1303@149 | 0103@64, 0103@73 | declarada D6 | `11000100` |
| 6 | `rejilla1-anidada-else-pendiente` | 0103@64, 0103@73 | =main | main exacto | `11000100` |
| 7 | `rejilla1-anidada-else-denunciada2` | 0103@64, 0103@73, 1303@143 | 0103@73, 1303@143 | declarada D6 | `11000100` |
| 8 | `rejilla1-union-valida` | 0103@64, 0103@73, 1303@150 | =main | main exacto | `00000000` |
| 9 | `rejilla1-variable-pendiente` | 0103@64, 0103@73 | =main | main exacto | `—` |
| 10 | `rejilla1-literal-erroneo` | 0103@64, 0103@73, 0102@116 | =main | main exacto | `—` |
| 11 | `rejilla1-union-q-s` | 0103@64, 0103@73 | =main | main exacto | `00100000` |
| 12 | `rejilla1-union-valida-ar-q` | 0103@73, 1303@151 | =main | main exacto | `00000000` |
| 13 | `rejilla1-anidada-primera-q-1-ar` | 0103@73, 1303@142, 1303@170 | =main | main exacto | `01100100` |
| 14 | `rejilla2-anidada-primera-denunciada-externa-compatible` | 0103@64, 0103@73, 1303@143, 1303@171 | =main | main exacto | `01000100` |
| 15 | `rejilla2-anidada-primera-denunciada-externa-compatible-brazo2-compatible` | 0103@64, 0103@73, 1303@143 | =main | main exacto | `01000100` |
| 16 | `rejilla2-anidada-primera-pendiente-brazo2-compatible` | 0103@64, 0103@73 | =main | main exacto | `01000100` |
| 17 | `rejilla2-anidada-primera-pendiente-brazo2-array` | 0103@64, 0103@73, 1303@169 | =main | main exacto | `01000100` |
| 18 | `rejilla2-tres-niveles` | 0103@64, 0103@73, 1303@188 | =main | main exacto | `01000100` |
| 19 | `rejilla2-anidada-en-else-con-anidada` | 0103@64, 0103@73 | =main | main exacto | `11000100` |
| 20 | `rejilla2-match-anidado-con-anidada-pendiente` | 0103@64, 0103@73 | =main | main exacto | `00000100` |
| 21 | `rejilla2-match-anidado-con-discrepancia` | 0103@64, 0103@73, 1303@162 | =main | main exacto | `00000100` |
| 22 | `rejilla2-match-anidado-valido` | 0103@64, 0103@73, 1303@182 | =main | main exacto | `—` |
| 23 | `rejilla2-union-propia-denunciada-brazo2-compatible` | 0103@64, 0103@73, 1303@132 | =main | main exacto | `11000100` |
| 24 | `rejilla2-anidada-primera-pendiente-s-q` | 0103@64, 0103@73, 1303@169 | =main | main exacto | `01000100` |
| 25 | `rejilla2-anidada-primera-pendiente-s-q-brazo2-compatible` | 0103@64, 0103@73 | =main | main exacto | `01000100` |
| 26 | `tres-brazos-validos` | 0103@64, 0103@73, 1303@142 | =main | main exacto | `—` |
| 27 | `tres-brazos-primero-anidado-pendiente` | 0103@64, 0103@73, 1303@180 | =main | main exacto | `01000100` |
| 28 | `tres-brazos-primero-propia-denunciada` | 0103@64, 0103@73, 1303@131, 1303@162 | =main | main exacto | `11000100` |
| 29 | `tres-brazos-segundo-anidado-pendiente` | 0103@64, 0103@73, 1303@180 | =main | main exacto | `11000100` |
| 30 | `tres-brazos-segundo-propia-denunciada` | 0103@64, 0103@73, 1303@138, 1303@162 | =main | main exacto | `11000100` |
| 31 | `tres-brazos-segundo-incompatible` | 0103@64, 0103@73, 1303@127 | =main | main exacto | `—` |
| 32 | `B-178-anidada-pendiente-externa-q` | 0103@64, 0103@73, 1303@169 | =main | main exacto | `01000100` |
| 33 | `B-196-match-anidado-brazo-true-mas-1` | 0103@64, 0103@73, 0102@161, 1303@187 | =main | main exacto | `—` |
| 34 | `B-164-union-continuacion-true-mas-1` | 0103@64, 0103@73, 0102@124, 1303@155 | =main | main exacto | `01000100` |
| 35 | `B-106-tres-brazos-enteros` | 1303@79, 1303@98 | =main | main exacto | `11000100` |
| 36 | `B-139-propia-pendiente` | 0103@53 | =main | main exacto | `11000000` |
| 37 | `B-161-anidada-else-pendiente-denunciada` | 0103@53, 1303@129 | 0103@53 | declarada D6 | `11000100` |
| 38 | `A-valido-127` | checked | =main | main exacto | `00000000` |
| 39 | `A-anidada-pendiente-externa-compatible` | 0103@64, 1303@160 | =main | main exacto | `01000100` |
| 40 | `A-anidada-pendiente-brazo2-compatible` | 0103@64 | =main | main exacto | `01000100` |
| 41 | `A-propia-pendiente` | 0103@64 | =main | main exacto | `11000000` |
| 42 | `A-propia-denunciada` | 0103@64, 1303@123 | =main | main exacto | `11000100` |
| 43 | `A-anidada-denunciada-externa-compatible` | 0103@64, 1303@134, 1303@162 | =main | main exacto | `01000100` |
| 44 | `A-anidada-denunciada-externa-incompatible` | 0103@64, 1303@134, 1303@142 | =main | main exacto | `11000100` |
| 45 | `A-match-anidado-valido` | 0103@64, 1303@173 | =main | main exacto | `—` |
| 46 | `A-match-anidado-con-anidada-pendiente` | 0103@64 | =main | main exacto | `00000100` |
| 47 | `X-matchexpr-1727` | 1303@176, 1303@184, 1303@203 | =main | main exacto | `01100100` |
| 48 | `X-matchexpr-3516` | 0103@111, 1303@194, 1303@217, 1303@252 | =main | main exacto | `01000100` |
| 49 | `X-matchexpr-6257` | 0103@102, 0103@111, 1303@185, 1303@213 | =main | main exacto | `01000100` |
| 50 | `X-matchexpr-7266` | 0103@102, 0103@111, 1303@231 | =main | main exacto | `01000100` |
| 51 | `X-matchexpr-8614` | 0103@93, 0103@111, 1303@217 | =main | main exacto | `01000100` |
| 52 | `X-matchexpr-11187` | 0103@102, 1303@171, 1303@179 | =main | main exacto | `01100100` |
| 53 | `X-matchexpr-14160` | 0103@93, 0103@102, 0103@111, 1303@209 | =main | main exacto | `01000100` |
| 54 | `dif-c2-7698-anadido` | 0103@93, 0103@102, 0103@111, 1303@195 | =main | main exacto | `11000100` |
| 55 | `dif-c2-7888-quitado` | 0103@93, 0103@111, 1303@232 | =main | main exacto | `01000100` |
| 56 | `dif-c2-13377-quitado` | 1303@201, 1303@236 | =main | main exacto | `01000100` |
| 57 | `dif-s7021993-78-anadido` | 1303@219 | 1303@219, 1303@260, 0102@267 | declarada D6 | `01000100` |
| 58 | `dif-s7021993-238-quitado` | 1303@171, 1303@222 | if aislado: 1303@171, 1303@194 | declarada D18 | `01000100` |
| 59 | `dif-s7021993-561-quitado` | 0103@93, 0103@102, 0103@111, 1303@222, 1303@254 | 0103@102, 1303@202, 1303@231 | declarada D6 | `01000100` |
| 60 | `dif-s7021993-679-anadido` | 1303@196, 1303@204, 0102@239 | if aislado: 1303@196, 0102@239 | declarada D18 | `11000100` |
| 61 | `dif-s7021993-1253-quitado` | 1303@188, 1303@200, 1303@222 | =main | main exacto | `01100100` |
| 62 | `dif-s7021993-1569-anadido` | 0103@93, 0103@111 | 0103@111, 1303@201, 1303@232 | declarada D6 | `11000100` |
| 63 | `dif-s7021993-1937-anadido` | 0103@102 | =main | main exacto | `11000000` |
| 64 | `dif-s4417061-292-anadido` | 0103@111, 1303@192 | =main | main exacto | `11100000` |
| 65 | `dif-s4417061-996-quitado` | 1303@238, 1303@273 | 1303@238, 1303@251 | declarada D6 | `01000100` |
| 66 | `dif-s4417061-1096-quitado` | 0102@126, 1303@196, 1303@247 | if aislado: 0102@126, 1303@196, 1303@219 | declarada D18 | `01000100` |
| 67 | `dif-s4417061-1190-quitado` | 1303@208, 1303@220, 1303@243 | main exacto (D9; C5) | ambigua→main | `01000100` |
| 68 | `dif-s4417061-2805-quitado` | 1303@183, 0102@262, 1303@284 | 1303@183, 1303@222 | declarada D6 | `01000100` |
| 69 | `dif-s4417061-3243-anadido` | 0103@102, 0103@185 | 1303@185, 1303@223 | declarada D6 | `11000100` |
| 70 | `dif-s4417061-3282-quitado` | 1303@197, 1303@225 | if aislado: 1303@197, 1303@206 | declarada D18 | `01000100` |
| 71 | `dif-s4417061-3389-anadido` | 0103@93, 0103@102, 0103@111 | 0103@93, 0103@111, 1303@198, 1303@231 | declarada D6 | `11000100` |
| 72 | `dif-s4417061-3509-anadido` | 1303@226, 1303@233, 1303@261, 1303@279, 0102@312, 0102@320 | 1303@226, 1303@261, 0102@282, 1303@302, 0102@312, 0102@320 | declarada D6 | `11000100` |
| 73 | `dif-s4417061-3934-anadido` | 1303@175, 1303@184 | if aislado: 1303@175 | declarada D18 | `11000100` |
| 74 | `dif-s4417061-4002-anadido` | 0103@93, 0103@102 | =main | main exacto | `11000100` |
| 75 | `dif-s4417061-4363-quitado` | 1303@171, 1303@205, 0102@224 | if aislado: 1303@171, 1303@183, 0102@224 | declarada D18 | `01000100` |
| 76 | `dif-s9908255-130-quitado` | 1303@172, 1303@180, 1303@203 | =main | main exacto | `01000100` |
| 77 | `dif-s9908255-1143-quitado` | 0103@93, 1303@261, 0102@274 | =main | main exacto | `01000100` |
| 78 | `dif-s9908255-1377-anadido` | 1303@191, 1303@210, 1303@251, 1303@270 | 1303@191, 1303@210, 1303@251, 1303@312 | declarada D6 | `11000100` |
| 79 | `dif-s9908255-1876-quitado` | 0103@111, 1303@208, 1303@239 | 0103@111, 1303@208, 1303@217 | declarada D6 | `01000100` |
| 80 | `dif-s9908255-3958-anadido` | 0103@102 | if aislado: 1303@210, 0102@257 | declarada D18 | `01000100` |
| 81 | `dif-s9908255-4329-anadido` | 0103@102, 1303@195 | if aislado: 0103@102, 1303@195 | declarada D18 | `11000100` |
| 82 | `rmm3fuera-c2-10405` | 0103@93, 0103@102 | =main | main exacto | `11100000` |
| 83 | `rmm3fuera-c2-6523` | 0103@93, 0103@102, 0103@111 | =main | main exacto | `11100000` |
| 84 | `rmm3fuera-s4417061-2128` | 0103@93, 0103@102 | =main | main exacto | `11100100` |
| 85 | `rmm3fuera-s4417061-135` | 0103@93, 0103@102, 0103@111 | =main | main exacto | `11100100` |
| 86 | `rmm3fuera-s4417061-1107` | 0103@102, 0103@111, 1303@191 | =main | main exacto | `11000100` |
| 87 | `rmm3fuera-s7021993-1103` | 0103@93, 0103@102 | =main | main exacto | `11000100` |
| 88 | `rmm3fuera-s7021993-682` | 0103@93, 0103@102 | =main | main exacto | `11100000` |
| 89 | `rmm3fuera-s7021993-77` | 1303@188 | =main | main exacto | `00000001` |
| 90 | `rmm3fuera-c2-14100` | 1303@188 | =main | main exacto | `11000100` |
| 91 | `rmm3fuera-s7021993-1306` | 0103@111, 1303@207, 0102@249 | =main | main exacto | `11000100` |
| 92 | `rmm3fuera-s9908255-3083` | 1303@183 | =main | main exacto | `11100000` |
| 93 | `rmm3fuera-c2-3289` | 0103@93, 0103@102 | =main | main exacto | `11100000` |
| 94 | `rmm3fuera-s9908255-3098` | 0103@111, 1303@207 | =main | main exacto | `11000100` |
| 95 | `rmm3fuera-s4417061-93` | 0103@102 | =main | main exacto | `11100100` |
| 96 | `rmm3fuera-s7021993-3794` | 0102@209, 1303@218, 0102@251 | =main | main exacto | `11000100` |
| 97 | `rmm3fuera-c2-15426` | 0103@93, 1303@182 | =main | main exacto | `11000100` |
| 98 | `rmm3fuera-s9908255-2027` | 0103@93, 0103@102, 0103@111 | =main | main exacto | `11100000` |
| 99 | `rmm3fuera-s7021993-2840` | 1303@182, 1303@201, 0102@240 | =main | main exacto | `11100100` |
| 100 | `rmm3fuera-s7021993-41` | 1303@192 | =main | main exacto | `11100000` |
| 101 | `rmm3fuera-c2-7454` | 0103@93, 0103@102 | =main | main exacto | `11100000` |
| 102 | `rmm3fuera-s4417061-3751` | 1303@173 | 1303@173, 0102@216 | declarada D6 | `11000100` |
