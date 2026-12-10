Fixed:

- `:BANDwidth:ITEM?` in RUN no longer answers 9.9E37 now and then: with the live compression it folded the min/max
  pairs shown between raw records; it now answers the fold of the last raw record of the current settings, as the
  page shows it (unit).
