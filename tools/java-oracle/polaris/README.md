# Vendored, unmodified

Everything under this directory is copied byte for byte from the reference implementation
(`Emulator/src/main/java/polaris/`), at the same path. The oracles compile these classes and print
what they answer, so the Rust is held to the emulator's own code rather than to a reading of it.

Do not edit them. If the emulator's copy changes, copy it again and regenerate the golden files; the
diff in a golden file is then the behaviour change, stated.

Two things next to this directory are ours, not the emulator's:

- `../stubs/` stands in for what these classes name and an oracle has no use for, or fills in itself.
- `../oracles/` holds the oracles that have to live in the emulator's packages to reach
  package-private classes.
