# 0001 · Un archivo HTML con motor Rust

Propuesta implementada en RC1 para los issues 19 y 20.

La interfaz usa controles HTML, un SVG con alternativa textual y el mismo
motor Rust compilado a WebAssembly. Cada edición invalida la revisión,
termina el trabajador anterior y crea uno tras 130 ms. Solo se acepta la
respuesta de la revisión vigente. El trabajador usa el contrato de
[traza v1](../studio.md). La pausa y el retroceso operan sobre el historial
acotado. Cancelar descarta el cálculo y permite reiniciar.

Una aplicación nativa facilitaría asociación de archivos y guardado directo,
pero requiere empaquetar y probar tres instaladores. Un proceso Rust local
evitaría WebAssembly a cambio de gestionar un servicio y su ciclo de vida.
El HTML autónomo funciona sin servidor, a costa de depender del navegador
para descargas y persistencia. No ejecuta código de la fuente. Las etiquetas
se insertan como texto. La primera versión edita código y simula autómatas
finitos. Quedan fuera la edición gráfica y las familias con pila o cinta.
