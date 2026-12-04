Fixed:

- The VNC server no longer stops sending changes to a viewer after a few seconds. A desktop viewer that asked for
  changes had its request cleared by a ping every 20 s, so the picture came in bursts; the ping is gone for desktop
  viewers (the web page keeps its own), and a request stays open until the screen changes. A viewer that is quiet is
  no longer dropped after 60 s: the TCP connection says that it is gone (keep-alive probes). Four viewers instead of
  two, and a fifth on the port is told "Too many viewers" in the protocol instead of an empty close, so a quick
  connection check next to two viewers no longer fails. Host: tests of all of it; not yet seen on a unit.
