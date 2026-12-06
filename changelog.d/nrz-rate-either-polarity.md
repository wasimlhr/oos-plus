Fixed:

- NRZ Data Rate and Unit Interval look for the shortest period from both rising and falling edges: a 10 Mb/s signal
  with two 25 ns pulses, caught by a pulse trigger, gave 30.7 Mb/s instead of the 40 Mb/s its edges are on.
