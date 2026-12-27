---
paths:
  - "crates/*/tests/**/*fidelity*"
  - "crates/server/tests/fidelity/**"
  - "crates/*/tests/golden/**"
---

# Golden files

- They were written by the emulator's own classes. Never edit, reformat or extend one by hand, and never
  make a test pass by changing its expectation. Fix the Rust.
- The comment at the top of each says what every field is. Read that (`head -40`), not the whole file:
  some are thousands of lines long.
- New answers have to come from the Java. `docs/ARCHITECTURE.md`, "Fidelity discipline", says how. If the
  Java is not at hand, say so and leave the gap visible. Do not write what it would probably have said.
- To replay another recording of furnished rooms, set `POLARIS_FURNISHED_ROOMS` to its path.
