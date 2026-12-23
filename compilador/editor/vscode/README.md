# Nexo para VS Code

Colorea los archivos `.n` y, con `nexo lsp`:

- marca los errores mientras escribes, los mismos que da `nexo check`;
- explica cada nombre al pasar el ratón: su tipo, su contrato y lo que hace;
- va a la definición (F12), también a la de la biblioteca;
- completa nombres, campos y métodos (Ctrl+Espacio);
- da la forma oficial al archivo (Mayús+Alt+F).

Necesita `nexo` 0.3 o posterior en el PATH, o su ruta en el ajuste `nexo.ruta`.

Las conversaciones con el servidor que fallan se ven en «Ver › Salida › Nexo». Para empezar de nuevo:
Ctrl+Mayús+P, «Nexo: Reiniciar la ayuda del editor».
