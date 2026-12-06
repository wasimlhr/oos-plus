Fixed:

- `:WAVeform:MODE RAW` after `:STOP` reads the whole stored record: `*OPC?` and the waveform queries wait until the
  scope has read it, and a record it cannot read whole answers 0 points and an error instead of the screen's 3600
  ([SCPI and VXI-11](wiki/SCPI-and-VXI-11.md)) (unit).
