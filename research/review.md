# Acceptance review · 2026-12-29

Keep Majakka standalone as a reader experiment. A bookmark and notes
preserve an address equally well. The useful difference appears on the
second observation, when origin, old and proposed paths, disappearance
and competing recommendations are visible without editing notes.
There is no basis here for a new public naming protocol.

|Check|Status|Evidence|
|---|---|---|
|Cold invitation, duplicate titles, offline pin|Pass|make demo steps 1–4|
|Second curator, review, replay, delisting|Pass|steps 5–8 and tests/reader.rs|
|Populated legacy generation and outage|Simulated|step 9, synthetic old rows|
|Public pointer signature, floor and tampering|Pass|examples/pointer_control.rs|
|Ordinary site without Yhteys|Pass|step 10, empty child PATH|
|Atlas direct projection, Yhteys collection|Pass|research/specimens.md|
|Concurrent lock, interrupted write, malformed input|Pass|make check|
|Stable fmt, Clippy, tests, clean release build|Pass|make check release-build|
|Nix shell check and unprivileged Docker demo|Pass|README commands|
|Bash, Nushell and static directory escaping|Pass|README and scripts/test_directory.py|
|Public GET, mixed Atlas index, actual web content|Untested|docs/reader-probe.md|
|Hosted CI|Untested|workflow supplied only|

The main run starts with one selected file and zero publisher settings.
One additional source is selected later. Two manual binding decisions
create and replace the pin. One replay fails. Separate controls repeat
the initial pin and assume the public Atlas root out of band. Trust the
profile, source selection and file provenance locally. No verified
publisher-to-site association. Zero observed network operations during
lookup. Linux x86-64 seccomp killed a socket-opening control with SIGSYS
and would terminate the reader on socket, connect or send. Docker also
ran with --network none. No content retrieval tested.

## Transcript

    Empty invitation returned no match.
    One refresh found two Terminal Chat publishers.
    Inspected north and pinned /guide.
    Restarted without the file. Reachability unchecked.
    Inland disagreed. Original address retained.
    Review shows /guide → /new and a revised description.
    Accepted once. Replay blocked.
    Delisting survived truncation. Pin and history intact.
    Signed pointer differs from simulated old index. Outage distinct.
    Repeated from scratch with empty PATH and no Yhteys input.

make demo compares the structured transcript to research/demo.json.
The oracle in scripts/demo.py supplies expected addresses independently.

## Measured costs

make bench on Linux x86-64, Intel Core i7-7700K at 4.20 GHz nominal,
Rust 1.100.1 release, temporary profiles on tmpfs. Median of 21 sequential
warm filesystem runs including subprocess launch and JSON decoding,
one matching title and one alias. Shared machine, no CPU isolation.

|Entries|Search|Resolve|
|---:|---:|---:|
|100|1.008 ms|1.015 ms|
|10,000|25.478 ms|20.729 ms|

Both commands load the entire profile. Large result sets, many competing
titles and many pins can be much more expensive. These timings say
nothing about end-to-end network search.

## Challenge to the decision

The weakest link is obtaining the first snapshot. A normal reader cannot
count on access to the Atlas curator's show command. The tested export
discards much of what makes a directory trustworthy. If an Atlas or Clover
reader can demonstrate guarded, persistent contract-and-path choices
across sources, retire this CLI. The highest-value next experiment is a
single authorized read of a known index with independently checked
generation evidence, then offline native verification and comparison of
its live rows with the projection. No live access was attempted here.

All tracked files are new. No existing project files modified. No remote,
release, package publication, node access or public submission.
