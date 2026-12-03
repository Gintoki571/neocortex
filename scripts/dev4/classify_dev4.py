#!/usr/bin/env python3
"""Classify every haystack miss of eval/multihop-dev4.json (lane nc-dev4).

Input: the `examples/hay_diag ... --all` table for the 108k haystack copy. Each
query row carries the answer-in-context flag, and the `PERGOLD hay:` line gives
each gold memory's raw channel ranks inside the haystack (bm25 / vec / graph
top-2000 scans plus its fused memory rank and question cosine).

Classes (one per missed query, first match wins):
  answer-budget   the answers are missing from the rendered context although a
                  gold memory reached the top 10 (facts/entity-card budget)
  pool-loss       every gold sits outside all three channel pools (> 2000)
  name-collision a haystack fact (relation id <= 42571) in the rendered facts shares a
                  word with an entity of the query's gold memories (an exact name match
                  is counted separately); the haystack entity crowds or hijacks the card
  beam-miss       a non-final hop ranks past the semantic beam's KNN-100 window
  fusion-crowding the gold is top-10 in two or more channels and still loses
  ranking         inside the pools, outside the top k, no crowding
  write-side      assigned by hand from `entity`/`follow` checks (never here)

Usage: python3 scripts/dev4/classify_dev4.py <hay_diag_all.log> [eval/multihop-dev4.json]
"""
import collections
import json
import re
import sys

path = sys.argv[1]
SET = sys.argv[2] if len(sys.argv) > 2 else "eval/multihop-dev4.json"
HAY_MAX_REL = 42571  # the 108k haystack's last relation id; dev4 relations come after it
K = 5
data = json.load(open(SET, encoding="utf-8"))
mem = {m["key"]: m for m in data["memories"]}
# question -> every entity name its gold memories carry
gold_ents = {q["q"]: {e["name"] for k in q["expect"] for e in mem[k]["entities"]}
             for q in data["queries"]}
words = lambda name: set(name.lower().split())
rows = []
cur = None
for line in open(path, encoding="utf-8"):
    cols = line.rstrip("\n").split("\t")
    if len(cols) == 18 and cols[1] in ("two-hop", "three-hop", "updated-chain", "distractor"):
        cur = {
            "q": cols[0],
            "cat": cols[1],
            "hay_hit": float(cols[3]),
            "hay_ok": float(cols[3]) >= 0.999,
            "ctx": cols[17] == "true",
            "gold": [],
            "coll": [],
            "exact": [],
        }
        rows.append(cur)
    elif line.startswith("   REASONS hay:") and cur is not None and "facts=[" in line:
        mine = gold_ents.get(cur["q"], set())
        mine_words = set().union(*map(words, mine)) if mine else set()
        for m in re.finditer(r"(\d+)-(.+?)->(.+?)(?=; \d+-|\]$)", line.rstrip("\n")):
            if int(m.group(1)) > HAY_MAX_REL:
                continue
            for end in (m.group(2), m.group(3)):
                if words(end) & mine_words:
                    cur["coll"].append(f"{m.group(1)}:{end}")
                    if end in mine:
                        cur["exact"].append(f"{m.group(1)}:{end}")
    elif line.startswith("   PERGOLD hay:") and cur is not None and not cur["gold"]:
        for m in re.finditer(r"m\d+:bm(\S+) vec(\S+)\(([-\d.]+)\) gr(\S+) mem(\S+)",
                             line):
            num = lambda t: 10**9 if t.startswith(">") else int(t)
            cur["gold"].append(
                {"bm": num(m.group(1)), "vec": num(m.group(2)),
                 "gr": num(m.group(4)), "mem": num(m.group(5)),
                 "cos": float(m.group(3))})

print(f"queries in table: {len(rows)}, recall misses (a gold outside top-5): "
      f"{sum(1 for r in rows if not r['hay_ok'])}, acc misses (answer gone): "
      f"{sum(1 for r in rows if not r['ctx'])}")


def classify(r):
    g = r["gold"]
    if not g:
        return "ranking"
    if any(x["mem"] <= 10 for x in g) and not r["ctx"]:
        return "answer-budget"
    if all(x["bm"] > 2000 and x["vec"] > 2000 and x["gr"] > 2000 for x in g):
        return "pool-loss"
    if r["coll"]:
        return "name-collision"
    if len(g) > 1 and any(x["vec"] > 100 for x in g[:-1]):
        return "beam-miss"
    if any(sum(1 for v in (x["bm"], x["vec"], x["gr"]) if v <= 10) >= 2
           and x["mem"] > K for x in g):
        return "fusion-crowding"
    if any(min(x["bm"], x["vec"], x["gr"]) <= 2000 for x in g):
        return "ranking"
    return "pool-loss"


missed = [r for r in rows if not r["hay_ok"]]
grid = collections.Counter((r["cat"], classify(r)) for r in missed)
tot = collections.Counter(classify(r) for r in missed)
cats = collections.Counter(r["cat"] for r in missed)
print("misses per category:", dict(sorted(cats.items())))
print(f"{'class':16} {'two-hop':>8} {'three-hop':>10} {'updated':>8} {'distractor':>11} {'total':>6}")
for cls in ("answer-budget", "pool-loss", "name-collision", "beam-miss", "fusion-crowding", "ranking"):
    cells = [grid[(c, cls)] for c in ("two-hop", "three-hop", "updated-chain", "distractor")]
    if any(cells):
        print(f"{cls:16} {cells[0]:8} {cells[1]:10} {cells[2]:8} {cells[3]:11} {tot[cls]:6}")
print(f"haystack facts sharing a gold-entity word in the rendered facts: {sum(1 for r in missed if r['coll'])}"
      f"/{len(missed)} misses (exact name {sum(1 for r in missed if r['exact'])}); "
      f"all queries {sum(1 for r in rows if r['coll'])}/{len(rows)}")
print()
for r in sorted(missed, key=lambda r: (r["cat"], classify(r))):
    detail = " ".join(f"{x['cos']:.2f}:bm{x['bm']}/v{x['vec']}/g{x['gr']}/m{x['mem']}"
                      for x in r["gold"])
    print(f"{classify(r):16} {r['cat']:14} {r['q'][:66]:68} {detail} {' '.join(r['coll'][:3])}")
