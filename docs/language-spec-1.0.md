# Especificación del lenguaje Salmon 1.0

[Manual](user-manual.md) · [CLI](cli.md) · [API Rust](api.md)

Estado: vigente para `salmon-lang` 1.0.0-rc.1. Este documento describe el DSL que
acepta `parse` hoy. El [diseño inicial](superpowers/specs/2026-09-02-salmon-language-design.md)
es histórico; ante discrepancias, prevalecen esta especificación y los casos
ejecutables de `crates/salmon-lang/tests/specification.rs`.

## Archivo y gramática

El archivo debe ser texto UTF-8 y contener exactamente un autómata. Un BOM
UTF-8 inicial se ignora. Los espacios,
tabulaciones y saltos de línea separan tokens; no hay puntos y coma. `//` inicia
un comentario hasta el fin de la línea. La extensión `.salmon` es convencional.

```text
archivo        := automata EOF
automata       := tipo identificador "{" elemento* "}"
tipo           := "dfa" | "nfa" | "enfa"
elemento       := alfabeto | inicial | finales | fila
alfabeto       := "alphabet" ":" (vacio | simbolo ("," simbolo)*)
inicial        := "initial" ":" identificador
finales        := "final" ":" (vacio | identificador ("," identificador)*)
fila           := identificador ":" (vacio | transicion ("," transicion)*)
vacio          := "[" "]"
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
  `final: []` representa el lenguaje vacío.
- `alphabet` es opcional y aparece **como máximo una vez**. Sus símbolos no se
  repiten. Si falta, el alfabeto se infiere de las transiciones en orden de
  aparición, sin `eps`. Si aparece, toda transición con símbolo debe pertenecer
  a él. `eps` sin comillas no puede figurar en `alphabet`.
- Los estados se incorporan al mencionarse como inicial, final, origen o
  destino. Una fila `q: []` declara el estado sin agregar aristas. El mismo origen puede tener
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

## Migración de 0.1

El significado de las declaraciones existentes se conserva. El archivo
[empty.salmon](../examples/empty.salmon) muestra las tres extensiones.
Un alfabeto vacío explícito impide usar símbolos ordinarios. Un AFD con
alfabeto vacío es completo sin aristas. Una lista de destinos vacía tras
`=` sigue siendo inválida. Ver las pruebas de `tests/v1.rs` en salmon-lang.

No hay encabezado de versión. Conservá el original y corré `salmon check`
antes de migrar. Revisá los [límites de recursos](studio.md). Cambiar la
interpretación de un archivo válido requiere un nuevo major del DSL, una
guía de migración y pruebas comparativas. Los formatos JSON se versionan
por separado.
