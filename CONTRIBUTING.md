# Contribuir a Salmon

Salmon recibe correcciones del lenguaje, simulación, CLI, pruebas y
documentación. El [manual](docs/user-manual.md) explica el uso; la
[especificación 1.0](docs/language-spec-1.0.md) define el DSL vigente y la
[arquitectura](docs/architecture.md) orienta cambios internos.

## Preparar el entorno

Instale Rust y Cargo con `rustup`, con Rust **1.88.0 o posterior**. Desde un
checkout limpio de este repositorio ejecute:

```bash
cargo build --workspace --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps --locked
cargo run -p salmon-cli -- check examples/dfa.salmon
```

CI repite formato, Clippy, pruebas y documentación con Rust 1.88.0 en Linux, macOS y
Windows. `cargo fmt --all` aplica formato antes de volver a comprobarlo. No
agregue dependencias sin explicar su necesidad y actualizar `Cargo.lock`.

## Proponer cambios

Abra un issue con el problema, un archivo `.salmon` mínimo, comando exacto,
versión (`cargo --version` y `rustc --version` o tag de Salmon), sistema,
resultado esperado y observado. Para un fallo de CLI incluya stdout, stderr y
código de salida. Quite datos privados del ejemplo. Si afecta a la API Rust,
muestre el fragmento mínimo que llama a `salmon-lang`.

Trabaje en una rama corta desde `main` y abra un PR vinculado al issue. El PR
debe explicar el comportamiento anterior y el nuevo, mostrar cómo se verificó,
indicar si cambia compatibilidad del DSL o API y actualizar manual y ejemplos
cuando corresponda. Un revisor debe comprobar el contrato observable, las
pruebas y la documentación antes de integrar. No se promete compatibilidad
automática para cambios de la API Rust de la serie 0.x.

Un cambio del lenguaje requiere actualizar en el **mismo PR** la
[especificación vigente](docs/language-spec-1.0.md), un ejemplo válido y otro
inválido cuando la regla tenga ambas caras, y las pruebas de
`crates/salmon-lang/tests/specification.rs`. Registre cualquier ruptura y una
ruta de migración según la política de la especificación. No cambie
silenciosamente el significado de un archivo existente.

## Mantenimiento y decisiones

Quien propone un cambio se responsabiliza de reproducirlo, mantener sus
pruebas y actualizar la documentación afectada. Los revisores y mantenedores
priorizan los issues, comprueban compatibilidad y deciden integración y
publicación; la autoría de un PR no implica autorización para publicar una
release. Para cambios con consecuencias duraderas en gramática, modelo, API o
distribución, agregue una decisión en `docs/decisions/` siguiendo la
[plantilla](docs/decisions/README.md). Incluya alternativas y cómo migrar.

Antes de pedir revisión, ejecute los comandos de arriba y registre cualquier
comprobación que no pueda ejecutar localmente. El archivo
[`.github/workflows/ci.yml`](.github/workflows/ci.yml) es la referencia de los
controles automáticos de integración.

## Documentación por versión

Los Markdown y sus casos de prueba viajan con cada etiqueta de Git.
Para preparar una publicación, usá un checkout limpio del tag, ejecutá las
pruebas de arriba y generá rustdoc con `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps`
en Bash. Comprobá el [tutorial](docs/user-manual.md) y la [API](docs/api.md)
con esa revisión. Conservá el árbol completo de `target/doc` como artefacto
versionado. Si se habilita un sitio, publicá cada árbol en su propia carpeta
por tag y actualizá el enlace a la última versión solo tras verificar los
enlaces y ejemplos. Hoy la referencia se genera localmente.
