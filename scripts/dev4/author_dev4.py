#!/usr/bin/env python3
"""Author eval/multihop-dev4.json (lane nc-dev4) from eval/multihop-dev3.json.

dev3 names are all unique, so a 108k haystack never collides with them. dev4 keeps
every dev3 memory, chain, shape, category and answer slot, and renames the entities
into the haystack's own name space (a deterministic whole-word rewrite, fixed seed):
  * persons get a haystack first name + a rare haystack surname (a family keeps its
    surname; the three near-duplicate surname pairs stay within edit distance 2), so
    every person shares a word with haystack people; EXACT_PERSONS of them take an
    existing haystack full name (an exact entity collision);
  * places become "<haystack city> <suffix>", organisation/thing first words become
    haystack organisation prefixes; ~EXACT_OTHER non-answer entities collide exactly.
Answer entities never collide exactly, so a haystack memory cannot satisfy an answer.
An exact-collision person takes only a haystack person who shares no predicate family with
the dev4 person's own relations (nc-dev4b): same-name persons merge at ingest, and a newer
haystack fact on a shared exclusive predicate would end the gold fact, making the question
unanswerable by design. The haystack's families come from a read-only one-off query:
  python3 scripts/dev4/hay_preds.py lanes/tmp/nc-scale2/w10k-int8.db ../tmp/nc-dev4b/hay-person-preds.json
Usage: python3 scripts/dev4/author_dev4.py [hay-entity-names.txt [hay-person-preds.json]]
"""
import collections
import json
import random
import re
import sys

SRC = "eval/multihop-dev3.json"
OUT = "eval/multihop-dev4.json"
NAMES = sys.argv[1] if len(sys.argv) > 1 else "../tmp/hay-entity-names.txt"
PREDS = sys.argv[2] if len(sys.argv) > 2 else "../tmp/nc-dev4b/hay-person-preds.json"
SEED = 4
EXACT_PERSONS = 8
SINGLES = {"Kalvøya": "Tallinn", "Skarvholm Boat Works": "Meridian Registry"}  # non-answer entities
NEAR = [("Belova", "Belov"), ("Wyss", "Weisz"), ("Nowicka", "Nowicki")]
CITIES = ("Tokyo Milan Srinagar Kyiv Tirana Minsk Ottawa Chandigarh Adelaide Tunis Durban Montevideo "
          "Seoul Athens Ludhiana Vadodara Vienna Sapporo Zurich Johannesburg Berlin Vilnius Munich "
          "Honolulu Marseille Raipur Barcelona Stuttgart Toulouse Ankara Bern Santiago").split()
PLACE_SUFFIX = ["Landing", "Point", "Quay", "Sound", "Reach", "Haven", "Cove", "Strand"]


def lev(a, b):
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        cur = [i]
        for j, cb in enumerate(b, 1):
            cur.append(min(prev[j] + 1, cur[-1] + 1, prev[j - 1] + (ca != cb)))
        prev = cur
    return prev[-1]


def pools(path):
    hay = json.load(open(PREDS, encoding="utf-8"))
    names = [l.strip() for l in open(path, encoding="utf-8") if l.strip()]
    two = [tuple(n.split()) for n in names if len(n.split()) == 2]
    suffix = {w for w, c in collections.Counter(b for a, b in two).items() if c >= 8}
    pers = [(a, b) for a, b in two if b not in suffix]
    orgs = [(a, b) for a, b in two if b in suffix]
    first = collections.Counter(a for a, b in pers)
    sur = collections.Counter(b for a, b in pers)
    prefix = collections.Counter(a for a, b in orgs)
    return {
        "all": {n.lower() for n in names},
        "hay": hay["persons"],  # haystack person -> predicate families
        "surface": hay["surface"],  # predicate surface form -> family
        "pers": pers,
        "first": sorted(a for a, c in first.items() if c >= 10),
        "sur": sorted(b for b, c in sur.items() if 2 <= c <= 7),
        "prefix": sorted(a for a, c in prefix.items() if c >= 3 and a not in first),
        "cities": sorted(c for c in CITIES if c.lower() in {n.lower() for n in names}),
    }


def build_map(data, pool):
    rnd = random.Random(SEED)
    ents = {}
    for m in data["memories"]:
        for e in m["entities"]:
            ents[e["name"]] = e
    ans = {a for q in data["queries"] for a in q["answers"]}
    persons = [n for n, e in ents.items() if e["type"] == "person"]
    fam = collections.defaultdict(list)
    for n in persons:
        fam[n.split()[-1]].append(n)

    # surnames: one per old family; near-duplicate pairs within edit distance 2
    sur = list(pool["sur"])
    rnd.shuffle(sur)
    newsur = {}
    for a, b in NEAR:
        for x in sur:
            ys = [y for y in sur if y != x and lev(x, y) <= 2]
            if ys:
                newsur[a], newsur[b] = x, rnd.choice(ys)
                break
    used = set(newsur.values())
    for old in fam:
        if old not in newsur:
            newsur[old] = next(s for s in sur if s not in used)
            used.add(newsur[old])

    # first names: unique per person
    firsts = list(pool["first"])
    rnd.shuffle(firsts)
    near_people = {n for old in sum(NEAR, ()) for n in fam[old]}
    single = [fam[o][0] for o in fam if len(fam[o]) == 1 and fam[o][0] not in near_people]
    rnd.shuffle(single)
    fams = collections.defaultdict(set)  # entity -> predicate families of its relations
    for m in data["memories"]:
        for r in m.get("relations", []):
            f = pool["surface"].get(r["predicate"].lower(), r["predicate"].lower())
            fams[r["source"]].add(f)
            fams[r["target"]].add(f)

    def free(n):  # haystack persons sharing no predicate family with n
        return [p for p in pool["pers"] if " ".join(p) in pool["hay"] and fams[n].isdisjoint(pool["hay"][" ".join(p)])]

    exact = {}
    for n in [n for n in single if free(n)][:EXACT_PERSONS]:
        # a haystack person whose surname no other renamed family uses
        a, b = rnd.choice([p for p in free(n) if p[1] not in used and p[0] not in exact.values()])
        exact[n] = f"{a} {b}"
        used.add(b)
        firsts = [f for f in firsts if f != a]
    mapping = dict(exact)
    for n in persons:
        if n not in mapping:
            sn = newsur[n.split()[-1]]
            f = next(f for f in reversed(firsts) if f"{f} {sn}".lower() not in pool["all"])
            firsts.remove(f)
            mapping[n] = f"{f} {sn}"
    for n in persons:  # first names and surnames alone (dev3 notes) follow the full name
        mapping.setdefault(n.split()[0], mapping[n].split()[0])
        mapping.setdefault(n.split()[-1], mapping[n].split()[-1])
    for n in persons:  # nickname = first three letters of the new first name
        for al in ents[n].get("aliases", []):
            mapping[al] = mapping[n].split()[0][:3]

    # non-person: whole-name overrides, places -> city + suffix, first word -> org prefix / city
    others = [n for n, e in ents.items() if e["type"] != "person"]
    for k, v in SINGLES.items():
        assert k in ents and k not in ans, k
        mapping[k] = v
    cities, prefixes = [c for c in pool["cities"] if c != "Tallinn"], list(pool["prefix"])
    rnd.shuffle(cities)
    rnd.shuffle(prefixes)
    skip = set(SINGLES)
    # old first word -> new word, shared by every entity that starts with it
    word = {"Kalvøya": "Tallinn"}
    for n in sorted(others):
        if n in skip or n in mapping:
            continue
        w = n.split()[0]
        if w in word or rnd.random() > 0.7:
            continue
        orgish = any(ents[o]["type"] == "organization" and o.split()[0] == w for o in others)
        word[w] = prefixes.pop() if orgish else cities.pop()
    for n in others:
        if n in skip or n in mapping:
            continue
        w, *rest = n.split()
        if w in word:
            mapping[n] = " ".join([word[w]] + (rest or [rnd.choice(PLACE_SUFFIX)]))
        elif not rest and ents[n]["type"] == "place" and rnd.random() < 0.7:
            mapping[n] = f"{cities.pop()} {rnd.choice(PLACE_SUFFIX)}"
    # old first words alone (e.g. the town name in prose) follow their entities
    for w, new in word.items():
        mapping.setdefault(w, new)
    return mapping, ents, ans, set(exact.values()) | set(SINGLES.values())


def rewrite(obj, rx, mapping):
    if isinstance(obj, str):
        return rx.sub(lambda m: mapping[m.group(0)], obj)
    if isinstance(obj, list):
        return [rewrite(x, rx, mapping) for x in obj]
    if isinstance(obj, dict):
        return {k: rewrite(v, rx, mapping) for k, v in obj.items()}
    return obj


def main():
    pool = pools(NAMES)
    data = json.load(open(SRC, encoding="utf-8"))
    mapping, ents, ans, exact = build_map(data, pool)
    keys = sorted(mapping, key=len, reverse=True)
    rx = re.compile(r"(?<!\w)(?:" + "|".join(map(re.escape, keys)) + r")(?!\w)")
    out = rewrite(data, rx, mapping)
    new = [mapping.get(n, n) for n in ents]
    assert len(set(new)) == len(new), "rename made two entities collide"
    clash = {n for n in new if n.lower() in pool["all"]} - exact
    assert not clash, f"unintended exact haystack collisions: {sorted(clash)}"
    assert not {mapping.get(a, a).lower() for a in ans} & pool["all"], "an answer collides exactly"
    json.dump(out, open(OUT, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    open(OUT, "a").write("\n")
    print(f"{OUT}: {len(mapping)} renames, {len(exact)} exact collisions")


if __name__ == "__main__":
    main()
