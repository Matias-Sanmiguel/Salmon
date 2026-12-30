# Alcance de Salmon 1.0.0

Seguimiento local del [roadmap](https://github.com/Matias-Sanmiguel/Salmon/issues/1).
No implica cierre de issues en GitHub. Revisar los criterios individuales antes de cerrarlos.

| Issues | Evidencia local | Pendiente para publicación |
| --- | --- | --- |
| 2–9, 18 | DSL 1.0, modelo validado, JSON, spans por revisión, motor incremental, límites, traza y formato | Revisión de compatibilidad por terceros. El mapa de fuente apunta a una declaración por estado. |
| 10–13 | Completar, eliminar epsilon, determinizar y minimizar. Pruebas con palabras acotadas y clases conocidas | Probar autómatas reales de clase y documentar mediciones si se anuncian cifras de rendimiento. |
| 19–23, 26–27, 43 | Studio en un HTML autónomo, edición textual, grafo, replay, sesión, SVG, PNG, JSON y TXT | Revisar grafos densos y almacenamiento en navegadores de destino. |
| 38–42, 44 | CI nativa del tag RC1 en Linux, Windows, macOS ARM e Intel; ZIP con extracción e inventario. BOM, UTF-16 y sesión inválida cubiertos en la CLI 1.0 | Smoke local de los ZIP Windows y Darwin; firma/notarización; PR 62 y 64 siguen abiertos y en conflicto, sin fusionar. Studio cubre escritorio mediante navegador. |
| 45–47, 49 | Evaluador independiente, corpus de truncamientos, mutaciones, pruebas de navegador, ayuda y versión | Ampliar fuzzing continuo, revisión manual de accesibilidad y lectores de pantalla. |
| 50–54, 56 | MIT según Cargo y primer autor del historial, guías, ADR, plantillas, changelog y procedimiento de release | Confirmación de titularidad, revisión de avisos y publicación de la referencia versionada. |
| 65–66 | Regresiones reproducidas y corregidas en parser y semántica | Integrar la rama antes del cierre. |

## Después de la primera versión

Las familias 29–36 tienen una implementación local en esta rama; el cierre
de issues sigue fuera de este trabajo. Se propone diferir las operaciones
avanzadas y regex (14–17), inspector de ramas, edición directa de grafos y
lotes (24, 25, 28), familias especializadas (37),
benchmarks formales (48), identidad visual completa (55) y trabajo académico
(57–61). El issue 1 sigue como índice. La RC solo cubre autómatas finitos.
