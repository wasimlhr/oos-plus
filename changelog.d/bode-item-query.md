Added:

- `:BODE:ITEM? <item>` reads the numbers off the Bode sweep: the -3 dB corner `FC`, the gain at the lowest and the
  highest frequency (`START`, `END`), the peak above the start and its frequency (`PEAK`, `PEAKF`), and in Loop mode
  the phase and gain margin (`PM`, `PMF`, `GM`, `GMF`), in dB and Hz; `9.9E37` where the sweep has no such figure
  ([Measurements and Analysers](wiki/Measurements-and-Analysers.md)). Host: tests on a low-pass, a flat passband with a
  bulge, a high-pass and the three modes; not yet seen on a unit.
