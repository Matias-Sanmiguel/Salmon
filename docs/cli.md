# Terminal · Salmon 1.0

[Inicio](../README.md) · [Tutorial e instalación](user-manual.md) · [Lenguaje](language-spec-1.0.md) · [Rust](api.md)

```text
salmon check FILE
salmon run FILE [WORD]
```

Cada archivo contiene una máquina. `check` lee y valida el modelo.
`run` hace esa misma validación antes de simular. Consultá `salmon --help`, `salmon --version` y los [comandos de la versión 1](studio.md).
Un resultado inconcluso por presupuesto en `run` individual o `trace` imprime `Limit` y devuelve 3. En la sesión interactiva, una palabra que supera 64 KiB imprime `Limit` y la sesión continúa.

| Operación | 0 | 1 | 2 | 3 |
| --- | --- | --- | --- | --- |
| check | Válido, sin salida | Modelo inválido | Uso o lectura | No se usa |
| run con palabra | OK, o la salida de un transductor | NOT, o `STUCK` si falta una transición de Mealy/Moore | Uso, modelo, lectura, escritura o notación inválidos | `Limit` por pasos, palabra o trabajo |
| run interactivo | :quit o fin de entrada | No se usa | Uso, modelo o E/S | No se usa; `Limit` queda en stdout |
| trace | Aceptada | Rechazada | Uso, modelo o notación | `Limit` |
| transformaciones | Fuente emitida | No se usa | Uso, modelo o rechazo de la operación | Límite de determinización |

En una ejecución individual, el veredicto va a stdout y los diagnósticos
a stderr. Un símbolo desconocido produce `NOT`. Una comilla sin cerrar da
`ERROR` y código 2. En una sesión interactiva los errores de notación van a
stdout y podés seguir escribiendo. Consultá el código inmediatamente después
del comando con `echo $?` en Bash o `$LASTEXITCODE` en PowerShell.

## Una palabra, un argumento

Sin espacios ni comillas, si **todo** el alfabeto está formado por símbolos
de un solo valor escalar Unicode, Salmon separa la entrada carácter por carácter.
En los demás casos la divide en tokens separados por espacios en blanco.
Una comilla doble solo puede abrir o cerrar un token completo. No hay escapes
ni normalización Unicode.

En Bash o Zsh, las comillas simples externas agrupan el argumento. Las dobles
internas llegan a Salmon. Para [tokens.salmon](../examples/tokens.salmon) usá

```sh
salmon run examples/tokens.salmon 'open "end marker"'
```

La máquina lee dos símbolos y acepta. Sin las comillas internas leería tres
y rechazaría. Si tu terminal modifica las comillas o elimina el argumento
vacío, usá `salmon run examples/tokens.salmon` y escribí directamente
`open "end marker"` en el indicador. Funciona también en Windows.

| Entrada recibida | Interpretación |
| --- | --- |
| Línea vacía o solo espacios | Cero símbolos |
| `""` | Un símbolo de longitud cero |
| `" "` | Un símbolo que contiene un espacio |
| `11` en el AFD binario | Dos unos |
| `11 ` con un espacio al final | Un token de dos caracteres, rechazado |
| `ab` con alfabeto a, ab | Un símbolo ab |
| `:quit` | Cierra solo la sesión interactiva si coincide exactamente |
| `":quit"` | Un símbolo ordinario |

Para pasar cero símbolos en Bash, ejecutá `salmon run examples/dfa.salmon ''`.
Omitir el argumento inicia una sesión. Un ejemplo con entrada por tubería
en Linux o macOS es `printf '11\n1\n:quit\n' | salmon run examples/dfa.salmon`.
La salida incluye el saludo y los indicadores. Para scripts que necesitan
un código de salida por palabra, usá el modo individual.

## Resultados de los ejemplos

La matriz siguiente también se comprueba de extremo a extremo en las pruebas
de la CLI:

| Archivo | Entrada | Resultado |
| --- | --- | --- |
| `examples/dfa.salmon` | palabra vacía | `OK` |
| `examples/dfa.salmon` | `11` | `OK` |
| `examples/dfa.salmon` | `1` | `NOT` |
| `examples/nfa.salmon` | `ab` | `OK` |
| `examples/nfa.salmon` | `baba` | `OK` |
| `examples/nfa.salmon` | `aaa` | `NOT` |
| `examples/enfa.salmon` | `a` | `OK` |
| `examples/enfa.salmon` | `aa` | `OK` |
| `examples/enfa.salmon` | palabra vacía | `NOT` |


## Cómo leer los errores

Los diagnósticos se escriben en la salida de error con este formato.

```text
archivo.salmon:línea:columna: error[CÓDIGO]: explicación
```

Por ejemplo, una transición epsilon en un AFD puede producir este mensaje.

```text
machine.salmon:4:9: error[SEM004]: epsilon transitions are only allowed in enfa
```

Los códigos distinguen la categoría del problema.

| Código | Interpretación |
| --- | --- |
| `SYN001` | Carácter, token o estructura inesperados. |
| `SYN002` | Cadena, llave o lista de destinos sin cerrar. |
| `SEM001` | Falta `initial` o `final`. |
| `SEM002` | Declaración, símbolo, transición o destino duplicado. |
| `SEM003` | Se usó un símbolo fuera del alfabeto explícito. |
| `SEM004` | Se usó `eps` en un tipo que no es `enfa`. |
| `SEM005` | Un AFD tiene una transición con más de un destino. |
| `SEM006` | Falta una transición requerida para completar un AFD. |
| `SEM008` | Conflicto de determinismo en DPDA o Turing determinista. |
| `SEM009` | La aridad de una transición no coincide con el número de cintas. |
| `SEM010` | Declaración incompatible con la familia. |
| `SEM011` | Falta una salida de Mealy/Moore o un componente de pila. |

Algunos errores de sintaxis se recuperan en un salto de línea o en `}` para
informar varios problemas en una sola ejecución. Corregí primero el error más
cercano a la parte superior del archivo, ya que una estructura incompleta
puede ocasionar mensajes posteriores derivados.

## Resolución de problemas

| Situación | Qué revisar |
| --- | --- |
| El comando muestra `usage:` | Usá `check` con un archivo, o `run` con un archivo y una entrada opcional. |
| El comando termina con `2` y “could not read” | Comprobá la ruta, permisos y que el archivo exista. |
| El mensaje pide guardar el archivo como UTF-8 | El archivo empieza con BOM UTF-16, típico de `>` en PowerShell 5.1. Guardalo como UTF-8. |
| La sesión interactiva imprime `ERROR: input must be valid UTF-8` | Esa línea no es UTF-8 (por ejemplo cmd con página 850). La sesión sigue. Preferí UTF-8 o un pipe UTF-16 con BOM. |
| `run` muestra `ERROR: unclosed quoted symbol` | Cerrá las comillas dobles dentro de la misma entrada. |
| `run` muestra `ERROR: unexpected quote in input` | Separá el símbolo entrecomillado de los demás símbolos con espacios. |
| `SYN001` aparece al usar un estado entre comillas | Los estados deben ser identificadores. Las comillas son solo para símbolos. |
| `SYN002` menciona una cadena sin cerrar | Cerrá las comillas en la misma línea. No hay escapes de comillas. |
| `SEM003` aparece tras declarar `alphabet` | Agregá el símbolo usado a `alphabet` o ajustá la transición. |
| `SEM004` aparece en un `dfa` o `nfa` | Quitá `eps` o cambiá el tipo a `enfa` si describe una transición epsilon. |
| `SEM005` aparece en un `dfa` | Reemplazá `[q1, q2]` por un único destino. |
| `SEM006` aparece en un `dfa` | Agregá la transición faltante para cada estado y símbolo del alfabeto. |

Si el sistema no encuentra `salmon`, comprobá que el directorio bin de Cargo
esté en PATH. Normalmente es `~/.cargo/bin` o `%USERPROFILE%\.cargo\bin`.
La CLI y `parse` admiten UTF-8 con o sin BOM inicial. Un BOM al comienzo de
la sesión interactiva se ignora, incluso si PowerShell 5.1 envía dos. Un
pipe UTF-16 LE o BE con BOM también se acepta en modo interactivo. En un
duplicado la etiqueta `"eps"` indica un literal y `eps` una transición sin
consumo. Una lista abierta antes de la llave de cierre produce SYN002.
