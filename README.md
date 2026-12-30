# Salmon

[![Rust checks](https://github.com/Matias-Sanmiguel/Salmon/actions/workflows/ci.yml/badge.svg)](https://github.com/Matias-Sanmiguel/Salmon/actions/workflows/ci.yml)
[DSL 1.0](docs/language-spec-1.0.md) · [Manual en español](docs/user-manual.md) · [Rust API](docs/api.md) · [Contributing](CONTRIBUTING.md)

**Super Automata Language for Modeling, Operations, and Notation**

Write a finite automaton in a text file. Check its definition, then test words
from a terminal or call the same simulator from Rust.

**En español.** Definí un autómata finito, validá sus transiciones y probá
palabras desde la terminal. El [tutorial](docs/user-manual.md) explica paso a
paso por qué una palabra se acepta o se rechaza.

## Run your first machine

How many ones are in `101`? The machine in [examples/dfa.salmon](examples/dfa.salmon)
only needs to remember whether the count is even or odd.

```salmon
dfa even_ones {
    alphabet: "0", "1"
    initial: even
    final: even

    even: "0"=even, "1"=odd
    odd: "0"=odd, "1"=even
}
```

Install [Rust 1.88+ and Cargo](https://rustup.rs/). From the repository root,
run these commands in a terminal. Nothing is installed globally.

```sh
cargo build --workspace --locked
cargo run -q -p salmon-cli -- check examples/dfa.salmon
cargo run -q -p salmon-cli -- run examples/dfa.salmon 101
```

A successful check is silent. The last command prints `OK`. The first
`1` takes the machine to `odd`, the zero changes nothing, and the last
`1` returns it to the accepting state.

```mermaid
stateDiagram-v2
    [*] --> even
    even --> even: 0
    even --> odd: 1
    odd --> odd: 0
    odd --> even: 1
    even --> [*]
```

Leave out the word for an interactive session. A blank line tests the empty word.

```text
$ cargo run -q -p salmon-cli -- run examples/dfa.salmon
Salmon — even_ones
> 101
OK
> 10
NOT
>
OK
> :quit
```

## Install the command

From the checkout, use `cargo install --locked --path crates/salmon-cli`.
Cargo places the executable in its bin directory. The workspace declares
Rust 1.88 as its minimum. See the [CI matrix](.github/workflows/ci.yml) for tested systems.

| Platform | Build prerequisites | Run the local build |
| --- | --- | --- |
| Linux | Rust and a C linker | `./target/debug/salmon check examples/dfa.salmon` |
| macOS | Rust and Xcode Command Line Tools | `./target/debug/salmon check examples/dfa.salmon` |
| Windows | Rust MSVC and Visual Studio C++ Build Tools | `.\target\debug\salmon.exe check examples/dfa.salmon` |

On Windows, save automata as UTF-8. See [docs/windows.md](docs/windows.md) for BOM, UTF-16 and console pipes. On macOS, see [docs/macos.md](docs/macos.md) for quarantine and the two architecture ZIPs.

## Pick a machine

| Kind | Transition rule | Try it |
| --- | --- | --- |
| DFA | One destination per state and symbol | [Even number of ones](examples/dfa.salmon) |
| NFA | Missing edges and multiple destinations allowed | [Contains ab](examples/nfa.salmon) |
| ε-NFA | Also follows edges without consuming input | [One or more a](examples/enfa.salmon) |

`salmon check FILE` exits with 0 for a valid model, 1 for an invalid model
and 2 for usage or read errors. `salmon run FILE WORD` returns 0 for `OK`,
1 for `NOT` and 2 for errors, including invalid models. Unknown symbols
reject the word. A resource limit during simulation returns 3 (inconclusive). Pass the whole word as one argument. The [CLI guide](docs/cli.md)
covers multi-character tokens, quoting, Unicode and shell differences.

## Offline studio

Open `Salmon.html` from the release bundle in a modern browser. Pick an
example, enter a word and use **Paso →** to inspect the next active states.
The Rust engine runs in a local Web Worker. No server or account is required.
See [Studio and CLI](docs/studio.md) for controls, limits and build instructions.

## Transform a machine

After installation, try these commands in a scratch directory containing
the examples. Redirection overwrites its destination, so use fresh filenames.

```sh
salmon determinize examples/nfa.salmon > subset.salmon
salmon minimize subset.salmon > compact.salmon
salmon trace compact.salmon baba
```

## Project status

1.0.0 is the first stable local release for finite automata. This branch also
implements Mealy, Moore, pushdown and Turing families locally; see
[DSL 1.1](docs/language-spec-1.1.md). Regex and graph editing remain on the
[roadmap](https://github.com/Matias-Sanmiguel/Salmon/issues/1).

[MIT license](LICENSE) · [Changes](CHANGELOG.md) · [Architecture](docs/architecture.md) · [Release checklist](docs/release.md) · [V1 scope](docs/estado-v1.md)
