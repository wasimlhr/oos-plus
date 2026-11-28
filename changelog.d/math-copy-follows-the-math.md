Fixed:

- A measurement on a math channel read the math trace as it was when the row was added: its value stayed at the first
  reading while the sources changed (Pk-pk of `MATH1` stuck at 78.7 mV on a unit while CH1 had moved to 5 V). The hidden
  copy now follows the math result after every acquisition and after a change of the math channel. Host: test with a
  change of the math sources; the live path is not yet seen on a unit.
