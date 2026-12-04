#!/usr/bin/env python3
"""One-off for author_dev4.py (lane nc-dev4b): haystack person -> predicate families, read-only.

Usage: python3 scripts/dev4/hay_preds.py HAYSTACK.db OUT.json
A person's families are the group canonical of every relation touching it as src, dst or subj.
"surface" maps every predicate surface form (canonical, display, stored predicate_text) to its family.
"""
import json
import sqlite3
import sys

db = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True)
fam = {i: g for i, g in db.execute("select p.id, g.canonical from predicates p join predicates g on g.id = p.group_id")}
surface = {}
for pid, can, disp in db.execute("select id, canonical, display from predicates"):
    surface[can] = surface[disp.lower()] = fam[pid]
ent = {i: (n, t) for i, n, t in db.execute("select id, name, type from entities")}
persons = {}
for src, dst, subj, pid, txt in db.execute("select src, dst, subj, predicate_id, predicate_text from relations"):
    if txt:
        surface[txt.lower()] = fam[pid]
    for e in {src, dst, subj}:
        if e in ent and ent[e][1] == "person":
            persons.setdefault(ent[e][0], set()).add(fam[pid])
json.dump({"surface": surface, "persons": {k: sorted(v) for k, v in sorted(persons.items())}},
          open(sys.argv[2], "w", encoding="utf-8"), ensure_ascii=False, indent=0)
print(len(persons), "persons,", len(surface), "predicate surfaces")
