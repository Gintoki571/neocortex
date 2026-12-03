#!/usr/bin/env python3
"""Validate eval/multihop-dev4.json (lane nc-dev4).

Checks the contract the set is written against:
  * every date parses and is a real calendar date; intervals are ordered and
    start before the set's `now`; memory keys and contents are unique;
  * every query names existing golds, two or more of them, and its category
    counts are two-hop 45 / three-hop 35 / updated-chain 20 / distractor 20;
  * the chain closes: each non-final gold names the next gold's subject, and
    every answer string occurs in the final gold and in no other memory, and
    never in the question itself (so the answer needs the chain);
  * `expect_absent` keys exist and their answer differs from the gold's;
  * at least 40 distinct chain shapes, no single question opener dominating;
  * 150-250 memories;
  * name collisions with the haystack entity list (NAMES): every person and at least 40% of
    places, organisations and things share a word with a haystack entity name, and 8-15 dev
    entities equal a haystack name exactly (an answer never does).

Exit code 1 on any failed check. Usage: python3 scripts/dev4/check_dev4.py [file]
"""
import collections
import json
import re
import sys
from datetime import date, datetime

PATH = sys.argv[1] if len(sys.argv) > 1 else "eval/multihop-dev4.json"
NAMES = sys.argv[2] if len(sys.argv) > 2 else "../tmp/hay-entity-names.txt"
CATS = {"two-hop": 45, "three-hop": 35, "updated-chain": 20, "distractor": 20}
errors = []


def bad(msg):
    errors.append(msg)


def parse_date(text, where):
    try:
        return date.fromisoformat(text)
    except (TypeError, ValueError):
        bad(f"{where}: '{text}' is not a YYYY-MM-DD date")
        return None


def collisions(mems, queries):
    hay = {l.strip().lower() for l in open(NAMES, encoding="utf-8") if l.strip()}
    words = {w for n in hay for w in n.split()}
    ents = {e["name"]: e["type"] for m in mems for e in m.get("entities", [])}
    shared = collections.Counter()
    total = collections.Counter()
    for n, t in ents.items():
        total[t] += 1
        shared[t] += any(w in words for w in n.lower().split())
    exact = sorted(n for n in ents if n.lower() in hay)
    for t in sorted(total):
        print(f"word-shared {t}: {shared[t]}/{total[t]} = {100 * shared[t] / total[t]:.0f}%")
    nonp = [t for t in total if t != "person"]
    pct = 100 * sum(shared[t] for t in nonp) / max(1, sum(total[t] for t in nonp))
    print(f"word-shared all: {sum(shared.values())}/{len(ents)} = {100 * sum(shared.values()) / len(ents):.0f}%"
          f"; non-person {pct:.0f}%; exact collisions {len(exact)}: {exact}")
    if shared["person"] < total["person"]:
        bad("a person shares no word with a haystack entity")
    if pct < 40:
        bad(f"only {pct:.0f}% of non-person entities share a haystack word, contract is 40%")
    if not 8 <= len(exact) <= 15:
        bad(f"{len(exact)} exact collisions, contract is 8-15")
    leaked = [a for q in queries for a in q.get("answers", []) if a.lower() in hay]
    if leaked:
        bad(f"answers equal a haystack entity: {leaked}")


def main():
    data = json.load(open(PATH, encoding="utf-8"))
    now_text = data.get("now", "")
    try:
        now = datetime.fromisoformat(now_text.replace("Z", "+00:00"))
    except ValueError:
        bad(f"now '{now_text}' is not an ISO instant")
        now = None
    mems = data.get("memories", [])
    queries = data.get("queries", [])
    if not 150 <= len(mems) <= 250:
        bad(f"{len(mems)} memories, contract is 150-250")

    by_key, contents = {}, {}
    for i, m in enumerate(mems):
        key = m.get("key", f"#{i}")
        if key in by_key:
            bad(f"duplicate memory key {key}")
        by_key[key] = m
        text = m.get("content", "")
        if not text:
            bad(f"{key}: empty content")
        folded = re.sub(r"\s+", " ", text.lower()).strip()
        if folded in contents:
            bad(f"{key}: identical content to {contents[folded]}")
        contents[folded] = key
        start = parse_date(m.get("valid_from"), f"{key}.valid_from")
        end = m.get("valid_to")
        end = parse_date(end, f"{key}.valid_to") if end else None
        if start and end and not start < end:
            bad(f"{key}: valid_to {end} not after valid_from {start}")
        if start and now and start > now.date():
            bad(f"{key}: valid_from {start} is after the set's now {now.date()}")
        ents = {e.get("name") for e in m.get("entities", [])}
        if not m.get("relations"):
            pass
        for r in m.get("relations", []):
            for side in (r.get("source"), r.get("target")):
                if side not in ents:
                    bad(f"{key}: relation side {side!r} missing from entities")
            if r.get("valid_from") != m.get("valid_from"):
                bad(f"{key}: relation valid_from differs from the memory's")
    dates = {m.get("valid_from") for m in mems}
    if len(dates) < 40:
        bad(f"only {len(dates)} distinct valid_from dates")

    cats = collections.Counter()
    shapes = set()
    openers = collections.Counter()
    for q in queries:
        text = q.get("q", "")
        cat = q.get("category", "")
        cats[cat] += 1
        if cat not in CATS:
            bad(f"unknown category {cat!r}")
        shapes.add(q.get("shape", ""))
        openers[" ".join(text.lower().split()[:3])] += 1
        expect = q.get("expect", [])
        if len(expect) < 2:
            bad(f"{text}: {len(expect)} golds, multi-hop needs 2+")
        for k in expect:
            if k not in by_key:
                bad(f"{text}: gold {k} does not exist")
        for k in q.get("expect_absent", []):
            if k not in by_key:
                bad(f"{text}: expect_absent {k} does not exist")
        answers = q.get("answers") or []
        if not answers:
            bad(f"{text}: no answers")
        if any(k not in by_key for k in expect):
            continue
        for a, b in zip(expect, expect[1:]):
            names = {e.get("name") for e in by_key[b].get("entities", [])}
            if not names:
                continue
            prev = by_key[a].get("content", "").lower()
            if not any(n and n.lower() in prev for n in names):
                bad(f"{text}: {a} shares no named entity with {b} (chain broken)")
        last = expect[-1]
        for ans in answers:
            if ans.lower() not in by_key[last]["content"].lower():
                bad(f"{text}: answer {ans!r} not in gold {last}")
            others = [m["key"] for m in mems
                      if ans.lower() in m["content"].lower() and m["key"] != last]
            if others:
                bad(f"{text}: answer {ans!r} also appears in {others}")
            if ans.lower() in text.lower():
                bad(f"{text}: answer {ans!r} leaks into the question")
        for k in q.get("expect_absent", []):
            if k in by_key and any(
                ans.lower() in by_key[k]["content"].lower() for ans in answers
            ):
                bad(f"{text}: expect_absent {k} contains the answer")

    for cat, want in CATS.items():
        if cats[cat] != want:
            bad(f"category {cat}: {cats[cat]} queries, contract is {want}")
    if len(shapes) < 40:
        bad(f"only {len(shapes)} distinct chain shapes, contract is 40+")
    top, top_n = openers.most_common(1)[0]
    if queries and top_n > len(queries) // 4:
        bad(f"question opener {top!r} starts {top_n}/{len(queries)} queries (one template)")

    collisions(mems, queries)
    print(f"{PATH}: {len(mems)} memories, {len(queries)} queries, {len(shapes)} shapes, "
          f"{len(dates)} dates, categories {dict(sorted(cats.items()))}")
    if errors:
        print(f"FAIL: {len(errors)} problem(s)")
        for e in errors:
            print("  -", e)
        return 1
    print("OK: all checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
