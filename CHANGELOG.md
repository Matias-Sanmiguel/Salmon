# Cambios

## 1.1.0 · Familias locales, sin publicar

- Mealy, Moore, NPDA, DPDA, Turing de una cinta, NTM y MTM.
- Transducción separada de aceptación. `Limit` distinto de rechazo.
- CLI y Studio muestran salida, pila, cintas, cabezales, ramas y el testigo de aceptación.
- Los archivos, sesiones y JSON 1.0 de autómatas finitos se conservan.

## 1.0.0 · Primera versión estable local

- La sesión interactiva ignora BOM, recupera líneas que no son UTF-8 y acepta pipes UTF-16 con BOM.
- Los archivos UTF-16 se rechazan con un mensaje que pide guardarlos como UTF-8.
- Una palabra interactiva mayor a 64 KiB imprime `Limit` y la sesión continúa.
- Studio pone el editor y el grafo al frente, deja **Paso** como acción principal, incluye el grafo en el orden de tabulación y restablece **Máx. pasos** al abrir un archivo o ejemplo.
- Documentación alineada sobre BOM, código 3, CI ya corrida y límites de verificación nativa.

## 1.0.0-rc.1 · Candidata local

- Studio offline, pasos, cancelación, exportación y recuperación de sesiones.
- CLI con ayuda, versión, traza, formato, importación, exportación y cuatro operaciones.
- Validación de modelos públicos y contratos de intercambio v1.
- `final: []`, `alphabet: []` y filas vacías. [Migración desde 0.1](docs/language-spec-1.0.md).
- SEM002 distingue epsilon del texto literal. SYN002 reconoce una lista truncada antes del primer destino.
- Los scripts deben contemplar el estado 3 por límites y verificar el tamaño de archivos y entradas. [Presupuestos](docs/studio.md).
