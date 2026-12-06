Fixed:

- The eye / jitter page no longer keeps a bit rate it found once: the rate shown follows the records (it showed
  9.99 Mb/s for a 10.000 Mb/s signal), Auto Eye is back after a restart, and a change of time base, memory depth or
  trigger type starts the eye and its figures again instead of keeping the traces of the old records
  ([guide](docs/guide.md)).

Interface:

- The eye page beside the waveform shows a line of key figures (eye height and width, TIE rms, TJ at the BER) between
  the eye and its charts. On a tall pane such as an external display the eye keeps its proportions, the figure and
  jitter tables stand under it with all their rows, and the charts are one column on the right
  ([guide](docs/guide.md)).
