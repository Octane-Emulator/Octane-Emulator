# attic

Work that is not part of the core and is deliberately out of the Cargo workspace.

Nothing in here is built, linted or tested by CI. It stays until it either earns a place in the
workspace — which means tests and the same lint set as the rest — or is dropped.

## `badge-core`

A port of the emulator's guild badge imager (`polaris.util.imager.badges`): badge code parsing, the
nine anchor positions, the multiply recolour and the composition order, with the reference
implementation's quirks reproduced and documented in the source.

It compiles and the behaviour is believed correct, but it has **no tests**, so it does not meet the
bar set in `docs/ARCHITECTURE.md`. It was written before the scope moved to the emulator core.

`badge-fixtures/guilds_elements.csv` is the 480 element definitions from the hotel's own
`guilds_elements` table, extracted from `Database/Default Database/CleanDB.sql`.

The 242 part images those definitions reference are **not** committed here: they already live in the
emulator repository under `Assets/badgeparts/`, and duplicating a hotel's assets into an engine
repository is the wrong place for them. To run the badge code against real data, point it at that
folder.
