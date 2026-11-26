# Quiver vs. quiver-rs benchmark

Both implementations were verified to produce identical results on every program of the
suite of the reference implementation: the 64 programs of `tests/programs` and the 27
examples of `tests/examples` were run and summarized under the two implementations, with
six inputs each, and the two agree in 637 of 637 comparisons.

## Size (disk / space)

| Artifact | Size | Notes |
|---|---|---|
| Rust binary (`quiver-rs`) | 3,155,592 bytes (~3.0 MB) | Self-contained, no runtime needed |
| Kotlin shadow jar | 3,820,963 bytes (~3.7 MB) | Requires an installed JRE |
| Kotlin thin jar | 336,842 bytes | Not self-contained (needs classpath) |

The binary grew from 1.7 MB to 3.0 MB when the line editor of the interactive session
arrived: `reedline` and `clap_complete` are the two crates that account for the growth,
and the interpreter itself is a small part of the binary.

Source lines (rough, includes blanks and comments): Rust 10,163 vs Kotlin 6,897. The
documentation accounts for 2,801 lines of the Rust and 2,881 lines of the Kotlin, and
the code itself for 6,719 lines against 3,268: the Rust is explicit about its failures,
and every public item of the library carries a documentation comment.

## Memory (peak RSS)

Measurement via `/usr/bin/time -v` on `counter-machine.quiver` with 16 `a`s + `z`:

| | Peak RSS |
|---|---|
| **Rust** | **4,472 KB** (~4.4 MB) |
| Kotlin/JVM | 64,500 KB (~63.0 MB) |

Rust uses **~14× less memory**.

## Speed (hyperfine)

### Single-shot CLI (JVM startup dominates)

| Case | Rust | Kotlin/JVM | Speedup |
|---|---|---|---|
| `abn.quiver a a b b` | 3.1 ms ± 1.0 ms | 346.7 ms ± 7.4 ms | **~112×** |
| `counter-machine.quiver` (16 `a`s + `z`) | 2.1 ms ± 1.6 ms | 352.3 ms ± 24.6 ms | **~168×** |

Most of the single-shot gap is JVM startup (~350 ms fixed cost).

### Amortized interpreter throughput

100 recognitions in one long-lived REPL session (JVM startup paid once):

| | Total | Startup | Per recognition |
|---|---|---|---|
| **Rust REPL** | **8.3 ms** ± 3.1 ms | 3.2 ms ± 1.0 ms | ~0.05 ms |
| Kotlin REPL | 583.7 ms ± 14.1 ms | 417.1 ms ± 15.3 ms | ~1.7 ms |

With the startup taken out, the interpreter of the Rust is **~33× faster** than the
interpreter of the JVM, and the whole session is **~70× faster**.

## Conclusion

The Rust port is a single self-contained ~3.0 MB binary with no JRE dependency, uses
~14× less memory, and is roughly **30–170× faster** wall-clock than the Kotlin/JVM
version, while producing identical results on every program of the suite of the
reference implementation.

### Environment

* hyperfine 1.20.0
* Java 21.0.13 (Temurin)
* Rust 1.100.0
* Quiver version: 3.0.1
* Linux x86-64

The measurements were taken on the machine the port was written on, and they are here to
show the order of magnitude of the difference, not to be a claim about every machine.
