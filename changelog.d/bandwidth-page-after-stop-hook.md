Fixed:

- Bandwidth test: after a STOP the page folds the whole stopped record again. On a unit the page kept the 9.46k
  points of the last live record after every STOP with a 10 M record; the page is now told where the stopped record
  is installed, also when the STOP comes within half a second of the last live fold. Unit: 10.0M points, picture
  step 49.4 ps.
