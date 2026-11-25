# Quiver vs. quiver-rs benchmark

Both implementations were verified to produce identical results on 48 test cases
covering every example in `quiver/src/main/resources/` before benchmarking.

## Size (disk / space)

| Artifact | Size | Notes |
|---|---|---|
| Rust binary (`quiver-rs`) | 1,743,144 bytes (~1.7 MB) | Self-contained, no runtime needed |
| Kotlin shadow jar | 3,820,963 bytes (~3.7 MB) | Requires an installed JRE |
| Kotlin thin jar | 336,842 bytes | Not self-contained (needs classpath) |

Source lines (rough, includes blanks/comments): Rust ~4,445 vs Kotlin ~6,897.

## Memory (peak RSS)

Measurement via `/usr/bin/time -v` on `counter-machine.quiver` with 16 `a`s + `z`:

| | Peak RSS |
|---|---|
| **Rust** | **3,768 KB** (~3.7 MB) |
| Kotlin/JVM | 65,052 KB (~63.5 MB) |

Rust uses **~17× less memory**.

## Speed (hyperfine)

### Single-shot CLI (JVM startup dominates)

| Case | Rust | Kotlin/JVM | Speedup |
|---|---|---|---|
| `abn.quiver a a b b` | 2.3 ms ± 1.5 ms | 349.4 ms ± 9.6 ms | **~154×** |
| `counter-machine.quiver` (16 `a`s + `z`) | 4.0 ms ± 2.1 ms | 349.7 ms ± 9.7 ms | **~88×** |

Most of the single-shot gap is JVM startup (~350 ms fixed cost).

### Amortized interpreter throughput

100 recognitions in one long-lived REPL session (JVM startup paid once):

| | Total | Per recognition |
|---|---|---|
| **Rust REPL** | **11.7 ms** ± 3.8 ms | ~0.12 ms |
| Kotlin REPL | 605.0 ms ± 17.5 ms | ~6 ms |

Even with startup amortized, Rust is **~52× faster**.

## Conclusion

The Rust port is a single self-contained ~1.7 MB binary with no JRE dependency,
uses ~17× less memory, and is roughly **50–150× faster** wall-clock than the
Kotlin/JVM version, while producing identical results on all checked cases.

### Environment

* hyperfine
* Java 21.0.13 (Temurin)
* Rust 1.100.0
* Quiver version: 3.0.1
