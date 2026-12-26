# Vendored, unmodified

`StackHeightCode.java` is copied byte for byte from the reference implementation
(`Emulator/src/main/java/polaris/hotel/rooms/StackHeightCode.java`). It has no imports and depends
on nothing else, which is what makes it possible to compile the real class here rather than a
transcription of it — so `HeightOracle.java` proves the Rust against the emulator's own code, not
against somebody's reading of it.

Do not edit it. If the emulator's copy changes, copy it again and regenerate the golden file; the
diff in the golden file is then the behaviour change, stated.
