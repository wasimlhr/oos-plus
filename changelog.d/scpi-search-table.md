Added:

- SCPI `:SEARch:TABLe ON|OFF` (and `?`) opens and closes the event list of a search on the screen; `:SEARch2:TABLe ON`
  shows the list of Search 2. Before, a remote client could read the events (`:SEARch:DATA?`) but not show the list
  ([reference](docs/scpi/search.md)).
