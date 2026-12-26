# Vendored, unmodified

Everything under this directory is copied byte for byte from the reference implementation
(`Emulator/src/main/java/polaris/`), at the same path. The oracles compile these classes and print
what they answer, so the Rust is held to the emulator's own code rather than to a reading of it.

Do not edit them. If the emulator's copy changes, copy it again and regenerate the golden files; the
diff in a golden file is then the behaviour change, stated.

Two things next to this directory are ours, not the emulator's:

- `../stubs/` stands in for `Item`, `RoomUnit` and `RoomLayout`, which `RoomTile` names but no oracle uses.
- `../oracles/` holds the oracle that has to live in the emulator's package to reach a
  package-private class.
