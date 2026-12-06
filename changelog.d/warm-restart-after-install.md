Changed:

- After an update is installed, the scope restarts by itself into the new build. It no longer stops on the kernel's text
  and waits for a power cycle. `update.warm_restart = off` in `/oos/system.conf` brings the wait back
  ([Updates and Going Back](wiki/Updates-and-Going-Back.md)).
