# Preparar y verificar una entrega

La versión de los dos crates sigue SemVer. El DSL y los documentos JSON
mantienen sus propias versiones. Un cambio incompatible exige migración y
un incremento de major en el contrato afectado. Las candidatas llevan
`-rc.N`. Antes de un tag, igualá las versiones de ambos manifiestos,
la dependencia local, Cargo.lock, el distintivo de Studio y CHANGELOG.
Usamos archivos ZIP y compilación local. No se publica en crates.io.

## Construcción desde el checkout

Con Rust 1.88.0, Python 3, Bash y Node 22 ejecutá

```sh
cargo build --locked
cargo build --release --locked
python3 scripts/package.py
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.105 --locked
bash scripts/studio.sh
npm ci --prefix studio --ignore-scripts
studio/node_modules/.bin/playwright install chromium webkit
npm test --prefix studio
python3 scripts/package.py --studio
```

Abrí `target/studio/Salmon.html`. El comando de empaquetado genera ZIP y
SHA-256 bajo `target/`, comprueba la versión del tag si se ejecuta en CI,
extrae en una ruta con espacios y Unicode y ejecuta el CLI extraído.
Cada paquete incluye el inventario de Cargo, avisos disponibles y datos
de compilación. Los listados incluyen también dependencias de construcción.

## Puertas de salida

1. Partí de un commit limpio. Corré los controles de [contribución](../CONTRIBUTING.md) en ambos toolchains y repetí las pruebas visuales. Revisá la navegación por teclado, contraste y grafos densos. Probá los corpus truncados en `cargo test -p salmon-lang --test v1` y ejecutá `python3 scripts/mutate.py` tras compilar release.
2. Revisá las licencias, autoría de MIT y los avisos de terceros antes de redistribuir. Los ejemplos, código, diagramas propios y guías se entregan con la licencia del repositorio. No hay fuentes externas en Studio. El paper futuro queda fuera del paquete. Revisá Cargo.lock con cargo-audit y los paquetes de pruebas con npm audit antes de publicar.
3. Verificá cada plataforma anunciada en hardware o runner nativo. La CI del tag cubre Linux y Windows x64, macOS Intel y Apple Silicon. Una verificación local en Linux x86-64 no sustituye el smoke nativo de los ZIP Windows y Darwin. WebKit en Linux no demuestra ejecución en macOS. Los PR 62 y 64 no se fusionan tal como están: la CLI actual ya cubre BOM, UTF-16 y sesión inválida, y la distribución macOS vigente usa ZIP separados Intel y ARM, no el tarball universal de esa rama.
4. Los tags `v*` generan artefactos de Actions. Publicar una GitHub Release requiere aprobación aparte. Adjuntá los ZIP, checksums y notas del CHANGELOG únicamente tras el control de la matriz. Los archivos locales no llevan firma ni notarización. No incorpores claves al repo.
5. Descargá y verificá cada archivo contra una suma de origen confiable. En Linux usá `sha256sum -c ARCHIVO.zip.sha256`, en macOS `shasum -a 256 -c ARCHIVO.zip.sha256` y en PowerShell `Get-FileHash ARCHIVO.zip -Algorithm SHA256`. Una diferencia obliga a descartar la descarga. La suma por sí sola no autentica al autor.
6. Para actualizar, extraé en una carpeta nueva. En Unix aplicá `chmod +x salmon` si el descompresor perdió el permiso. Ejecutá `salmon --version` y los ejemplos. Conservá las sesiones aparte. Para volver atrás, usá la carpeta anterior. Si una release falla, señalá la versión afectada, retirala de la recomendación y prepará otro número. Nunca reemplaces el ZIP del mismo tag.
