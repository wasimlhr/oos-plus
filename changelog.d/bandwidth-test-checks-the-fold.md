Fixed:

- The Bandwidth test (Analysers > Bandwidth) no longer shows numbers from a bad fold. When the folded period holds
  more than one rising edge (the period used is a multiple of the signal's) or the edge is shorter than 3 picture
  steps, it says so and what to change (Signal freq, Bins / period) instead of a ps rise time and a GHz -3 dB point.
  The results sit in a strip under the plots instead of over the edge, the dB labels sit left of the magnitude plot,
  the frequency labels stay inside it, and |H(f)| is averaged per pixel column so it reads as a curve. Host: tests
  with a square folded on one and on three periods; not yet seen on a unit.
