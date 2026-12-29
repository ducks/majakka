# Cold reader comparison · 2026-12-29

S = source inspection, R = ran locally, M = simulation, ? = untested.
Read columns as discover, separate twins, rename and restart, disagreement,
replacement, populated retired generation.

|Interface|Find|Twins|Offline name|Second source|Change|Rollover|
|---|---|---|---|---|---|---|
|Bookmark + notes|manual M|compare URLs M|text R|manual M|manual R|unknown M|
|Atlas UI|search S|inspect links S|?|one compiled index S|latest render S|silent S|
|atlasctl show|list R*|subject S|save JSON S|separate invocations S|external diff S|fixed build S|
|Yhteys|configured peers R|origin + payload S|reference S|collection R|lock S|outside model|
|Majakka target|file sync|source + origin|local pin|side by side|explicit diff|unknown or simulation|

Ran a temporary text file control from an empty list, added Chat A and
Chat B, wrote "chat B", replaced B with C, reopened and still saw chat B.
A browser bookmark can preserve that URL equally well. No browser launched.
To reproduce disagreement by hand append another curator's URL and compare
each refresh against both saved lines. Nothing labels a stale list for you.

*Ran only show's JSON projection on a synthetic in-memory state. UI needs
a node and deployed container, show also needs curator material. Neither
was accessed. No claims about the current network or clickable results.
Yhteys Cache started empty with two configured publisher identities and
endpoints from examples/aggregator/yhteys.toml. Mock sync with the public
v0 examples then render produced two distinct resources (Signal Notebook
and Kiln Index), with display locations. This requires prior publisher
configuration. Saving the cache and lock enables repeat builds. It does
not exercise discovery from a single invitation. See scripts/demo.py for
the independent cold start and research/demo.json for actual observations.
