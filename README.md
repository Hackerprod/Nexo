# Nexo

Un lenguaje de programación de propósito general que busca combinar ergonomía,
control de recursos y costes explícitos. Su identidad no depende de IA.

Está en [`compilador/`](compilador): ejecuta programas (`nexo run`), busca errores (`nexo check`), los prueba (`nexo test`) y crea ejecutables
(`nexo build`). El compilador está escrito en Nexo. La versión actual es la 0.10: [novedades](compilador/NOVEDADES.md).

- **Aprender:** [guía corta](compilador/GUIA.md) y [ejemplos](compilador/ejemplos).
- **Construirlo en Linux y macOS:** `sh compilador/construir.sh`. Solo hace falta un compilador de C, y tarda un par de minutos. Queda en `compilador/hecho/nexo`.
- **Construirlo en Windows:** `compilador\construir.cmd`, con las Build Tools de Visual Studio. Después, `compilador\instalar.cmd` lo instala.
- **Por dentro:** [arquitectura](compilador/ARQUITECTURA.md), y cómo se prueba.
- **Qué cumple hoy de lo que promete:** [contrato](compilador/CONTRATO.md).

## Diseño

- [Roadmap 0.2 original](docs/baseline/Nexo_ROADMAP_rev0.2.md) y sus [cambios](docs/baseline/Nexo_CAMBIOS_rev0.2.md). Se conservan byte por byte.
- [Acuerdos posteriores](docs/F0_ACUERDOS.md), aparte, para no hacer pasar cambios nuevos por contenido de la línea base.
- [Decisiones de diseño](docs/adr) y [propuestas](docs/proposals), entre ellas [el plan del compilador en Nexo](docs/proposals/autoalojamiento-plan.md) y lo que viene después.

[Cómo contribuir](CONTRIBUTING.md): contar un fallo, cambiar algo y proponer cambios del lenguaje.

Ninguna fase del roadmap está aprobada todavía: eso lo decide el propietario.

## Lo anterior

Hasta la 0.9 el compilador estaba en Rust, y en la raíz había además un prototipo, el de la fase F0. Los dos salieron de `main` con la 0.10. Que saliera
también el prototipo se decidió el 30 de diciembre de 2026 por delegación del propietario: el roadmap lo define como desechable. Siguen en la historia:
`git checkout 059be6b1` los da enteros y con sus pruebas. [HANDOFF.md](HANDOFF.md), [Pending.md](Pending.md), [RECOVERY.md](RECOVERY.md) y `docs/validation` son de ese prototipo, y
las órdenes de `cargo` y de `scripts/` que nombran solo existen ahí.
