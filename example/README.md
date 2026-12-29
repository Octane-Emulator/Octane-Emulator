# Starting a hotel

[`config.ini`](config.ini) holds everything the server can be told, with the database at the top. That is the
only part you have to fill in.

You need the database of a hotel of Polaris or Arcturus, or an empty one for a new hotel. The server brings it up to date when it
starts. Make a copy of it to try this on, and never use one the emulator is running on: starting marks everybody as offline.

Before it changes anything the server copies the database into `backups/database`, beside `config.ini`. For that it needs `mariadb-dump`, which comes with
MariaDB. On Windows it is in the `bin` folder of MariaDB: say where with `db.migrations.backup.executable`, with every backslash
written twice. Without copies, `db.migrations.backup.enabled=0`.

1. From the root of the repository, copy the file. Git leaves the copy alone, so your password stays with you.

   ```bash
   cp example/config.ini config.ini
   ```

2. Fill in `db.hostname`, `db.port`, `db.database`, `db.username` and `db.password` in the copy.

3. Start the hotel.

   ```bash
   cargo run --release
   ```

Or double-click the program, `target/release/octane.exe`, once it has been built. It finds `config.ini` in the
folder it is started from, beside itself, or up to three folders above that.

Its window takes commands: `status`, `stop` and `help`. When something is wrong it says what, and stays open until
you press Enter; `start` tries again. Closing the window closes the hotel properly, just as `stop` and Ctrl-C
do. Started by a service or a script, with nobody to type, it takes no commands and ends with an error instead.

It says `the hotel is open` with its address once it is. Let the client connect there: with the settings as they
are, to `ws://localhost:2096`.

## What goes first

For the database: the environment, then `config.ini`, then what the server takes by itself. For everything else:
the table `emulator_settings`, then `config.ini`, then what the server takes by itself. A hotel that has run
before has most of its settings in that table, so change them there.

| Variable | Instead of |
|---|---|
| `OCTANE_CONFIG` | looking for `config.ini` |
| `OCTANE_DB_HOST`, `OCTANE_DB_PORT` | `db.hostname`, `db.port` |
| `OCTANE_DB_NAME` | `db.database` |
| `OCTANE_DB_USER`, `OCTANE_DB_PASSWORD` | `db.username`, `db.password` |
| `OCTANE_DB_SSL_MODE`, `OCTANE_DB_PARAMS` | `db.ssl.mode`, `db.params` |
| `OCTANE_BIND`, as in `0.0.0.0:2096` | `ws.host` and `ws.port`, those in the table too |
| `RUST_LOG`, as in `debug` | how much is reported, which is `info` |

The names these had before, with `POLARIS_` in front, still work.

## When it does not start

- **`the hotel cannot listen on`**: another hotel is open at that address, most likely in another window.
- **`Could not connect to address`**: the host or port is wrong, or it is not running.
- **`invalid peer certificate`**: a database on another machine has to prove who it is. Set `db.ssl.mode` to `trust`, or to `disable` on a
  network of your own.
- **`Access denied for user`**: the user or password is wrong, or that user may not use this database.
- **The page cannot log in**, and its console speaks of CORS: the address of the page, as in `192.168.0.9`, has to be
  in `ws.whitelist`. Look in `emulator_settings` first.
- **A client is turned away**: its website has to be in `ws.whitelist` and its release in
  `client.release.allowed`. Look in `emulator_settings` first.
