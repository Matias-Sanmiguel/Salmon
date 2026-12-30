# 0002 · Familias 1.1 con modelos separados

- Estado: aceptada
- Fecha: 2026-12-30
- Issue: #29

## Contexto

Mealy, Moore, pila y Turing no caben en el `Automaton` 1.0 sin perder
configuración, salida o cinta.

## Decisión

Cada familia tiene un modelo tipado. `parse` sigue devolviendo autómatas
finitos. `parse_machine` construye un `Machine`. La exploración no
determinista es BFS acotada. Un corte de presupuesto es `Limit`.

## Alternativas

Extender el enum 1.0 habría mezclado aceptación y transducción. Unificar
todas las máquinas de Turing en una sola palabra habría ocultado el
determinismo pedido por los issues 34 a 36.

## Consecuencias y migración

Los archivos 1.0 no cambian. El JSON finito sigue en versión 1. Las sesiones
de Studio siguen guardando fuente. Las operaciones `complete`, `no-eps`,
`determinize` y `minimize` siguen exigiendo un autómata finito.
