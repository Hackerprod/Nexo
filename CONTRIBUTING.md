# Contribuir a Nexo

Vale cualquier ayuda: un fallo contado con un programa corto, una prueba, un arreglo o una propuesta. Todo pasa las mismas pruebas y la misma revisión, venga
de quien venga.

## Contar un fallo

Abre un issue con el programa más corto que lo enseña, la orden, lo que sale, lo que esperabas y lo que dice `nexo version --verbose`. Que un programa correcto
se rechace, que uno incorrecto se acepte, o que `nexo run` y el ejecutable no hagan lo mismo, son fallos.

Si con él se puede hacer daño a quien use Nexo, no pongas los detalles: pide en el issue por dónde mandarlos.

## Cambiar algo

1. Constrúyelo: `sh compilador/construir.sh`, o `compilador\construir.cmd` en Windows. Solo hace falta un compilador de C.
2. Lee [`compilador/ARQUITECTURA.md`](compilador/ARQUITECTURA.md), que dice qué hay en cada archivo.
3. Cambia el código y dale forma: `hecho/nexo fmt`, desde `compilador/`.
4. Añade una prueba que falle sin tu cambio. Lo que cambie una regla del lenguaje lleva en `compilador/contrato/` un programa que se acepta y otro que se rechaza, y
   su fila en `compilador/CONTRATO.md`. Un error nuevo, su explicación en `compilador/ERRORES.md`.
5. Pásalas todas, desde `compilador/`:

   ```
   hecho/nexo test pruebas/pruebas.n --timeout 900 --memory 8000 --net
   NEXO_INTERNO=1 hecho/nexo test nexo/main.n --timeout 900 --memory 8000
   ```

6. Si lo nota quien usa Nexo, va en `compilador/NOVEDADES.md`, y lo que cambie en la guía, en `compilador/GUIA.md`.

A `main` solo llega lo que pasa todo en Linux x86-64, Linux ARM, Windows y macOS. No se borra ni se reescribe su historia.

## Proponer un cambio del lenguaje

Lo que cambia qué programas valen o qué hacen se escribe antes de hacerlo: un archivo en [`docs/proposals/`](docs/proposals) con el problema, programas que hoy no
se pueden escribir, cómo quedarían, otras salidas que se han mirado, qué programas dejarían de valer y cómo se probaría. Se discute en abierto, en un issue o en
la petición de cambios que lo trae.

Lo decidido queda en [`docs/adr/`](docs/adr) o en «Decisiones» de `compilador/CONTRATO.md`, con su motivo, su fecha y quién lo decidió. Una decisión se cambia con
otra, no borrando la primera. Lo que Nexo promete está en el [roadmap](docs/baseline/Nexo_ROADMAP_rev0.2.md) y en [los acuerdos posteriores](docs/F0_ACUERDOS.md).

## Quién decide

El propietario del proyecto: aprueba los cambios del lenguaje y las fases del roadmap, y resuelve los desacuerdos.

**Pendiente del propietario:** el roadmap (D06, §4) pide una persona responsable de cada área: núcleo y tipos, runtime y memoria, herramientas, biblioteca, y
validación y plataformas. No están nombradas.

## Licencia

Nexo tiene la [licencia Apache 2.0](LICENSE). Lo que aportes se publica con ella, y tiene que ser tuyo o poder publicarse así.
