Changed:

- Setup slots, reference slot files, masks and sessions saved by name are kept in `/data/oos` on the card's large
  `userdata` partition instead of OOS's 16 MiB system partition `/oos`, which filled up and stopped an update. Files
  already in `/oos/setups` move there at the first start. The save folder (screenshots, waveforms, tables) is
  `/data/oos/files` on the card too, so a power-off no longer empties it. A save into `/oos` is refused, and a save
  that fails leaves no part of the file
  ([ADR 0093](docs/adr/system/0093-the-users-files-are-kept-on-the-userdata-partition.md)).
