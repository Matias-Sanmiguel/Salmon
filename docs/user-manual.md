# Aprender Salmon 1.0

[Inicio](../README.md) · [Terminal](cli.md) · [Gramática 1.0](language-spec-1.0.md) · [Gramática 1.1](language-spec-1.1.md) · [API Rust](api.md) · [Arquitectura](architecture.md)
[Abrir la guía visual de Studio](studio.md)


Un autómata lee una palabra de izquierda a derecha. Después de consumirla
por completo, acepta si al menos uno de sus estados activos es final.
Vamos a construir uno que reconozca una cantidad par de unos, provocar un
error y después explorar qué cambia cuando hay más de un camino posible.

## 1. Prepará el entorno

Necesitás [Rust y Cargo](https://rustup.rs/) 1.88 o posteriores y las
[herramientas de tu sistema](../README.md#install-the-command).
Desde la raíz del repositorio, compilá e instalá la CLI para tu usuario.

```sh
cargo build --workspace --locked
cargo install --locked --path crates/salmon-cli
salmon check examples/dfa.salmon
```

Si la última línea no imprime nada y termina con código 0, ya estás listo.
Si preferís no instalar, reemplazá `salmon` por `cargo run -q -p salmon-cli --`
en los comandos de esta guía. El archivo debe ser texto UTF-8; un BOM
inicial se ignora. No uses UTF-16.
La extensión `.salmon` ayuda a identificarlo, pero es opcional.

## 2. Seguí una palabra a mano

Abrí [dfa.salmon](../examples/dfa.salmon). Las comillas convierten los dígitos
en símbolos. El nombre de cada estado describe lo que recuerda la máquina.

```salmon
dfa even_ones {
    alphabet: "0", "1"
    initial: even
    final: even
    even: "0"=even, "1"=odd
    odd: "0"=odd, "1"=even
}
```

Antes de ejecutar `salmon run examples/dfa.salmon 101`, seguí las filas.

| Prefijo leído | Estado | ¿Aceptaría si terminara acá? |
| --- | --- | --- |
| vacío | even | Sí, cero es par |
| 1 | odd | No |
| 10 | odd | No |
| 101 | even | Sí |

El comando imprime `OK`. Probá quitar el último uno. El cero conserva la
paridad y el resultado para `10` es `NOT`. Esta tabla explica el recorrido
a mano. La CLI solo imprime el resultado.

## 3. Corregí un AFD incompleto

Un AFD necesita exactamente un destino para **cada** par de estado y símbolo.
Investigá el [caso incompleto](spec-cases/dfa-incomplete.salmon) sin modificarlo.

```sh
salmon check docs/spec-cases/dfa-incomplete.salmon
```

```text
dfa-incomplete.salmon:3:12: error[SEM006]: missing dfa transition from `q1` on `a`
```

La posición señala la primera mención de `q1`. El estado existe aunque no
tenga fila. En una copia del archivo, agregá `q1: a=q1` antes del cierre.
Ahora acepta una o más letras `a`. Si en cambio querías aceptar **solo una**,
usá un AFND con la única transición original o agregá un sumidero al AFD.

## 4. Explorá varios caminos

El [AFND de ejemplo](../examples/nfa.salmon) reconoce palabras sobre
`a` y `b` que contienen `ab`. La transición `a=[searching, saw_a]` permite
seguir buscando mientras otra rama intenta completar la coincidencia.

| Prefijo | Estados activos |
| --- | --- |
| vacío | searching |
| b | searching |
| ba | searching, saw_a |
| bab | searching, found |
| baba | searching, saw_a, found |

`salmon run examples/nfa.salmon baba` devuelve `OK` porque `found` sigue
activo. En `aaa`, ninguna rama llega a `found`. Una transición ausente
elimina esa posibilidad, pero las demás ramas pueden continuar.

## 5. Separá epsilon del texto «eps»

Un AFND-ε también sigue transiciones sin leer símbolos. Antes de leer y
después de cada paso, el simulador reúne todos los estados alcanzables por
esas transiciones. Visita cada estado una sola vez por cierre, incluso en ciclos.

En [epsilon.salmon](../examples/epsilon.salmon), `eps` deja llegar a
`done` sin consumir entrada. En cambio, `"eps"` consume un símbolo de tres
letras. La vuelta a `start` crea un ciclo.

```salmon
enfa shortcut {
    initial: start
    final: done
    start: eps=done, "eps"=done
    done: eps=start
}
```

Probá en modo interactivo. La primera respuesta corresponde a una línea vacía.

```text
$ salmon run examples/epsilon.salmon
Salmon — shortcut
>
OK
> eps
OK
> e p s
NOT
> :quit
```

En [enfa.salmon](../examples/enfa.salmon) el primer salto llega a
`reading`, que todavía no es final. Por eso la palabra vacía se rechaza y
`a` se acepta.

## Familias 1.1

Además de AFD, AFND y AFND-ε, esta rama lee `mealy`, `moore`, `npda`,
`dpda`, `tm`, `ntm` y `mtm`. Los transductores imprimen la salida en lugar
de `OK`. Probá `salmon run examples/mealy.salmon 01` y
`salmon run examples/npda.salmon aabb`. El contrato está en la
[especificación 1.1](language-spec-1.1.md).

## Para seguir

- [Entradas, resultados y errores](cli.md) explica cómo escribir símbolos con espacios.
- [Texto y consola en Windows](windows.md) y [distribución en macOS](macos.md) cubren BOM, UTF-16, pipes y cuarentena.
- [Especificación del DSL](language-spec-1.0.md) reúne las reglas y los casos de prueba.
- [API de Rust](api.md) muestra cómo integrar el simulador.
- [Diagrama de clases](diagrams/class-diagram.drawio) y [arquitectura](diagrams/architecture.drawio) se abren con diagrams.net.
- [Guía de contribución](../CONTRIBUTING.md) explica cómo validar un cambio.
