# Arquitectura actual

[Manual](user-manual.md) · [CLI](cli.md) · [API Rust](api.md) · [Decisiones](decisions/README.md)

Salmon es un workspace Rust con dos crates:

| Crate | Responsabilidad | Punto de entrada |
| --- | --- | --- |
| `salmon-lang` | Analizar, validar y simular autómatas finitos | `crates/salmon-lang/src/lib.rs` |
| `salmon-cli` | Leer archivos, interpretar palabras y presentar resultados | `crates/salmon-cli/src/main.rs` |

## Flujo de un archivo

`salmon_lang::parse(source_name, source)` pasa el texto por `lexer::lex`,
`parser::parse_tokens` y `semantic::analyze`. `parse_machine` reutiliza el
mismo frente y despacha Mealy, Moore, pila y Turing en `family.rs`, con
simulación en `machine_sim.rs`. El lexer produce tokens con spans
de bytes UTF-8; el parser crea un AST privado; el análisis semántico valida
declaraciones y reglas de la familia y produce `model::Automaton`. Si hay
errores léxicos o sintácticos no se ejecuta la semántica. Los diagnósticos
guardan código, mensaje, severidad y span; `render_diagnostic` calcula línea
y columna para presentar el error.

`salmon_lang::accepts(&Automaton, &[Symbol])` ejecuta el simulador y devuelve
si la palabra es aceptada. `salmon-cli` usa `load_automaton` para leer y
analizar el archivo; `input::parse_input` convierte el argumento o la línea
interactiva en símbolos antes de llamar a `accepts`. En modo individual, la CLI separa stdout para
`OK`/`NOT` y stderr para errores. En modo interactivo, la notación inválida se informa por stdout.

El núcleo expone `validate`, `Session`, `operations`, `emit`, `report` y
las conversiones JSON. El [adaptador del navegador](decisions/0001-studio.md)
y la CLI comparten el tokenizador y el motor incremental. El contrato y
los índices se describen en la [guía de Studio](studio.md).

## Dónde extender

- Una nueva sintaxis o familia afecta a `lexer.rs`, `parser.rs`, `ast.rs`,
  `semantic.rs` y `model.rs`. Su ejecución se añade a `simulation.rs`; agregue
  casos en `tests/language.rs`, `tests/specification.rs` y, cuando corresponda,
  en `tests/simulation_reference.rs`.
- Una transformación matemática futura debe operar sobre `Automaton` y vivir
  en un módulo propio de `salmon-lang`; expóngala desde `lib.rs` con pruebas de
  equivalencia antes de añadir un comando de CLI. La API pública no debe
  depender de la sintaxis fuente.
- Un nuevo comando de CLI vive en `salmon-cli/src/main.rs`; la notación de
  palabras permanece en `input.rs`. Compruebe códigos de salida y comportamiento
  de pipes en `crates/salmon-cli/tests/`.
