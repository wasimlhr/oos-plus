Added:

- `:SPECtrum:CENTer:ACTual?` and `:SPECtrum:SPAN:ACTual?` answer the centre and the span of the band the spectrum
  really shows, as `:SPECtrum:RBW:ACTual?` does for the resolution: `:SPECtrum:CENTer?` and `:SPECtrum:SPAN?` read back
  the setting, which is 0 while the span is left to the signal ([SCPI](docs/scpi/spectrum.md)). The text of
  `:SPECtrum:RBW:ACTual?` says that a longer record does not make the RBW finer past a window of 131072 samples.
  Host: tests with the page open and closed; not yet seen on a unit.
