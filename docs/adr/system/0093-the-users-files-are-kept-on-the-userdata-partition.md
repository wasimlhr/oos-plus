# ADR 0093: The user's files are kept on the userdata partition, /oos holds the system's files only

- Status: accepted
- Date: 2026-12-04
- Category: system

## Context

OOS had one place on the card it could write: `/oos`, the last 16 MiB of the stock `backup` partition (ext2, made by
`oos-mount-data`; the OOS kernel sees only that window, from `blkdevparts=` in the bootargs). It held the system's
files (settings, the update state, calibration of OOS, SSH, WLAN and Bluetooth keys) and the user's: the setup slots,
the files of the reference slots and the masks, and every session saved under a name without a folder, all in
`/oos/setups`.

A session holds the record, megabytes each. On 2026-12-04 the owner's unit (build 20261204-020848) had `/oos` 100 %
full: three sessions of 2.6, 4.1 and 7.9 MB and ten reference files of 0.1 MB (verified on the unit with `df` and
`du`). A web install then failed writing the update state ("No space left on device"), and the failed session save
had left its unreadable 7.9 MB part. A full `/oos` stops updates, and the keys and settings live there too. The
owner decided that `/oos` holds the system's files only.

The rest of `backup` is taken (stock boot copy, rollback slot, `update.md`). The card's last partition, the stock
`userdata` (Android's `/data`), is about 26.8 GiB on a 32 GB card and OOS did not use it. On the owner's unit its
superblock says ext4, last mounted at `/data`, about 25 GiB free, without the encryption feature and with a journal
to replay (read on the unit, 2026-12-04). ADR 0009 does not protect it.

## Decision

The OOS kernel gets `userdata` as a second window (`blkdevparts=...,-@3076M(userdata)`, to the end of the card), and
`oos-mount-user` mounts it at `/data` when it is ext4 without encryption; the user's files are in `/data/oos`: the
setup slots and their neighbours in `setups`, the save folder (screenshots, waveforms, tables) in `files`, which was
in RAM and lost at every power-off. The files an older OOS kept in `/oos/setups` are moved there once. A save
command never writes into `/oos`, and a write that fails removes its part.

## Alternatives

- The save folder only (a USB stick when one is in, else RAM): simple, but without a stick the setup slots and the
  references are gone at every power-off.
- A larger `/oos`: the rest of `backup` is the stock fallback and the rollback slot; shrinking either costs a way back.
- A limit per file on `/oos`: a few files under the limit still fill 16 MiB.

## Consequences

- The kernel can now write two windows of the card instead of one. The FPGA flash, `/rigol/data`, `uboot`, `trust` and
  `parameter` stay outside both (ADR 0009).
- The first mount replays the journal Android left; the kernel adds no feature to the file system, so stock Android
  still reads it (assumed; not yet verified by starting stock after OOS wrote there). Android sees one more folder,
  `/data/oos`. A factory reset of the stock firmware wipes `userdata` and the user's files with it.
- `userdata` has a journal, unlike `/oos`: a power cut loses at most the file being written. `oos-data-close` makes
  `/data` read only before the power goes or another kernel starts, as it does `/oos`.
- A card whose `userdata` is not ext4 or is encrypted is left alone: the setups and the save folder are then in RAM.
  Worth a second look if such a card turns up.
- The empty `/oos/setups` stays: the scripts of the image ask for it as the sign that `/oos` is mounted.

## References

`rootfs/initramfs/bin/oos-mount-user`, `rootfs/initramfs/bin/oos-mount-data`, `rootfs/initramfs/bin/oos-data-close`,
`rootfs/board/dho/etc/oos-board`, `ui/system/src/sysconf.rs` (`SETUPS_DIR`, `user_partition`),
`ui/store/src/paths.rs` (`check_target`, `write`), [boot.md](../../boot.md), [update.md](../../update.md),
ADR 0009.
