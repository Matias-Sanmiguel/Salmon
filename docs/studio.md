# Salmon Studio · 1.0

[Inicio](../README.md) · [Tutorial](user-manual.md) · [CLI](cli.md) · [Rust](api.md) · [DSL](language-spec-1.0.md)

## Un recorrido de un minuto

1. Abrí `Salmon.html` en un navegador moderno con JavaScript y WebAssembly. No necesita servidor ni conexión. Arranca con el AFD de paridad y la palabra `101`.
2. Tocá **Paso**. El primer 1 activa *odd*. **Anterior** vuelve a *even*. **Reproducir** recorre la palabra a la velocidad elegida y **Resultado** salta al final. **Reiniciar** vuelve al comienzo.
3. Quitá el último 1. La edición descarta la ejecución anterior. Ahora el resultado es rechazo. Borrá toda la entrada para probar la palabra vacía.
4. Elegí el ejemplo *epsilon*. Los saltos ε se agrupan antes del primer símbolo y después de cada paso. El contador muestra aristas recorridas, incluidos los ciclos. Escribí `eps` para consumir un símbolo literal.
5. Probá un ejemplo `mealy`, `npda` o `tm`. Debajo de la palabra aparecen la
salida, la pila, las cintas, los cabezales, el número de ramas y, al aceptar
una búsqueda, el testigo de estados. Un `Limit` o **Cancelar** siguen siendo
inconclusos. Hacé clic en un estado o etiqueta para seleccionar su código. Tab recorre también los nodos y aristas del grafo; Enter o Espacio los activa. La lista bajo el grafo sigue disponible. Una ubicación de diagnóstico abre la selección correspondiente. Al abrir un archivo o un ejemplo, **Máx. pasos** vuelve a 4096. Para inspeccionar un diagrama grande usá el zoom y desplazá el panel.

## Archivos y recuperación

**Abrir** admite una fuente UTF-8 o un JSON de sesión de Studio. **Guardar como** descarga una copia del texto. El navegador decide la carpeta y puede pedir confirmación. Antes de cerrar, comprobá que terminó la descarga. Studio no puede verificar la escritura física ni sobrescribe el original directamente.

**Sesión** descarga un objeto con `version: 1`, nombre, fuente, palabra, zoom y límite. La disposición es automática. Al abrir, el recorrido vuelve al comienzo. Los cambios se intentan guardar también en localStorage para **Recuperar** al volver a abrir la misma ruta. Algunos navegadores restringen este almacenamiento en archivos locales. Evitá equipos compartidos para fuentes privadas.

**Exportar** guarda el paso visible en SVG o PNG. Elegí fondo y escala bajo el grafo. La imagen se limita a 4096 píxeles por lado. JSON y TXT exportan el recorrido calculado completo, aunque esté pausado. Un JSON de traza es distinto de un JSON de sesión o modelo. Con más de 80 estados o 240 enlaces se muestra una lista de hasta 500 estados y 500 transiciones. Para diagramas densos o etiquetas extensas puede haber cruces.

## Comandos nuevos

Desde la raíz del checkout, con `salmon` instalado, probá

```sh
salmon --version
salmon trace examples/dfa.salmon 101 --steps 3
salmon fmt examples/empty.salmon
salmon export examples/nfa.salmon > machine.json
salmon import machine.json
salmon complete examples/dfa.salmon
salmon no-eps examples/epsilon.salmon
salmon determinize examples/nfa.salmon
salmon minimize examples/dfa.salmon
```

Usá rutas de salida nuevas. `fmt` imprime el modelo canónico, elimina comentarios y agrega filas vacías para conservar el orden de estados. No modifica el archivo. La emisión rechaza nombres o símbolos imposibles de escribir en el DSL y aristas sin destinos. En la API matemática un AFND puede tener una arista con conjunto de destinos vacío, equivalente a una rama sin continuación.

- **complete** acepta una tabla determinista parcial declarada como `nfa` o un AFD total. Solo agrega un sumidero si hace falta. Declarar `dfa` mantiene el chequeo estricto.
- **no-eps** usa la clausura antes y después de consumir cada símbolo y recalcula finales.
- **determinize** recorre subconjuntos alcanzables, incluido el vacío si corresponde.
- **minimize** requiere AFD total. Descarta estados inaccesibles y refina las clases hasta que se estabilizan. En Rust, `Transformation.origins` conserva los grupos originales.

## Contratos y límites

`export` imprime un documento con `version` numérica 1 y `model`. El modelo contiene `name`, `kind` (Dfa, Nfa o Enfa), `states`, `alphabet`, `initial`, `finals` y `transitions`. Cada transición tiene `from`, `input` y `to`. Los nombres identifican estados. Un input null significa epsilon y la cadena "eps" es literal. `import` rechaza versiones desconocidas, referencias inválidas y modelos inconsistentes.

`trace` y la función Rust `report` devuelven versión 1, modelo, palabra tokenizada, spans, frames y outcome. Los índices de estado y transición son de base cero y estables dentro de una revisión. Un span es un intervalo de bytes UTF-8 con fin excluido. Cada frame indica cuántos símbolos se consumieron, estados activos, aristas de consumo y de clausura. Un error de fuente devuelve `errors` con código, severidad, mensaje y span. Una palabra mal escrita incluye `message`. Errores de E/S van a stderr. Las salidas son texto plano sin color.

`Session::new` valida el modelo. `current`, `step`, `reset` y `cancel` permiten controlar la ejecución sin retener el historial. Las decisiones Accepted y Rejected corresponden a códigos 0 y 1. Error da 2. Limit da 3 en simulación individual. Cancelled y Limit dejan la aceptación indeterminada. En la terminal interactiva cada palabra imprime su resultado y la sesión continúa.

- Fuente y palabra hasta 65.536 bytes cada una. Importación de modelos hasta 512 KiB. Las filas con transiciones admiten nombres de origen de hasta 256 bytes. Las claves de AFD admiten hasta 4096 bytes.
- En Studio y CLI hay hasta 4096 pasos y 500.000 unidades de trabajo, con costo de una unidad por arista inspeccionada más sus destinos. Rust permite definir otros presupuestos. La traza conserva el estado inicial y los pasos hasta terminar o alcanzar el límite.
- Las operaciones admiten hasta 128 estados, 32 símbolos y etiquetas de hasta 256 bytes. Determinización genera hasta 128 subconjuntos. Eliminación de epsilon admite hasta 32.768 destinos. El resultado formateado también debe caber en una fuente.
