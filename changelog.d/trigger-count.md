Added:

- SCPI: `:TRIGger:COUNt?` answers the frames acquired since the last Clear and the seconds the acquisition ran since.
  With the trigger set to a rare event and the sweep on NORMAL, the two give how often the event comes, without
  capturing a deep record and counting in code.
