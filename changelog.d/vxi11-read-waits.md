Fixed:

- VXI-11: a read waits for an answer that is still coming, up to the VISA timeout. `*OPC?` after `:STOP` timed out at
  once and its late answer was read as the one of the next query (verified on the unit).
