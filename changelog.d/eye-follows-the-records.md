Fixed:

- The eye / jitter page no longer keeps a bit rate it found once: the rate shown follows the records (it showed
  9.99 Mb/s for a 10.000 Mb/s signal), Auto Eye is back after a restart, and a change of time base, memory depth or
  trigger type starts the eye and its figures again instead of keeping the traces of the old records
  ([guide](docs/guide.md)).
