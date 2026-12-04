Changed:

- `:MEASure:ITEM` and `:MEASure:STATistic:ITEM` take `AMPLitude` for `VAMP` and `RMS` for `VRMS`; the strip still prints
  the stock names. A word that is no measurement item is still refused with `-224`, and the error text now names the
  nearest item (`MAX is not a measurement item, nearest VMAX`). Host: tests; not yet run on a unit.
