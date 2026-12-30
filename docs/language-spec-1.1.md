# Especificación del lenguaje Salmon 1.1

[1.0](language-spec-1.0.md) · [Manual](user-manual.md) · [CLI](cli.md)

Salmon 1.1 extiende el DSL 1.0. Todo archivo válido de 1.0 sigue aceptándose
con el mismo significado. `parse` permanece restringido a `dfa`, `nfa` y
`enfa`. `parse_machine` acepta además las familias nuevas.

## Familias

| Palabra | Rol | Resultado de `run` |
| --- | --- | --- |
| `dfa` `nfa` `enfa` | Reconocedores 1.0 | `OK` / `NOT` / `Limit` |
| `mealy` | Transductor con salida en cada transición | secuencia de salida, `STUCK` o `Limit` |
| `moore` | Transductor con salida en cada estado | igual; la salida inicial se emite antes de leer |
| `npda` | Autómata con pila no determinista, incluye `eps` | `OK` / `NOT` / `Limit` |
| `dpda` | Autómata con pila determinista | igual; un solo hilo |
| `tm` | Turing determinista de una cinta bilateral | `OK` / `NOT` / `Limit` |
| `ntm` | Turing no determinista de una cinta | igual; acepta si alguna rama acepta |
| `mtm` | Turing determinista multicinta | igual; actualización atómica de cabezales |

Las palabras de familia nuevas no son reservadas en 1.0: un AFD puede seguir
usando un estado llamado `tm`. Dentro de un archivo 1.1 se reconocen solo al
comienzo de la declaración.

## Gramática añadida

Se conservan identificadores, cadenas, `eps`, comentarios y la ausencia de
escapes. `/` separa lectura y memoria o escritura y movimiento. Un entero
decimal solo aparece en `tapes`.

```text
mealy  := "mealy" id "{" (alphabet|output|initial|fila_mealy)* "}"
moore  := "moore" id "{" (alphabet|output|initial|salida_estado|fila)* "}"
npda   := "npda" id "{" (alphabet|stack|start|accept_pda|initial|final|fila_pda)* "}"
dpda   := igual que npda con "dpda"
tm     := "tm" id "{" (alphabet|tape|blank|initial|accept|reject|fila_tm)* "}"
ntm    := igual que tm con "ntm" y destinos múltiples
mtm    := "mtm" id "{" tapes (alphabet|tape|blank|initial|accept|reject|fila_mtm)* "}"

fila_mealy   := id ":" ( "[]" | trans_mealy ("," trans_mealy)* )
trans_mealy  := simbolo "=" id "/" simbolo
salida_estado:= id ":" simbolo
fila_pda     := id ":" ( "[]" | trans_pda ("," trans_pda)* )
trans_pda    := (simbolo|"eps") "/" simbolo "=" id "/" (simbolo | "[" lista "]")
fila_tm      := id ":" simbolo "=" simbolo "/" ("L"|"R"|"S") "/" destinos
fila_mtm     := id ":" lecturas "=" escrituras "/" movs "/" destinos
```

## Contratos

- Mealy y Moore son deterministas y pueden ser parciales. Una transición
  ausente produce `Stuck`, no un rechazo de lenguaje. Mealy no emite al
  inicio. Moore emite la salida del estado inicial incluso con palabra vacía
  y vuelve a emitir después de cada transición.
- En la pila, el primer símbolo de la lista de apilado queda arriba. `[]`
  solo desapila. `accept: final` exige estado final; `accept: empty` exige
  pila vacía. En ambos modos hay que consumir toda la entrada; se permiten
  movimientos epsilon después del último símbolo. Esos modos no son
  equivalentes en un DPDA.
- Un DPDA tiene a lo sumo una transición por estado, entrada y tope, y no
  puede mezclar `eps` con una lectura en el mismo estado y tope.
- La cinta es bilateral, dispersa y comienza con la palabra en la celda 0.
  El blanco no pertenece al alfabeto de entrada. Un estado de aceptación o
  rechazo detiene esa rama. Una transición ausente rechaza la rama. Un ciclo
  de configuración o un presupuesto agotado produce `Limit`, no `NOT`.
- En `ntm`, cada rama tiene su propia cinta. La exploración es BFS acotada
  por pasos de rama y trabajo global. Solo se rechaza si todas las ramas
  terminan sin aceptar y ninguna quedó truncada.
- `mtm` declara `tapes` entre 1 y 8. Cada transición lee, escribe y mueve
  exactamente esa cantidad de cabezales. El caso de una cinta no usa `mtm`.

## Límites y JSON

Siguen vigentes los topes de 64 KiB, 4096 pasos y 500000 unidades de trabajo.
La pila y el desplazamiento de cabezal se cortan en 4096. El JSON de modelos
finitos permanece en la versión 1. Las familias nuevas usan versión 2 con
campo `family`. Las sesiones de Studio siguen en versión 1 porque guardan la
fuente.

## Ejemplos

[mealy](../examples/mealy.salmon), [moore](../examples/moore.salmon),
[npda](../examples/npda.salmon), [dpda](../examples/dpda.salmon),
[tm](../examples/tm.salmon), [ntm](../examples/ntm.salmon),
[mtm](../examples/mtm.salmon), [ciclo epsilon](../examples/npda-cycle.salmon).
