# Parity report

`GOAL.md` is done when this report lists only differences that could not be fixed after three attempts. That is not the
case yet. The report is written at gate P4. Until then the evidence is in:

- [`KNOWN_DIFFERENCES.md`](KNOWN_DIFFERENCES.md): every known way in which Melon differs from Beta, and what was never tested
- [`SWARM_AUDIT.md`](SWARM_AUDIT.md): what is ported, class by class, with ranked gaps and harness results
- the output of `python tools/parity.py`, which runs every harness against the real jar
- the results table in the [README](../README.md#same-as-beta), with the commit of each result in the source

The report of the first prototype is in [`history/`](history/P4_PARITY_REPORT_2026-12-16.md).
