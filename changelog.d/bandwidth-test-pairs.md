Fixed:

- The Bandwidth test no longer flashes between "Folding the record" and a failure while the scope runs: with the live
  compression it folded the min/max pairs shown between raw records, which hold no samples; it now keeps the result
  of the last raw record, as the measurements and the spectrum do. A failure shown stays on the page while the next
  record is folded ([Bandwidth test](docs/bandwidth-test.md)).
