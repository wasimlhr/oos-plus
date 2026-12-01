Fixed:

- Bandwidth test: a signal locked to the sample clock (the built-in generator at 10 MHz, 125 samples a period at
  1.25 GSa/s) is reported as such ("locked to the sample clock ... Detune the generator by a few kHz") instead of "no
  periodic edge found".
- Bandwidth test: after STOP the page folds the whole stopped record, not the last live one (it kept the numbers of
  about 9 000 points with a 10 M record).
- `:BANDwidth:ITEM?` answers from the page's result and with its gates (one edge per period, rise of at least 3 picture
  steps), without folding the deep record a second time. Host: tests; not yet seen on a unit.
