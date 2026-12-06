Fixed:

- Segments: segments recorded in the history now have times. `:ACQuire:SEGMents:TIMes?` and the Segments table give
  the time each record came in since the first one (to tens of ms); they stayed empty unless hardware segments were on
  ([SCPI and VXI-11](wiki/SCPI-and-VXI-11.md)).
- Segments: switching segments on, or to another count, while the acquisition runs starts a new set; the count of an
  earlier set ended it at its first record and `:TRIGger:STATus?` read STOP right after `:RUN`.
