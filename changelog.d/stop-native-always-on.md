Changed:

- STOP keeps the whole native record (every sample, at any zoom) without a setting: `acq.stop_native` is gone. Only
  Normal acquisitions without logic channels qualify, and only while the retained samples fit 128 MiB across the
  enabled channels; other records keep the bounded view read. Checked on a DHO924S at 10 M and 25 M points.
