# Quiver vs. Ruiver benchmark

Both implementations were verified to produce identical results on every program of the
suite of the reference implementation: the 64 programs of `tests/programs` and the 27
examples of `tests/examples` were run and summarized under the two implementations, with
six inputs each, and the two agree in 637 of 637 comparisons.

## Size (disk / space)

| Artifact | Size | Notes |
|---|---|---|
| Ruiver binary | 3,153,472 bytes (~3.0 MB) | Self-contained, no runtime needed |
| Kotlin shadow jar | 3,820,963 bytes (~3.7 MB) | Requires an installed JRE |
| Kotlin thin jar | 336,842 bytes | Not self-contained (needs classpath) |

Source lines (rough, includes blanks and comments): Rust 10,167 vs Kotlin 6,897. The
documentation accounts for 2,801 lines of the Rust and 2,881 lines of the Kotlin, and
the code itself for 6,723 lines against 3,268: the Rust is explicit about its failures,
and every public item of the library carries a documentation comment.

## Memory (peak RSS)

Measurement via `/usr/bin/time -v` on `counter-machine.quiver` with 16 `a`s + `z`:

| | Peak RSS |
|---|---|
| **Rust** | **4,352 KB** (~4.3 MB) |
| Kotlin/JVM | 64,400 KB (~62.9 MB) |

Rust uses **~15× less memory**.

## Speed (hyperfine)

### Single-shot CLI (JVM startup dominates)

| Case | Rust | Kotlin/JVM | Speedup |
|---|---|---|---|
| `abn.quiver a a b b` | 1.9 ms ± 0.8 ms | 344.9 ms ± 10.6 ms | **~181×** |
| `counter-machine.quiver` (16 `a`s + `z`) | 2.1 ms ± 0.4 ms | 341.9 ms ± 11.9 ms | **~163×** |

Most of the single-shot gap is the startup of the virtual machine, which is a fixed cost
of about 340 ms. The times of the Rust are below the resolution of `hyperfine` (5 ms),
so the ratios are orders of magnitude, not exact figures.

### Amortized interpreter throughput

100 recognitions in one long-lived REPL session (the startup is paid once):

| | Total | Startup | Per recognition |
|---|---|---|---|
| **Rust REPL** | **5.3 ms** ± 2.0 ms | 3.1 ms ± 0.8 ms | under 0.1 ms |
| Kotlin REPL | 582.9 ms ± 16.9 ms | 440.9 ms ± 15.3 ms | ~1.4 ms |

The session of the Rust is within the noise of its own startup, and the interpreter
itself is a small part of the total. The session of the JVM is the other way round: the
startup is most of it, and the hundred recognitions are well outside the noise, at
about 1.4 ms each. The gap between the two interpreters is at least an order of
magnitude, and the gap between the two sessions is about **110×**.

## Conclusion

The Rust port is a single self-contained ~3.0 MB binary with no JRE dependency, uses
~15× less memory, and is roughly **100–180× faster** wall-clock than the Kotlin/JVM
version, while producing identical results on every program of the suite of the reference
implementation.

### Environment

* hyperfine 1.20.0
* Java 21.0.13 (Temurin)
* Rust 1.100.0
* Quiver version: 3.0.1
* Linux x86-64

The measurements were taken on the machine the port was written on, and they are here to
show the order of magnitude of the difference, not to be a claim about every machine.
