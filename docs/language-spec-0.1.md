# Especificación del lenguaje Salmon 0.1

[Manual](user-manual.md) · [CLI](cli.md) · [API Rust](api.md)

Versión histórica para `salmon-lang` 0.1.x. Este documento describe el DSL que
aceptaba `parse` en la serie 0.1. El [diseño inicial](superpowers/specs/2026-09-02-salmon-language-design.md)
es histórico; ante discrepancias, prevalecen esta especificación y los casos
ejecutables de `crates/salmon-lang/tests/specification.rs`.

## Archivo y gramática

El archivo debe ser texto UTF-8 y contener exactamente un autómata. Los espacios,
tabulaciones y saltos de línea separan tokens; no hay puntos y coma. `//` inicia
un comentario hasta el fin de la línea. La extensión `.salmon` es convencional.

```text
archivo        := automata EOF
automata       := tipo identificador "{" elemento* "}"
tipo           := "dfa" | "nfa" | "enfa"
elemento       := alfabeto | inicial | finales | fila
alfabeto       := "alphabet" ":" simbolo ("," simbolo)*
inicial        := "initial" ":" identificador
finales        := "final" ":" identificador ("," identificador)*
fila           := identificador ":" transicion ("," transicion)*
transicion     := entrada "=" destinos
entrada        := simbolo | "eps"
destinos       := identificador | "[" identificador ("," identificador)* "]"
simbolo        := identificador | cadena
identificador  := ("_" | letra Unicode) ("_" | letra Unicode | número Unicode)*
cadena         := '"' (cualquier carácter salvo '"', CR o LF)* '"'
```

Las palabras `dfa`, `nfa`, `enfa`, `alphabet`, `initial`, `final` y `eps` son
reservadas y distinguen mayúsculas de minúsculas. Los números al comienzo de un
identificador no se admiten: use `"0"` como símbolo y `q0` como estado. Las
cadenas solo se usan como símbolos; `"eps"` es un símbolo ordinario. Dentro de
una cadena la barra invertida es literal; **no hay secuencias de escape**. Una
comilla doble o salto de línea no puede formar parte de una cadena.

## Modelo y validación

- `initial` y `final` son obligatorios y aparecen exactamente una vez.
  `final` contiene al menos un estado.
- `alphabet` es opcional y aparece **como máximo una vez**. Sus símbolos no se
  repiten. Si falta, el alfabeto se infiere de las transiciones en orden de
  aparición, sin `eps`. Si aparece, toda transición con símbolo debe pertenecer
  a él. `eps` sin comillas no puede figurar en `alphabet`.
- Los estados se incorporan al mencionarse como inicial, final, origen o
  destino. No existe una fila sin transiciones. El mismo origen puede tener
  varias filas, pero una pareja origen y entrada no puede repetirse. La lista
  de destinos debe ser no vacía y no puede repetir un estado.
- `dfa` exige un solo destino por transición y una transición para cada pareja
  estado y símbolo, incluidos estados que solo aparecen como destino. `dfa` y
  `nfa` prohíben `eps`; `enfa` permite transiciones epsilon. `nfa` y `enfa`
  permiten omitir transiciones y usar varios destinos.
- Los errores de léxico y sintaxis usan `SYN001` o `SYN002`; los semánticos
  usan `SEM001` (declaración obligatoria), `SEM002` (duplicado), `SEM003`
  (símbolo fuera del alfabeto), `SEM004` (epsilon incompatible), `SEM005`
  (AFD no determinista) y `SEM006` (AFD incompleto). Si hay errores sintácticos,
  no se ejecuta el análisis semántico.

## Casos comprobables

Los ejemplos válidos [AFD](../examples/dfa.salmon),
[AFND](../examples/nfa.salmon) y [AFND-ε](../examples/enfa.salmon) se conservan
como archivos ejecutables. Estos casos adicionales fijan reglas que suelen
causar confusión:

| Regla | Caso válido | Caso inválido y diagnóstico esperado |
| --- | --- | --- |
| Una declaración de alfabeto | `examples/nfa.salmon` (alfabeto inferido) | `docs/spec-cases/duplicate-alphabet.salmon` → `SEM002` |
| Símbolos del alfabeto | `docs/spec-cases/quoted-symbol.salmon` | `docs/spec-cases/unknown-symbol.salmon` → `SEM003` |
| Estados y palabras reservadas | `docs/spec-cases/unicode.salmon` | `docs/spec-cases/quoted-state.salmon` → `SYN001` |
| Cadenas sin escapes | `docs/spec-cases/literal-backslash.salmon` | `docs/spec-cases/unclosed-string.salmon` → `SYN002` |
| Epsilon por familia | `examples/enfa.salmon` | `docs/spec-cases/dfa-epsilon.salmon` → `SEM004` |
| AFD determinista y completo | `examples/dfa.salmon` | `docs/spec-cases/dfa-multiple.salmon` → `SEM005`; `docs/spec-cases/dfa-incomplete.salmon` → `SEM006` |
| Declaraciones obligatorias y no duplicadas | `examples/nfa.salmon` | `docs/spec-cases/missing-final.salmon` → `SEM001`; `docs/spec-cases/duplicate-transition.salmon` → `SEM002` |

Ejecute `cargo test -p salmon-lang --test specification` para comprobar todos
los archivos de la tabla. `cargo run -p salmon-cli -- check <archivo>` permite
inspeccionar un diagnóstico individual.

## Compatibilidad y migración

La versión del DSL es **0.1** y se publica junto a `salmon-lang` 0.1.x. Los
arreglos de diagnóstico que no cambian qué archivos se aceptan pueden entrar
en una versión de parche. Un cambio que altere sintaxis, aceptación o
significado de archivos existentes requiere documentar los casos afectados,
una guía de migración y actualizar esta especificación y sus casos ejecutables
en el mismo PR. Antes de 1.0, ese cambio puede salir en una versión menor,
indicada explícitamente como incompatible en el changelog de la release.
No se promete que un parser futuro acepte todo archivo 0.1 sin migración.
Los archivos `.salmon` 0.1 no incluyen un encabezado de versión: para
migrarlos, identifique la versión del CLI que los procesó y vuelva a ejecutar
`salmon check` con la versión nueva antes de usarlos. Conserve una copia de los
archivos originales y documente cualquier edición necesaria. Versionar la API
Rust o formatos persistidos queda fuera de este contrato del DSL.
