Changed:

- The Bandwidth test is no longer offered in the Analysers menu. It measures the rise time of the pulse source on the
  input, and the built-in generator's edge (about 8 ns) is far slower than the scope's own, so users read a number that
  says nothing about the scope. It stays for lab work: `:BANDwidth:STATe 1` over SCPI opens it, setups that hold it
  open it, and `docs/bandwidth-test.md` has the procedure with an external pulse generator. Identify stays in the menu.
