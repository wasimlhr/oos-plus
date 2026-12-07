Fixed:

- The search queries of one record agree: `:SEARch:COUNt?` is the number of rows `:SEARch:DATA?` lists, and
  `:SEARch:VALue?` answers the times of those rows. A search finds its events once for each record. The search of the
  trigger's events (Mark events, outside Studio) reads every sample of the frame behind the record, as Studio's
  search does, instead of the few thousand points of the screen record, which at a slow time base found a fraction
  of the edges. While the scope runs, each query reads the newest record: the search page of the SCPI reference says
  what a search reads. `:SEARch2:VALue?` and `:SEARch3:VALue?` answer for Search 2 and 3.
