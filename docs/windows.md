# Texto y consola en Windows

La CLI acepta archivos UTF-8 con o sin BOM. El Bloc de notas
«UTF-8 con BOM» y `Out-File -Encoding utf8` de PowerShell 5.1 escriben
ese BOM; Salmon lo ignora.

PowerShell 5.1 redirige `>` como UTF-16 LE con BOM. Ese archivo no es
UTF-8. Salmon termina con código 2 y pide guardarlo como UTF-8.

En una sesión interactiva:

- Un BOM UTF-8 al inicio del pipe se ignora, también si llega duplicado.
- Un pipe UTF-16 LE o BE con BOM se decodifica.
- Una línea que no es UTF-8 (cmd con página 850, por ejemplo) imprime
  `ERROR: input must be valid UTF-8` y la sesión continúa.

El [PR 62](https://github.com/Matias-Sanmiguel/Salmon/pull/62) describía
estos casos sobre una CLI anterior. El comportamiento vigente está en
esta guía y en las pruebas de `crates/salmon-cli`. Esa rama no se fusiona
sin rebase: aplicada sobre 1.0 revertiría comandos y el código 3.
