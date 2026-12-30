# Distribución en macOS

Salmon 1.0 publica un ZIP por arquitectura, igual que Linux y Windows:

- `salmon-<versión>-aarch64-apple-darwin.zip` (Apple Silicon)
- `salmon-<versión>-x86_64-apple-darwin.zip` (Intel)

Cada ZIP incluye el binario `salmon`, ejemplos, README y `BUILD.txt`.
Verificá el `.sha256` publicado junto al archivo.

## Firma y Gatekeeper

Los binarios no están firmados con Apple Developer ID ni notarizados.
Si el ZIP se descarga con un navegador, macOS puede marcar el binario
con `com.apple.quarantine`. En ese caso:

```sh
xattr -d com.apple.quarantine salmon
chmod +x salmon
./salmon --version
```

Un archivo bajado con `curl` no recibe esa marca. La CI de GitHub
(`macos-15` y `macos-15-intel`) ejecuta la suite y el empaquetado.
Eso no sustituye un smoke en una Mac local con Gatekeeper activo.

El [PR 64](https://github.com/Matias-Sanmiguel/Salmon/pull/64) proponía
un tarball universal y un workflow distinto. Esa rama entra en conflicto
con la CLI, la matriz y el empaquetado 1.0; no forma parte de esta entrega.
