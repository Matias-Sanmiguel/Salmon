# Integrar Salmon 1.0 RC1 en Rust

[Manual](user-manual.md) · [Especificación](language-spec-1.0.md) · [Arquitectura](architecture.md) · [Decisiones](decisions/README.md)

En un proyecto vecino al checkout de Salmon, agregá la dependencia local
a tu `Cargo.toml`. Ajustá la ruta relativa si usás otra estructura.

```toml
[dependencies]
salmon-lang = { path = "../Salmon/crates/salmon-lang" }
```

El paquete se llama `salmon-lang` y se importa como `salmon_lang`.
Este fragmento se ejecuta como prueba de documentación de la biblioteca.

```rust
use salmon_lang::{Symbol, accepts, parse, render_diagnostic};

let file = "door.salmon";
let source = r#"nfa door { initial:closed final:done closed:open=done }"#;
match parse(file, source) {
    Ok(machine) => {
        let word = [Symbol("open".into())];
        assert!(accepts(&machine, &word));
        assert!(!accepts(&machine, &[]));
        assert!(!accepts(&machine, &[Symbol("unknown".into())]));
    }
    Err(errors) => {
        for error in &errors {
            eprintln!("{}", render_diagnostic(file, source, error));
        }
        panic!("invalid example");
    }
}
```

## Contrato de la biblioteca

- `parse` recibe el nombre y el texto ya leído. Devuelve un `Automaton`
  validado o un vector de diagnósticos. Conservá el nombre y el texto original
  para presentar cada error.
- `accepts` recibe una secuencia de `Symbol`. Entregá un elemento por símbolo.
  La separación de palabras y las comillas son tareas de la CLI. El resultado
  es booleano y no contiene una traza.
- `Transition.input` vale `None` para epsilon. Un `Some(Symbol("eps".into()))`
  representa una entrada literal. Los destinos son identificadores de estado.
- `Span` usa posiciones en bytes UTF-8 desde cero. `render_diagnostic`
  muestra línea y columna desde uno. La columna cuenta valores escalares,
  por lo que una tabulación cuenta como uno.
- Los campos del modelo son públicos. Si construís o modificás una máquina
  a mano, te corresponde mantener sus invariantes. `validate` informa errores de estructura.
  `accepts` devuelve false si el modelo es inválido. Para distinguir ese caso
  usá `Session::new`, que devuelve un Result. Ver el [contrato](studio.md).

## Referencia local de esta versión

Desde la raíz de Salmon, generá la referencia de la misma revisión que usás.

```sh
cargo doc --locked --no-deps -p salmon-lang --open
cargo test --locked -p salmon-lang --doc
```

El índice queda en `target/doc/salmon_lang/index.html` con el destino
predeterminado de Cargo. Para distribuir una copia offline, conservá todo
el directorio `target/doc`, incluidos los recursos compartidos.
