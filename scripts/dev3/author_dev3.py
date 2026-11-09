#!/usr/bin/env python3
"""Author eval/multihop-dev3.json (lane nc-dev3).

The set is a fictional coastal-survey town (Kalvsund) with ~60 people, their
organisations, boats and instruments. Every query is answerable only by walking
stored relations: a bridge memory links the named person to a middle entity and
a second (or third) memory states the middle's property. Answer strings occur in
exactly one memory, so they cannot be guessed from the question's own words.

Facts are hand-written per memory (no single sentence template); `shape` names
the (relation, question-pattern) pair a query exercises, so the checker can
count distinct chain shapes. Run: python3 scripts/dev3/author_dev3.py
"""
import json
from datetime import date

NOW = "2026-11-02T09:00:00Z"

# Entity type per name (person / organization / place / thing).
TYPES = {}

MEMS = []
QUERIES = []


def T(name, typ):
    TYPES[name] = typ
    return name


def M(key, day, content, rels=(), ents=(), kind="fact", tags=(), end=None):
    """One memory: relations are (source, predicate, target, exclusive) and
    ents are further mentions (name, type). `end` sets valid_to (half-open)."""
    MEMS.append(
        {
            "key": key,
            "day": day,
            "end": end,
            "content": content,
            "rels": [(s, p, o, bool(x)) for (s, p, o, x) in rels],
            "ents": list(ents),
            "kind": kind,
            "tags": list(tags),
        }
    )


def Q(q, cat, shape, expect, answers, note, absent=()):
    QUERIES.append(
        {
            "q": q,
            "category": cat,
            "shape": shape,
            "expect": list(expect),
            "expect_absent": list(absent),
            "answers": list(answers),
            "note": note,
        }
    )


TYPES.update(
    {
        "Kalvsund": "place",
        "Viksund": "place",
        "Österhamn": "place",
        "Norrvik": "place",
        "Skarvholm": "place",
        "Tallvik": "place",
        "Hamnvik": "place",
        "Björksta": "place",
        "Lerbäck": "place",
        "Mossbacka": "place",
        "Kalvøya": "place",
        "Gråsälen": "place",
        "Vindskär": "place",
        "Sundby": "place",
        "Kolmård": "place",
        "Rönnvik": "place",
        "Kalvsund Marine Institute": "organization",
        "Skarvholm Boat Works": "organization",
        "Nordhavn Hydrographic Survey": "organization",
        "Kalvsund Apotek": "organization",
        "Österhamn Rescue Service": "organization",
        "Tallvik Glassworks": "organization",
        "Vindkast Shipping": "organization",
        "Brännö Fish Co-op": "organization",
        "Kalvsund Chamber Orchestra": "organization",
        "Sälgen Botanical Garden": "organization",
        "Kolmård Lyceum": "organization",
        "Vättern Polytechnic": "organization",
        "Nordkust Maritime Academy": "organization",
        "Sänka Brewery": "organization",
        "Lyktan Publishing": "organization",
        "Rävhult Clinic": "organization",
        "Hallström & Sons Insurance": "organization",
        "Fjordlyckan Hotel": "organization",
        "Kalvsund Rowing Club": "organization",
        "Österhamn Sailmakers": "organization",
        "Morkullan Observatory": "organization",
        "Skogsbrynet Scout Group": "organization",
        "Kalvsund Ferry Line": "organization",
        "Vardö Print Works": "organization",
        "Saltkvarn Bakery": "organization",
        "Laxen Fish Hall": "organization",
        "Torvik Instrument Workshop": "organization",
        "Havsörn Diving School": "organization",
        "Sörgården Stables": "organization",
        "Norrsken Cinema": "organization",
        "Kajen Physiotherapy": "organization",
        "Byske Weaving Mill": "organization",
        "Halvorsen Cartography": "organization",
        "Stenkulla Quarry": "organization",
        "Örtagården Herb Farm": "organization",
    }
)

def person(name):
    if name not in TYPES:
        TYPES[name] = "person"
    return name


# --- cast: each person has one outgoing relation memory (rNN) and one
# property memory (aNN). Chains walk relation -> relation -> property. ---
person("Solveig Marchetti")
M("r01", "2025-01-14",
  "Solveig Marchetti has been mentored by Anselm Kirchner since her first survey season.",
  [("Solveig Marchetti", "mentored by", "Anselm Kirchner", False)], kind="fact", tags=("career",))
M("a01", "2024-11-03",
  "Solveig Marchetti took a post at the Skarvholm Boat Works drawing hull lines.",
  [("Solveig Marchetti", "works for", "Skarvholm Boat Works", True)], kind="fact", tags=("career",))

person("Anselm Kirchner")
M("r02", "2025-01-20",
  "Anselm Kirchner is the older brother of Tuva Bergqvist; they grew up on the outer skerries.",
  [("Anselm Kirchner", "is the older brother of", "Tuva Bergqvist", False)])
M("a02", "2025-01-21",
  "Anselm Kirchner tends the light on Gråsälen through the winter half of the year.",
  [("Anselm Kirchner", "keeps the light on", "Gråsälen", True)])

person("Tuva Bergqvist")
M("r03", "2025-02-06",
  "Tuva Bergqvist was apprenticed to Ilkka Saarinen for three seasons of spar making.",
  [("Tuva Bergqvist", "was apprenticed to", "Ilkka Saarinen", False)])
M("a03", "2025-02-07",
  "Tuva Bergqvist rents the top floor of a red house in Viksund.",
  [("Tuva Bergqvist", "lives in", "Viksund", True)], kind="event", tags=("home",))

person("Ilkka Saarinen")
M("r04", "2025-02-18",
  "Ilkka Saarinen shares a workshop with Mirela Osmani above the old chandlery.",
  [("Ilkka Saarinen", "shares a workshop with", "Mirela Osmani", False)])
M("a04", "2025-02-19",
  "Ilkka Saarinen plays an alto recorder in the winter consort.",
  [("Ilkka Saarinen", "plays", "alto recorder", True)], kind="preference")
TYPES["alto recorder"] = "thing"

person("Mirela Osmani")
M("r05", "2025-03-04",
  "Mirela Osmani delivers the early bread round to Hendrik Tas on Tuesdays.",
  [("Mirela Osmani", "delivers bread to", "Hendrik Tas", False)], kind="event")
M("a05", "2025-03-05",
  "Mirela Osmani dispenses at the Kalvsund Apotek four days a week.",
  [("Mirela Osmani", "works at", "Kalvsund Apotek", True)], kind="fact", tags=("career",))

person("Hendrik Tas")
M("r06", "2025-03-11",
  "Hendrik Tas has his hull and gear insured by Femke Tas, a broker in Österhamn.",
  [("Hendrik Tas", "is insured by", "Femke Tas", False)])
M("a06", "2025-03-12",
  "Hendrik Tas keeps four hives at the Örtagården Herb Farm.",
  [("Hendrik Tas", "keeps hives at", "Örtagården Herb Farm", True)], kind="fact")

person("Femke Tas")
M("r07", "2025-03-19",
  "Femke Tas bakes rye loaves for Bosse Ljunggren's harbour kiosk every Friday.",
  [("Femke Tas", "bakes for", "Bosse Ljunggren", False)])
M("a07", "2025-03-20",
  "Femke Tas runs the Saltkvarn Bakery with her cousin.",
  [("Femke Tas", "runs", "Saltkvarn Bakery", True)])

person("Bosse Ljunggren")
M("r08", "2025-03-27",
  "Bosse Ljunggren fishes the spring herring with Astrid Ljunggren out of the same boat.",
  [("Bosse Ljunggren", "fishes with", "Astrid Ljunggren", False)])
M("a08", "2025-03-28",
  "Bosse Ljunggren moors his ketch at Vindskär between trips.",
  [("Bosse Ljunggren", "moors at", "Vindskär", True)], kind="event")

person("Astrid Ljunggren")
M("r09", "2025-04-02",
  "Astrid Ljunggren has cared for Nikolas Weisz since his fall from the pier ladder.",
  [("Astrid Ljunggren", "cares for", "Nikolas Weisz", False)])
M("a09", "2025-04-03",
  "Astrid Ljunggren works nights at the Rävhult Clinic.",
  [("Astrid Ljunggren", "works at", "Rävhult Clinic", True)], kind="fact", tags=("career",))

person("Nikolas Weisz")
M("r10", "2025-04-09",
  "Nikolas Weisz prepares the harbour charts together with Émile Wyss.",
  [("Nikolas Weisz", "draws charts with", "Émile Wyss", False)])
M("a10", "2025-04-10",
  "Nikolas Weisz is on the payroll of Halvorsen Cartography in Norrvik.",
  [("Nikolas Weisz", "works for", "Halvorsen Cartography", True)])

person("Émile Wyss")
M("r11", "2025-04-17",
  "Émile Wyss translates the survey notes for Priya Ramanathan every winter.",
  [("Émile Wyss", "translates for", "Priya Ramanathan", False)])
M("a11", "2025-04-18",
  "Émile Wyss keeps a letterpress studio in Björksta.",
  [("Émile Wyss", "keeps a studio in", "Björksta", True)], kind="note")

person("Priya Ramanathan")
M("r12", "2025-04-24",
  "Priya Ramanathan sits on the same grant panel as Kavi Ramanathan.",
  [("Priya Ramanathan", "sits on a grant panel with", "Kavi Ramanathan", False)])
M("a12", "2025-04-25",
  "Priya Ramanathan analyses current data for Nordhavn Hydrographic Survey.",
  [("Priya Ramanathan", "works for", "Nordhavn Hydrographic Survey", True)], kind="fact", tags=("career",))

person("Kavi Ramanathan")
M("r13", "2025-05-02",
  "Kavi Ramanathan taught Liese Malan biology in her last school year.",
  [("Kavi Ramanathan", "taught", "Liese Malan", False)])
M("a13", "2025-05-03",
  "Kavi Ramanathan leads the Skogsbrynet Scout Group on weekend hikes.",
  [("Kavi Ramanathan", "leads", "Skogsbrynet Scout Group", True)])

person("Liese Malan")
M("r14", "2025-05-09",
  "Liese Malan is the aunt of Teodor Malan and taught him to row.",
  [("Liese Malan", "is the aunt of", "Teodor Malan", False)])
M("a14", "2025-05-10",
  "Liese Malan curates the Sälgen Botanical Garden's seed library.",
  [("Liese Malan", "curates", "Sälgen Botanical Garden", True)])

person("Teodor Malan")
M("r15", "2025-05-16",
  "Teodor Malan has lodged with Ingrid Solheim since he moved to the coast.",
  [("Teodor Malan", "lodges with", "Ingrid Solheim", False)])
M("a15", "2025-05-17",
  "Teodor Malan sails a Folkboat he named Nässla.",
  [("Teodor Malan", "sails", "Nässla", True)], kind="preference")
TYPES["Nässla"] = "thing"

person("Ingrid Solheim")
M("r16", "2025-05-23",
  "Ingrid Solheim trained Marek Doležal as a harbour pilot one winter.",
  [("Ingrid Solheim", "trained", "Marek Doležal", False)])
M("a16", "2025-05-24",
  "Ingrid Solheim keeps a flat in Hamnvik near the pilot station.",
  [("Ingrid Solheim", "lives in", "Hamnvik", True)], kind="fact")

person("Marek Doležal")
M("r17", "2025-05-30",
  "Marek Doležal is married to Sofija Doležal; the wedding was in Tallvik.",
  [("Marek Doležal", "is married to", "Sofija Doležal", False)])
M("a17", "2025-05-31",
  "Marek Doležal overhauls the engines of the Kalvsund Ferry Line fleet.",
  [("Marek Doležal", "works for", "Kalvsund Ferry Line", True)])

person("Sofija Doležal")
M("r18", "2025-06-06",
  "Sofija Doležal supervises Yara Benitez on the evening shift.",
  [("Sofija Doležal", "supervises", "Yara Benitez", False)])
M("a18", "2025-06-07",
  "Sofija Doležal runs the Kalvøya reading room and keeps it open through the summer.",
  [("Sofija Doležal", "runs", "Kalvøya reading room", True)], kind="fact")
TYPES["Kalvøya reading room"] = "thing"

person("Yara Benitez")
M("r19", "2025-06-13",
  "Yara Benitez shares the galley shift with Nelson Benitez on the fish hall boat.",
  [("Yara Benitez", "shares a galley shift with", "Nelson Benitez", False)])
M("a19", "2025-06-14",
  "Yara Benitez cooks at the Laxen Fish Hall on the north quay.",
  [("Yara Benitez", "cooks at", "Laxen Fish Hall", True)])

person("Nelson Benitez")
M("r20", "2025-06-20",
  "Nelson Benitez crews the dive boat for Ferran Quintero on weekends.",
  [("Nelson Benitez", "crews for", "Ferran Quintero", False)])
M("a20", "2025-06-21",
  "Nelson Benitez grew up in Mossbacka, two hours inland.",
  [("Nelson Benitez", "was born in", "Mossbacka", True)], kind="fact")

person("Ferran Quintero")
M("r21", "2025-06-27",
  "Ferran Quintero co-owns the dive school with Rosalind Achebe.",
  [("Ferran Quintero", "co-owns a business with", "Rosalind Achebe", False)])
M("a21", "2025-06-28",
  "Ferran Quintero teaches wreck courses for Havsörn Diving School.",
  [("Ferran Quintero", "teaches for", "Havsörn Diving School", True)])

person("Rosalind Achebe")
M("r22", "2025-07-04",
  "Rosalind Achebe reviews the outbreak reports that Chidi Achebe files from the coast.",
  [("Rosalind Achebe", "reviews the reports of", "Chidi Achebe", False)])
M("a22", "2025-07-05",
  "Rosalind Achebe holds a research post at the Kalvsund Marine Institute.",
  [("Rosalind Achebe", "works at", "Kalvsund Marine Institute", True)], kind="fact", tags=("career",))

person("Chidi Achebe")
M("r23", "2025-07-11",
  "Chidi Achebe shares the radio watch with Johanna Pihl on storm nights.",
  [("Chidi Achebe", "shares the radio watch with", "Johanna Pihl", False)])
M("a23", "2025-07-12",
  "Chidi Achebe keeps the transmitter running at Morkullan Observatory.",
  [("Chidi Achebe", "maintains equipment at", "Morkullan Observatory", True)])

person("Johanna Pihl")
M("r24", "2025-07-18",
  "Johanna Pihl fires glass in the same kiln as Valtteri Pihl.",
  [("Johanna Pihl", "shares a kiln with", "Valtteri Pihl", False)])
M("a24", "2025-07-19",
  "Johanna Pihl blows the lab glassware sold by Tallvik Glassworks.",
  [("Johanna Pihl", "works at", "Tallvik Glassworks", True)])

person("Valtteri Pihl")
M("r25", "2025-07-25",
  "Valtteri Pihl stitches canvas covers for Ewa Nowicka's press.",
  [("Valtteri Pihl", "stitches covers for", "Ewa Nowicka", False)])
M("a25", "2025-07-26",
  "Valtteri Pihl cuts and sews at Österhamn Sailmakers.",
  [("Valtteri Pihl", "works at", "Österhamn Sailmakers", True)])

person("Ewa Nowicka")
M("r26", "2025-08-01",
  "Ewa Nowicka prints the concert programmes for Tadeusz Nowicki.",
  [("Ewa Nowicka", "prints for", "Tadeusz Nowicki", False)])
M("a26", "2025-08-02",
  "Ewa Nowicka presses her editions in a barn outside Lerbäck.",
  [("Ewa Nowicka", "works from", "Lerbäck", True)], kind="note")

person("Tadeusz Nowicki")
M("r27", "2025-08-08",
  "Tadeusz Nowicki tunes the harpsichord that Ruth Amsler keeps in the chapel.",
  [("Tadeusz Nowicki", "tunes instruments for", "Ruth Amsler", False)])
M("a27", "2025-08-09",
  "Tadeusz Nowicki coxes the eight of the Kalvsund Rowing Club.",
  [("Tadeusz Nowicki", "coxes for", "Kalvsund Rowing Club", True)], kind="event")

person("Ruth Amsler")
M("r28", "2025-08-15",
  "Ruth Amsler restores the old instruments that Beat Amsler finds at auctions.",
  [("Ruth Amsler", "restores instruments for", "Beat Amsler", False)])
M("a28", "2025-08-16",
  "Ruth Amsler rents a bench at the Torvik Instrument Workshop.",
  [("Ruth Amsler", "works at", "Torvik Instrument Workshop", True)])

person("Beat Amsler")
M("r29", "2025-08-22",
  "Beat Amsler delivers cheese to Aino Kettunen's market stall.",
  [("Beat Amsler", "delivers cheese to", "Aino Kettunen", False)])
M("a29", "2025-08-23",
  "Beat Amsler sells at the Saturday market behind the Fjordlyckan Hotel.",
  [("Beat Amsler", "trades at", "Fjordlyckan Hotel", True)])

person("Aino Kettunen")
M("r30", "2025-08-29",
  "Aino Kettunen inspects the catch that Santeri Kettunen lands each morning.",
  [("Aino Kettunen", "inspects the catch of", "Santeri Kettunen", False)])
M("a30", "2025-08-30",
  "Aino Kettunen is stationed at the Brännö Fish Co-op weighing hall.",
  [("Aino Kettunen", "works at", "Brännö Fish Co-op", True)], kind="fact", tags=("career",))

person("Santeri Kettunen")
M("r31", "2025-09-05",
  "Santeri Kettunen boards with Marisol Cabrera through the winter months.",
  [("Santeri Kettunen", "boards with", "Marisol Cabrera", False)])
M("a31", "2025-09-06",
  "Santeri Kettunen stores his ladders and scaffolding in Sundby.",
  [("Santeri Kettunen", "keeps his gear in", "Sundby", True)])

person("Marisol Cabrera")
M("r32", "2025-09-12",
  "Marisol Cabrera buys the café's fish from Ove Lindblad every morning.",
  [("Marisol Cabrera", "buys from", "Ove Lindblad", False)])
M("a32", "2025-09-13",
  "Marisol Cabrera runs the Österhamn pier café at the end of the quay.",
  [("Marisol Cabrera", "runs", "Österhamn pier café", True)], kind="fact")
TYPES["Österhamn pier café"] = "thing"

person("Ove Lindblad")
M("r33", "2025-09-19",
  "Ove Lindblad is the brother-in-law of Selma Lindblad.",
  [("Ove Lindblad", "is the brother-in-law of", "Selma Lindblad", False)])
M("a33", "2025-09-20",
  "Ove Lindblad clears customs papers in Norrvik harbour.",
  [("Ove Lindblad", "is posted at", "Norrvik harbour", True)], kind="fact")
TYPES["Norrvik harbour"] = "thing"

person("Selma Lindblad")
M("r34", "2025-09-26",
  "Selma Lindblad keeps the books for Halvard Ekstrand's charter season.",
  [("Selma Lindblad", "keeps the books for", "Halvard Ekstrand", False)])
M("a34", "2025-09-27",
  "Selma Lindblad audits the accounts of the Sänka Brewery.",
  [("Selma Lindblad", "audits", "Sänka Brewery", True)])

person("Halvard Ekstrand")
M("r35", "2025-10-03",
  "Halvard Ekstrand sails ice convoys alongside Neža Kovač.",
  [("Halvard Ekstrand", "sails convoys with", "Neža Kovač", False)])
M("a35", "2025-10-04",
  "Halvard Ekstrand holds a master's ticket with Vindkast Shipping.",
  [("Halvard Ekstrand", "holds a ticket with", "Vindkast Shipping", True)])

person("Neža Kovač")
M("r36", "2025-10-10",
  "Neža Kovač has been engaged to Bojan Kovač since the spring.",
  [("Neža Kovač", "is engaged to", "Bojan Kovač", False)])
M("a36", "2025-10-11",
  "Neža Kovač runs the assay lab at Stenkulla Quarry.",
  [("Neža Kovač", "works at", "Stenkulla Quarry", True)])

person("Bojan Kovač")
M("r37", "2025-10-17",
  "Bojan Kovač forges the hinges and latches that Lore Valgaeren uses in her frames.",
  [("Bojan Kovač", "forges for", "Lore Valgaeren", False)])
M("a37", "2025-10-18",
  "Bojan Kovač keeps a coal forge in Rönnvik.",
  [("Bojan Kovač", "works from", "Rönnvik", True)], kind="note")

person("Lore Valgaeren")
M("r38", "2025-10-24",
  "Lore Valgaeren shares a studio with Stef Valgaeren above the bike shop.",
  [("Lore Valgaeren", "shares a studio with", "Stef Valgaeren", False)])
M("a38", "2025-10-25",
  "Lore Valgaeren keeps her loom at the Byske Weaving Mill.",
  [("Lore Valgaeren", "works at", "Byske Weaving Mill", True)])

person("Stef Valgaeren")
M("r39", "2025-10-31",
  "Stef Valgaeren repairs the bicycles of Ilse Vandermeer at cost.",
  [("Stef Valgaeren", "repairs bicycles for", "Ilse Vandermeer", False)])
M("a39", "2025-11-01",
  "Stef Valgaeren's workshop sits beside the bus stop in Hemmavid.",
  [("Stef Valgaeren", "works in", "Hemmavid", True)])

person("Ilse Vandermeer")
M("r40", "2025-11-07",
  "Ilse Vandermeer took over the ferry run from Arjen Vandermeer when he retired.",
  [("Ilse Vandermeer", "took over from", "Arjen Vandermeer", False)])
M("a40", "2025-11-08",
  "Ilse Vandermeer skippers the Österhamn Rescue Service launch.",
  [("Ilse Vandermeer", "skippers for", "Österhamn Rescue Service", True)])

person("Arjen Vandermeer")
M("r41", "2025-11-14",
  "Arjen Vandermeer taught Margot Feuerstein to read a sextant.",
  [("Arjen Vandermeer", "taught", "Margot Feuerstein", False)])
M("a41", "2025-11-15",
  "Arjen Vandermeer has retired to a cottage in Kalvøya.",
  [("Arjen Vandermeer", "retired to", "Kalvøya", True)], kind="event")

person("Margot Feuerstein")
M("r42", "2025-11-21",
  "Margot Feuerstein has mapped the cliffs with Tobias Feuerstein since 2023.",
  [("Margot Feuerstein", "maps with", "Tobias Feuerstein", False)])
M("a42", "2025-11-22",
  "Margot Feuerstein lectures in geology at Vättern Polytechnic.",
  [("Margot Feuerstein", "lectures at", "Vättern Polytechnic", True)], kind="fact", tags=("career",))

person("Tobias Feuerstein")
M("r42b", "2025-11-28",
  "Tobias Feuerstein grinds lenses for the glasses Kirsi Aalto prescribes.",
  [("Tobias Feuerstein", "grinds lenses for", "Kirsi Aalto", False)])
M("a42b", "2025-11-29",
  "Tobias Feuerstein projects the Sunday films at the Norrsken Cinema.",
  [("Tobias Feuerstein", "projects at", "Norrsken Cinema", True)], kind="event")

person("Kirsi Aalto")
M("r43", "2025-12-05",
  "Kirsi Aalto shares the on-call rota with Olavi Aalto at the clinic.",
  [("Kirsi Aalto", "shares an on-call rota with", "Olavi Aalto", False)])
M("a43", "2025-12-06",
  "Kirsi Aalto keeps two horses at Sörgården Stables.",
  [("Kirsi Aalto", "keeps horses at", "Sörgården Stables", True)], kind="preference")

person("Olavi Aalto")
M("r44", "2025-12-12",
  "Olavi Aalto has worked the saw line beside Nadezhda Belova for eleven years.",
  [("Olavi Aalto", "works beside", "Nadezhda Belova", False)])
M("a44", "2025-12-13",
  "Olavi Aalto sets and sharpens blades at the Sågbäck mill.",
  [("Olavi Aalto", "works at", "Sågbäck mill", True)])

person("Nadezhda Belova")
M("r45", "2025-12-19",
  "Nadezhda Belova tutors the daughter of Grigor Belov on Thursday evenings.",
  [("Nadezhda Belova", "tutors the daughter of", "Grigor Belov", False)])
M("a45", "2025-12-20",
  "Nadezhda Belova teaches mathematics at the Kolmård Lyceum.",
  [("Nadezhda Belova", "teaches at", "Kolmård Lyceum", True)], kind="fact", tags=("career",))

person("Grigor Belov")
M("r46", "2026-01-09",
  "Grigor Belov checks the concrete pours with Wanda Skrzypczak's brother.",
  [("Grigor Belov", "checks pours with", "Wanda Skrzypczak", False)])
M("a46", "2026-01-10",
  "Grigor Belov surveys the rebuild of the Ångholmen slip.",
  [("Grigor Belov", "surveys", "Ångholmen slip", True)])

person("Wanda Skrzypczak")
M("r47", "2026-01-16",
  "Wanda Skrzypczak sells her pots through Piotr Skrzypczak's shop.",
  [("Wanda Skrzypczak", "sells through", "Piotr Skrzypczak", False)])
M("a47", "2026-01-17",
  "Wanda Skrzypczak fires in the old brick kiln at Vikshamn Sawmill.",
  [("Wanda Skrzypczak", "fires at", "Vikshamn Sawmill", True)])

person("Piotr Skrzypczak")
M("r48", "2026-01-23",
  "Piotr Skrzypczak fitted the boiler for Solveig Marchetti's house.",
  [("Piotr Skrzypczak", "did the plumbing for", "Solveig Marchetti", False)])
M("a48", "2026-01-24",
  "Piotr Skrzypczak drives the heating van out of Ekbacken.",
  [("Piotr Skrzypczak", "is based in", "Ekbacken", True)], kind="fact")

person("Rebecka Holmgren")
M("r49", "2026-01-30",
  "Rebecka Holmgren rowed the coastal double with Måns Uggla two summers running.",
  [("Rebecka Holmgren", "rowed with", "Måns Uggla", False)])
M("a49", "2026-01-31",
  "Rebecka Holmgren keeps the back list of Lyktan Publishing in order.",
  [("Rebecka Holmgren", "works for", "Lyktan Publishing", True)])

person("Måns Uggla")
M("r50", "2026-02-06",
  "Måns Uggla coaches the juniors that Taavi Kivi ferries to regattas.",
  [("Måns Uggla", "coaches the juniors of", "Taavi Kivi", False)])
M("a50", "2026-02-07",
  "Måns Uggla keeps the boats of the Saltsjön Boat Club.",
  [("Måns Uggla", "maintains boats at", "Saltsjön Boat Club", True)])

person("Taavi Kivi")
M("r51", "2026-02-13",
  "Taavi Kivi reads the regatta proofs for Måns Uggla every February.",
  [("Taavi Kivi", "reads proofs for", "Måns Uggla", False)])
M("a51", "2026-02-14",
  "Taavi Kivi sets type at the Vardö Print Works.",
  [("Taavi Kivi", "works at", "Vardö Print Works", True)])

person("Elin Sørvik")
M("r52", "2026-02-20",
  "Elin Sørvik shares the lighthouse watch with Anselm Kirchner.",
  [("Elin Sørvik", "shares the watch with", "Anselm Kirchner", False)])
M("a52", "2026-02-21",
  "Elin Sørvik rents a cottage in Tjörnvik.",
  [("Elin Sørvik", "lives in", "Tjörnvik", True)])

person("Vidar Hassel")
M("r53", "2026-02-27",
  "Vidar Hassel buys rope and tar from Elin Sørvik's chandlery.",
  [("Vidar Hassel", "buys from", "Elin Sørvik", False)])
M("a53", "2026-02-28",
  "Vidar Hassel runs the smokehouse at Kvarnbo harbour.",
  [("Vidar Hassel", "runs the smokehouse at", "Kvarnbo harbour", True)])
TYPES["Kvarnbo harbour"] = "thing"

# --- 20 bridges whose manager changed inside the set (updated-chain) ---
UPDATED = [
    ("u01", "Solveig Marchetti", "Hendrik Tas", "Priya Ramanathan",
     "Until February 2026 Solveig Marchetti reported to Hendrik Tas as survey lead.",
     "2024-12-02", "2026-02-27",
     "Since the reorganisation Solveig Marchetti reports to Priya Ramanathan.", "2026-03-02"),
    ("u02", "Anselm Kirchner", "Bosse Ljunggren", "Ingrid Solheim",
     "Anselm Kirchner answered to Bosse Ljunggren for the winter maintenance contract.",
     "2025-01-05", "2026-01-15",
     "Anselm Kirchner answers to Ingrid Solheim since the pilot station took over.", "2026-01-20"),
    ("u03", "Tuva Bergqvist", "Mirela Osmani", "Marek Doležal",
     "Tuva Bergqvist used to report to Mirela Osmani at the pharmacy stores.",
     "2025-02-01", "2026-04-10",
     "Tuva Bergqvist reports to Marek Doležal in the ferry yard now.", "2026-04-14"),
    ("u04", "Ilkka Saarinen", "Femke Tas", "Måns Uggla",
     "Ilkka Saarinen was supervised by Femke Tas when the bakery ordered spars.",
     "2025-02-10", "2026-02-05",
     "Ilkka Saarinen is supervised by Måns Uggla these days.", "2026-02-09"),
    ("u05", "Mirela Osmani", "Astrid Ljunggren", "Selma Lindblad",
     "Mirela Osmani reported to Astrid Ljunggren during the night pharmacy rota.",
     "2025-03-01", "2026-05-22",
     "Mirela Osmani reports to Selma Lindblad after the merger.", "2026-05-26"),
    ("u06", "Hendrik Tas", "Nikolas Weisz", "Kirsi Aalto",
     "Hendrik Tas took his orders from Nikolas Weisz in the chart room.",
     "2025-03-08", "2026-06-03",
     "Hendrik Tas takes his orders from Kirsi Aalto since June 2026.", "2026-06-08"),
    ("u07", "Femke Tas", "Émile Wyss", "Tobias Feuerstein",
     "Femke Tas answered to Émile Wyss on the winter market committee.",
     "2025-03-15", "2026-03-20",
     "Femke Tas answers to Tobias Feuerstein on the same committee now.", "2026-03-24"),
    ("u08", "Bosse Ljunggren", "Priya Ramanathan", "Olavi Aalto",
     "Bosse Ljunggren was hired under Priya Ramanathan for the herring survey.",
     "2025-03-24", "2026-04-30",
     "Bosse Ljunggren is hired under Olavi Aalto for the sawmill runs.", "2026-05-04"),
    ("u09", "Astrid Ljunggren", "Kavi Ramanathan", "Nadezhda Belova",
     "Astrid Ljunggren reported to Kavi Ramanathan in the scouting year.",
     "2025-03-30", "2026-06-15",
     "Astrid Ljunggren reports to Nadezhda Belova since the school year ended.", "2026-06-19"),
    ("u10", "Nikolas Weisz", "Liese Malan", "Grigor Belov",
     "Nikolas Weisz answered to Liese Malan for the seed library survey.",
     "2025-04-06", "2026-07-01",
     "Nikolas Weisz answers to Grigor Belov on the slip rebuild.", "2026-07-06"),
    ("u11", "Ingrid Solheim", "Teodor Malan", "Wanda Skrzypczak",
     "Ingrid Solheim was overseen by Teodor Malan during the pilot trial.",
     "2025-05-20", "2026-02-12",
     "Ingrid Solheim is overseen by Wanda Skrzypczak for the kiln works.", "2026-02-17"),
    ("u12", "Marek Doležal", "Sofija Doležal", "Piotr Skrzypczak",
     "Marek Doležal reported to Sofija Doležal at the reading room depot.",
     "2025-05-28", "2026-08-05",
     "Marek Doležal reports to Piotr Skrzypczak at the heating works.", "2026-08-10"),
    ("u13", "Sofija Doležal", "Yara Benitez", "Rebecka Holmgren",
     "Sofija Doležal answered to Yara Benitez in the fish hall kitchen.",
     "2025-06-04", "2026-05-09",
     "Sofija Doležal answers to Rebecka Holmgren in the back list team.", "2026-05-13"),
    ("u14", "Yara Benitez", "Nelson Benitez", "Taavi Kivi",
     "Yara Benitez took orders from Nelson Benitez on the galley boat.",
     "2025-06-11", "2026-06-26",
     "Yara Benitez takes orders from Taavi Kivi since the print works order.", "2026-06-30"),
    ("u15", "Nelson Benitez", "Ferran Quintero", "Elin Sørvik",
     "Nelson Benitez reported to Ferran Quintero for the dive season.",
     "2025-06-18", "2026-07-14",
     "Nelson Benitez reports to Elin Sørvik for the chandlery deliveries.", "2026-07-18"),
    ("u16", "Ferran Quintero", "Rosalind Achebe", "Vidar Hassel",
     "Ferran Quintero was supervised by Rosalind Achebe during the outbreak survey.",
     "2025-06-25", "2026-08-19",
     "Ferran Quintero is supervised by Vidar Hassel at the smokehouse now.", "2026-08-24"),
    ("u17", "Chidi Achebe", "Johanna Pihl", "Måns Uggla",
     "Chidi Achebe answered to Johanna Pihl on the radio watch roster.",
     "2025-07-09", "2026-03-11",
     "Chidi Achebe answers to Måns Uggla for the regatta broadcasts.", "2026-03-16"),
    ("u18", "Johanna Pihl", "Valtteri Pihl", "Rebecka Holmgren",
     "Johanna Pihl reported to Valtteri Pihl in the sail loft.",
     "2025-07-16", "2026-04-02",
     "Johanna Pihl reports to Rebecka Holmgren for the glass catalogue.", "2026-04-07"),
    ("u19", "Valtteri Pihl", "Ewa Nowicka", "Taavi Kivi",
     "Valtteri Pihl took his orders from Ewa Nowicka at the press.",
     "2025-07-23", "2026-05-14",
     "Valtteri Pihl takes his orders from Taavi Kivi at the print works.", "2026-05-19"),
    ("u20", "Ewa Nowicka", "Tadeusz Nowicki", "Ruth Amsler",
     "Ewa Nowicka answered to Tadeusz Nowicki during the concert season.",
     "2025-07-30", "2026-06-05",
     "Ewa Nowicka answers to Ruth Amsler for the instrument plates.", "2026-06-10"),
]

for key, subj, old, new, old_text, old_from, old_to, new_text, new_from in UPDATED:
    M(key + "o", old_from, old_text,
      [(subj, "reports to", old, True)], end=old_to)
    M(key + "n", new_from, new_text,
      [(subj, "reports to", new, True)])

# --- two-hop: 45 queries, each on a different relation + question pattern ---
Q("Which skerry light does the person mentoring Solveig Marchetti keep?", "two-hop",
  "mentor->light", ["r01", "a02"], ["Gråsälen"],
  "r01 Solveig mentored by Anselm; a02 Anselm keeps the light on Gråsälen")
Q("In which village does Anselm Kirchner's sister live?", "two-hop",
  "sibling->residence", ["r02", "a03"], ["Viksund"],
  "r02 Anselm's sister Tuva; a03 Tuva lives in Viksund")
Q("Which instrument does the craftsman who trained Tuva Bergqvist play?", "two-hop",
  "apprentice->instrument", ["r03", "a04"], ["alto recorder"],
  "r03 Tuva apprenticed to Ilkka; a04 Ilkka plays alto recorder")
Q("Where does the pharmacist who shares Ilkka Saarinen's workshop dispense?", "two-hop",
  "co-tenant->workplace", ["r04", "a05"], ["Kalvsund Apotek"],
  "r04 Ilkka shares a workshop with Mirela; a05 Mirela at Kalvsund Apotek")
Q("At which farm does the man on Mirela Osmani's bread round keep his hives?", "two-hop",
  "bread-round->hives", ["r05", "a06"], ["Örtagården Herb Farm"],
  "r05 Mirela delivers to Hendrik; a06 Hendrik keeps hives at Örtagården")
Q("What bakery does the broker who insures Hendrik Tas run?", "two-hop",
  "insurer->bakery", ["r06", "a07"], ["Saltkvarn Bakery"],
  "r06 Hendrik insured by Femke; a07 Femke runs Saltkvarn Bakery")
Q("Which harbour does the harbour-kiosk keeper that Femke Tas bakes for moor in?", "two-hop",
  "customer->mooring", ["r07", "a08"], ["Vindskär"],
  "r07 Femke bakes for Bosse; a08 Bosse moors at Vindskär")
Q("Which clinic employs the nurse who fishes with Bosse Ljunggren?", "two-hop",
  "fishing-partner->clinic", ["r08", "a09"], ["Rävhult Clinic"],
  "r08 Bosse fishes with Astrid; a09 Astrid works at Rävhult Clinic")
Q("Which chart maker pays the nurse looking after Nikolas Weisz?", "two-hop",
  "carer->employer", ["r09", "a10"], ["Halvorsen Cartography"],
  "r09 Astrid cares for Nikolas; a10 Nikolas works for Halvorsen Cartography")
Q("In which town does the cartographer working beside Nikolas Weisz keep a letterpress?", "two-hop",
  "colleague->studio-town", ["r10", "a11"], ["Björksta"],
  "r10 Nikolas draws charts with Émile; a11 Émile keeps a studio in Björksta")
Q("For which survey company does the translator on Émile Wyss's crew analyse data?", "two-hop",
  "translator->employer", ["r11", "a12"], ["Nordhavn Hydrographic Survey"],
  "r11 Émile translates for Priya; a12 Priya works for Nordhavn")
Q("Which scout group does the fellow grant-panellist of Priya Ramanathan lead?", "two-hop",
  "panel-colleague->club", ["r12", "a13"], ["Skogsbrynet Scout Group"],
  "r12 Priya shares a panel with Kavi; a13 Kavi leads Skogsbrynet")
Q("Which garden does the biology teacher of Liese Malan curate?", "two-hop",
  "teacher->garden", ["r13", "a14"], ["Sälgen Botanical Garden"],
  "r13 Kavi taught Liese; a14 Kavi curates Sälgen Botanical Garden")
Q("What is the boat sailed by the nephew of Liese Malan called?", "two-hop",
  "aunt->boat", ["r14", "a15"], ["Nässla"],
  "r14 Liese is Teodor's aunt... a15 Teodor sails Nässla (chain inverted: r14 names Liese+Teodor)")
Q("Which town is home to the harbourmaster that Teodor Malan lodges with?", "two-hop",
  "landlord->town", ["r15", "a16"], ["Hamnvik"],
  "r15 Teodor lodges with Ingrid; a16 Ingrid lives in Hamnvik")
Q("Which ferry company does the pilot whom Ingrid Solheim trained work for?", "two-hop",
  "trainer->employer", ["r16", "a17"], ["Kalvsund Ferry Line"],
  "r16 Ingrid trained Marek; a17 Marek works for Kalvsund Ferry Line")
Q("Where does the woman married to Marek Doležal keep her reading room open?", "two-hop",
  "spouse->venue", ["r17", "a18"], ["Kalvøya reading room"],
  "r17 Marek married to Sofija; a18 Sofija runs the Kalvøya reading room")
Q("Which fish hall does the cook supervised by Sofija Doležal work in?", "two-hop",
  "supervisor->workplace", ["r18", "a19"], ["Laxen Fish Hall"],
  "r18 Sofija supervises Yara; a19 Yara cooks at Laxen Fish Hall")
Q("Where was the deckhand who shares Yara Benitez's galley shift born?", "two-hop",
  "shift-mate->birthplace", ["r19", "a20"], ["Mossbacka"],
  "r19 Yara shares the galley with Nelson; a20 Nelson born in Mossbacka")
Q("Which school does the diver Nelson Benitez crews for teach for?", "two-hop",
  "crew-boss->school", ["r20", "a21"], ["Havsörn Diving School"],
  "r20 Nelson crews for Ferran; a21 Ferran teaches for Havsörn")
Q("At which institute does Ferran Quintero's business partner hold a research post?", "two-hop",
  "partner->institute", ["r21", "a22"], ["Kalvsund Marine Institute"],
  "r21 Ferran co-owns with Rosalind; a22 Rosalind at Kalvsund Marine Institute")
Q("Where does the operator whose reports Rosalind Achebe reviews keep the transmitter?", "two-hop",
  "reviewer->station", ["r22", "a23"], ["Morkullan Observatory"],
  "r22 Rosalind reviews Chidi's reports; a23 Chidi at Morkullan Observatory")
Q("Which glassworks does the blower sharing Chidi Achebe's storm watch work at?", "two-hop",
  "watch-mate->glassworks", ["r23", "a24"], ["Tallvik Glassworks"],
  "r23 Chidi shares the watch with Johanna; a24 Johanna at Tallvik Glassworks")
Q("Where does the sailmaker who fires in Johanna Pihl's kiln work?", "two-hop",
  "kiln-mate->loft", ["r24", "a25"], ["Österhamn Sailmakers"],
  "r24 Johanna shares a kiln with Valtteri; a25 Valtteri at Österhamn Sailmakers")
Q("Which parish does the printer whose press covers Valtteri Pihl stitches work out of?", "two-hop",
  "stitch-client->parish", ["r25", "a26"], ["Lerbäck"],
  "r25 Valtteri stitches for Ewa; a26 Ewa presses in Lerbäck")
Q("Which rowing club does the cox that Ewa Nowicka prints for serve?", "two-hop",
  "print-client->club", ["r26", "a27"], ["Kalvsund Rowing Club"],
  "r26 Ewa prints for Tadeusz; a27 Tadeusz coxes Kalvsund Rowing Club")
Q("Which workshop does the restorer whose harpsichord Tadeusz Nowicki tunes rent a bench at?", "two-hop",
  "tuning-client->bench", ["r27", "a28"], ["Torvik Instrument Workshop"],
  "r27 Tadeusz tunes for Ruth; a28 Ruth rents a bench at Torvik")
Q("Behind which hotel does the cheese seller whose finds Ruth Amsler restores trade on Saturdays?", "two-hop",
  "find-source->market", ["r28", "a29"], ["Fjordlyckan Hotel"],
  "r28 Ruth restores for Beat; a29 Beat trades behind Fjordlyckan Hotel")
Q("At which co-op is the inspector on Beat Amsler's cheese round stationed?", "two-hop",
  "cheese-round->coop", ["r29", "a30"], ["Brännö Fish Co-op"],
  "r29 Beat delivers to Aino; a30 Aino at Brännö Fish Co-op")
Q("Where does the roofer whose catch Aino Kettunen inspects store his ladders?", "two-hop",
  "inspectee->gear", ["r30", "a31"], ["Sundby"],
  "r30 Aino inspects Santeri's catch; a31 Santeri keeps gear in Sundby")
Q("What is the name of the café run by the woman Santeri Kettunen boards with?", "two-hop",
  "landlady->cafe", ["r31", "a32"], ["Österhamn pier café"],
  "r31 Santeri boards with Marisol; a32 Marisol runs the Österhamn pier café")
Q("Where is the customs officer who supplies Marisol Cabrera's café posted?", "two-hop",
  "supplier->post", ["r32", "a33"], ["Norrvik harbour"],
  "r32 Marisol buys from Ove; a33 Ove posted at Norrvik harbour")
Q("Which brewery does the accountant related to Ove Lindblad audit?", "two-hop",
  "in-law->brewery", ["r33", "a34"], ["Sänka Brewery"],
  "r33 Ove is Selma's brother-in-law; a34 Selma audits Sänka Brewery")
Q("Which shipping line holds the ticket of the skipper whose books Selma Lindblad keeps?", "two-hop",
  "bookkeeping-client->line", ["r34", "a35"], ["Vindkast Shipping"],
  "r34 Selma keeps books for Halvard; a35 Halvard has a ticket with Vindkast Shipping")
Q("At which quarry does the chemist sailing convoys with Halvard Ekstrand run the lab?", "two-hop",
  "convoy-mate->quarry", ["r35", "a36"], ["Stenkulla Quarry"],
  "r35 Halvard sails with Neža; a36 Neža at Stenkulla Quarry")
Q("In which village does the blacksmith engaged to Neža Kovač keep his forge?", "two-hop",
  "fiance->forge", ["r36", "a37"], ["Rönnvik"],
  "r36 Neža engaged to Bojan; a37 Bojan forges in Rönnvik")
Q("Which mill houses the loom of the conservator whose frames Bojan Kovač forges?", "two-hop",
  "forge-client->mill", ["r37", "a38"], ["Byske Weaving Mill"],
  "r37 Bojan forges for Lore; a38 Lore at Byske Weaving Mill")
Q("Beside which village's bus stop does the mechanic sharing Lore Valgaeren's studio work?", "two-hop",
  "studio-mate->workshop", ["r38", "a39"], ["Hemmavid"],
  "r38 Lore shares a studio with Stef; a39 Stef's workshop in Hemmavid")
Q("Which rescue service does the ferrywoman whose bicycles Stef Valgaeren repairs skipper for?", "two-hop",
  "bike-client->service", ["r39", "a40"], ["Österhamn Rescue Service"],
  "r39 Stef repairs for Ilse; a40 Ilse skippers for Österhamn Rescue Service")
Q("Where does the geologist taught the sextant by Arjen Vandermeer lecture?", "two-hop",
  "pupil->lectures", ["r41", "a42"], ["Vättern Polytechnic"],
  "r41 Arjen taught Margot; a42 Margot lectures at Vättern Polytechnic")
Q("Where does the doctor whose lenses Tobias Feuerstein grinds keep her horses?", "two-hop",
  "lens-client->stables", ["r42b", "a43"], ["Sörgården Stables"],
  "r42b Tobias grinds for Kirsi; a43 Kirsi keeps horses at Sörgården Stables")
Q("Which mill does the sawyer sharing Kirsi Aalto's on-call rota work at?", "two-hop",
  "rota-mate->mill", ["r43", "a44"], ["Sågbäck mill"],
  "r43 Kirsi shares the rota with Olavi; a44 Olavi at Sågbäck mill")
Q("Which school employs the tutor working beside Olavi Aalto?", "two-hop",
  "bench-mate->school", ["r44", "a45"], ["Kolmård Lyceum"],
  "r44 Olavi works beside Nadezhda; a45 Nadezhda teaches at Kolmård Lyceum")
Q("What slip does the engineer whose daughter Nadezhda Belova tutors survey?", "two-hop",
  "tutee-parent->slip", ["r45", "a46"], ["Ångholmen slip"],
  "r45 Nadezhda tutors Grigor's daughter; a46 Grigor surveys Ångholmen slip")
Q("Whose kiln does the potter who checks pours with Grigor Belov fire in?", "two-hop",
  "pour-checker->kiln", ["r46", "a47"], ["Vikshamn Sawmill"],
  "r46 Grigor checks pours with Wanda; a47 Wanda fires at Vikshamn Sawmill")

ALIASES = {
    "Solveig Marchetti": ["Sol"],
    "Anselm Kirchner": ["Anse"],
    "Tuva Bergqvist": ["Tuv"],
    "Mirela Osmani": ["Mira"],
    "Nikolas Weisz": ["Niko"],
    "Femke Tas": ["Fem"],
    "Aino Kettunen": ["Ainu"],
    "Taavi Kivi": ["Tavi"],
    "Nadezhda Belova": ["Nadya"],
    "Bojan Kovač": ["Bojo"],
    "Rosalind Achebe": ["Roz"],
}

# --- three-hop: 35 queries, distinct relation pairs, mixed question frames ---
Q("In which village does the sister of the man who mentors Solveig Marchetti live?", "three-hop",
  "mentor-sister-residence", ["r01", "r02", "a03"], ["Viksund"],
  "Solveig -mentored by-> Anselm -brother of-> Tuva -> Viksund")
Q("What does the apprentice of Anselm Kirchner's brother play?", "three-hop",
  "brother-apprentice-instrument", ["r02", "r03", "a04"], ["alto recorder"],
  "Anselm -brother-> Tuva -apprenticed to-> Ilkka -> alto recorder")
Q("Where is the workshop partner of the man Tuva Bergqvist trained employed?", "three-hop",
  "trainee-partner-workplace", ["r03", "r04", "a05"], ["Kalvsund Apotek"],
  "Tuva -apprenticed to-> Ilkka -workshop-> Mirela -> Kalvsund Apotek")
Q("Which farm do the hives of the bread man of Ilkka Saarinen's workshop partner sit at?", "three-hop",
  "partner-round-farm", ["r04", "r05", "a06"], ["Örtagården Herb Farm"],
  "Ilkka -workshop-> Mirela -bread round-> Hendrik -> Örtagården")
Q("What does the insurer of the man on Mirela Osmani's bread round run?", "three-hop",
  "round-insurer-bakery", ["r05", "r06", "a07"], ["Saltkvarn Bakery"],
  "Mirela -delivers to-> Hendrik -insured by-> Femke -> Saltkvarn Bakery")
Q("Which harbour does the kiosk owner supplied by the broker of Hendrik Tas moor in?", "three-hop",
  "insured-broker-customer", ["r06", "r07", "a08"], ["Vindskär"],
  "Hendrik -insured by-> Femke -bakes for-> Bosse -> Vindskär")
Q("Which clinic does the nurse of the fisherman whom Femke Tas supplies work at?", "three-hop",
  "bake-client-fisher-clinic", ["r07", "r08", "a09"], ["Rävhult Clinic"],
  "Femke -bakes for-> Bosse -fishes with-> Astrid -> Rävhult Clinic")
Q("Who employs the patient that the fishing partner of Bosse Ljunggren looks after?", "three-hop",
  "fisher-carer-employer", ["r08", "r09", "a10"], ["Halvorsen Cartography"],
  "Bosse -fishes with-> Astrid -cares for-> Nikolas -> Halvorsen Cartography")
Q("In which town does the colleague of the man nursed by Astrid Ljunggren keep a studio?", "three-hop",
  "carer-colleague-town", ["r09", "r10", "a11"], ["Björksta"],
  "Astrid -cares for-> Nikolas -draws charts with-> Émile -> Björksta")
Q("Which survey firm does the grant panellist working with the translator of Nikolas Weisz work for?", "three-hop",
  "chart-colleague-priya-employer", ["r10", "r11", "a12"], ["Nordhavn Hydrographic Survey"],
  "Nikolas -charts with-> Émile -translates for-> Priya -> Nordhavn")
Q("Which scout group is led by the panellist sitting beside the translator Émile Wyss works with?", "three-hop",
  "translator-client-panel-club", ["r11", "r12", "a13"], ["Skogsbrynet Scout Group"],
  "Émile -translates for-> Priya -panel-> Kavi -> Skogsbrynet")
Q("Which garden does the teacher of the panellist Kavi Ramanathan's pupil curate?", "three-hop",
  "panel-pupil-garden", ["r12", "r13", "a14"], ["Sälgen Botanical Garden"],
  "Priya -panel-> Kavi -taught-> Liese -> Sälgen Botanical Garden")
Q("What is the boat of the nephew of the biology teacher who taught Liese Malan called?", "three-hop",
  "teacher-aunt-nephew-boat", ["r13", "r14", "a15"], ["Nässla"],
  "Kavi -taught-> Liese -aunt of-> Teodor -> Nässla")
Q("In which town does the lodger of the aunt of Teodor Malan live?", "three-hop",
  "aunt-lodger-town", ["r14", "r15", "a16"], ["Hamnvik"],
  "Liese -aunt of-> Teodor -lodges with-> Ingrid -> Hamnvik")
Q("Which ferry line does the pilot trained by the woman Teodor Malan lodges with work for?", "three-hop",
  "lodger-trainee-line", ["r15", "r16", "a17"], ["Kalvsund Ferry Line"],
  "Teodor -lodges with-> Ingrid -trained-> Marek -> Kalvsund Ferry Line")
Q("Where does the wife of the engine fitter trained by Ingrid Solheim keep the reading room?", "three-hop",
  "pilot-fitter-wife-room", ["r16", "r17", "a18"], ["Kalvøya reading room"],
  "Ingrid -trained-> Marek -married to-> Sofija -> Kalvøya reading room")
Q("Which fish hall does the cook supervised by the wife of Marek Doležal work in?", "three-hop",
  "fitter-wife-cook-hall", ["r17", "r18", "a19"], ["Laxen Fish Hall"],
  "Marek -married to-> Sofija -supervises-> Yara -> Laxen Fish Hall")
Q("Where was the galley partner of the cook that Sofija Doležal supervises born?", "three-hop",
  "supervisee-galley-birth", ["r18", "r19", "a20"], ["Mossbacka"],
  "Sofija -supervises-> Yara -galley-> Nelson -> Mossbacka")
Q("Which school does the dive boss of the deckhand sharing Yara Benitez's shift teach for?", "three-hop",
  "galley-crew-school", ["r19", "r20", "a21"], ["Havsörn Diving School"],
  "Yara -galley-> Nelson -crews for-> Ferran -> Havsörn Diving School")
Q("At which institute does the business partner of Nelson Benitez's dive boss hold a post?", "three-hop",
  "crew-owner-partner", ["r20", "r21", "a22"], ["Kalvsund Marine Institute"],
  "Nelson -crews for-> Ferran -co-owns-> Rosalind -> Kalvsund Marine Institute")
Q("Where does the operator whose reports the co-owner of Ferran Quintero's school reviews keep the transmitter?", "three-hop",
  "partner-review-report", ["r21", "r22", "a23"], ["Morkullan Observatory"],
  "Ferran -co-owns-> Rosalind -reviews-> Chidi -> Morkullan Observatory")
Q("Which glassworks does the storm-watch partner of the operator Rosalind Achebe reviews work at?", "three-hop",
  "review-watch-glass", ["r22", "r23", "a24"], ["Tallvik Glassworks"],
  "Rosalind -reviews-> Chidi -watch-> Johanna -> Tallvik Glassworks")
Q("Where does the sailmaker who fires in the kiln of Chidi Achebe's watch partner work?", "three-hop",
  "watch-kiln-sails", ["r23", "r24", "a25"], ["Österhamn Sailmakers"],
  "Chidi -watch-> Johanna -kiln-> Valtteri -> Österhamn Sailmakers")
Q("In which parish does the printer whose covers the kiln partner of Johanna Pihl stitches work?", "three-hop",
  "kiln-stitch-print", ["r24", "r25", "a26"], ["Lerbäck"],
  "Johanna -kiln-> Valtteri -stitches-> Ewa -> Lerbäck")
Q("Which club does the programme printer's client of the sailmaker Valtteri Pihl stitches for cox?", "three-hop",
  "stitch-print-cox", ["r25", "r26", "a27"], ["Kalvsund Rowing Club"],
  "Valtteri -stitches-> Ewa -prints-> Tadeusz -> Kalvsund Rowing Club")
Q("At which workshop does the restorer served by the printer of Ewa Nowicka's client rent a bench?", "three-hop",
  "print-tune-bench", ["r26", "r27", "a28"], ["Torvik Instrument Workshop"],
  "Ewa -prints-> Tadeusz -tunes-> Ruth -> Torvik Instrument Workshop")
Q("Which hotel's market does the cheese dealer whose auction finds Ruth Amsler's tuning client trade at?", "three-hop",
  "tune-restore-market", ["r27", "r28", "a29"], ["Fjordlyckan Hotel"],
  "Tadeusz -tunes-> Ruth -restores-> Beat -> Fjordlyckan Hotel")
Q("At which co-op is the woman who buys the cheese of Beat Amsler's restoration client stationed?", "three-hop",
  "restore-cheese-inspect", ["r28", "r29", "a30"], ["Brännö Fish Co-op"],
  "Ruth -restores-> Beat -delivers-> Aino -> Brännö Fish Co-op")
Q("Where does the roofer whose catch is inspected by the buyer of Beat Amsler's cheese keep his gear?", "three-hop",
  "cheese-inspect-roof", ["r29", "r30", "a31"], ["Sundby"],
  "Beat -delivers-> Aino -inspects-> Santeri -> Sundby")
Q("What café does the landlady of the roofer inspected by Aino Kettunen run?", "three-hop",
  "inspect-board-cafe", ["r30", "r31", "a32"], ["Österhamn pier café"],
  "Aino -inspects-> Santeri -boards-> Marisol -> Österhamn pier café")
Q("Where is the customs officer who supplies the landlady of Santeri Kettunen posted?", "three-hop",
  "board-cafe-customs", ["r31", "r32", "a33"], ["Norrvik harbour"],
  "Santeri -boards-> Marisol -buys-> Ove -> Norrvik harbour")
Q("Which brewery does the sister-in-law of the fish seller Marisol Cabrera buys from audit?", "three-hop",
  "buy-inlaw-audit", ["r32", "r33", "a34"], ["Sänka Brewery"],
  "Marisol -buys-> Ove -in-law-> Selma -> Sänka Brewery")
Q("Which shipping line does the skipper whose books Ove Lindblad's sister-in-law keeps hold a ticket with?", "three-hop",
  "inlaw-books-ticket", ["r33", "r34", "a35"], ["Vindkast Shipping"],
  "Ove -in-law-> Selma -keeps books-> Halvard -> Vindkast Shipping")
Q("At which quarry does the chemist sailing convoys with the client of Selma Lindblad run the lab?", "three-hop",
  "books-convoy-quarry", ["r34", "r35", "a36"], ["Stenkulla Quarry"],
  "Selma -books-> Halvard -convoy-> Neža -> Stenkulla Quarry")
Q("In which village does the fiancé of the chemist who sails convoys with Halvard Ekstrand keep his forge?", "three-hop",
  "convoy-fiance-forge", ["r35", "r36", "a37"], ["Rönnvik"],
  "Halvard -convoy-> Neža -engaged-> Bojan -> Rönnvik")

# --- updated-chain: 20 queries; the bridge (manager) changed inside the set ---
Q("Which survey company does the manager Solveig Marchetti reports to now work for?", "updated-chain",
  "new-manager-employer", ["u01n", "a12"], ["Nordhavn Hydrographic Survey"], "now Priya, was Hendrik", ["a06"])
Q("Where does the person Anselm Kirchner answers to these days live?", "updated-chain",
  "new-supervisor-residence", ["u02n", "a16"], ["Hamnvik"], "now Ingrid, was Bosse", ["a08"])
Q("Which ferry company employs the man Tuva Bergqvist currently reports to?", "updated-chain",
  "new-manager-employer-2", ["u03n", "a17"], ["Kalvsund Ferry Line"], "now Marek, was Mirela", ["a05"])
Q("Which club does the supervisor Ilkka Saarinen has now coach at?", "updated-chain",
  "new-supervisor-club", ["u04n", "a50"], ["Saltsjön Boat Club"], "now Måns, was Femke", ["a07"])
Q("Which brewery is audited by the accountant Mirela Osmani answers to since the merger?", "updated-chain",
  "new-manager-audit", ["u05n", "a34"], ["Sänka Brewery"], "now Selma, was Astrid", ["a09"])
Q("Where does the doctor whom Hendrik Tas takes orders from keep her horses?", "updated-chain",
  "new-boss-stables", ["u06n", "a43"], ["Sörgården Stables"], "now Kirsi, was Nikolas", ["a10"])
Q("Which cinema does the committee chief Femke Tas answers to now project at?", "updated-chain",
  "new-chair-cinema", ["u07n", "a42b"], ["Norrsken Cinema"], "now Tobias, was Émile", ["a11"])
Q("Which mill does the sawyer whom Bosse Ljunggren is now hired under work at?", "updated-chain",
  "new-hirer-mill", ["u08n", "a44"], ["Sågbäck mill"], "now Olavi, was Priya", ["a12"])
Q("Which school does the person Astrid Ljunggren reports to now teach at?", "updated-chain",
  "new-head-school", ["u09n", "a45"], ["Kolmård Lyceum"], "now Nadezhda, was Kavi", ["a13"])
Q("What slip does the engineer Nikolas Weisz answers to now survey?", "updated-chain",
  "new-lead-slip", ["u10n", "a46"], ["Ångholmen slip"], "now Grigor, was Liese", ["a14"])
Q("At which sawmill does the potter Ingrid Solheim is overseen by now fire?", "updated-chain",
  "new-overseer-kiln", ["u11n", "a47"], ["Vikshamn Sawmill"], "now Wanda, was Teodor", ["a15"])
Q("In which village is the heating contractor Marek Doležal reports to now based?", "updated-chain",
  "new-lead-base", ["u12n", "a48"], ["Ekbacken"], "now Piotr, was Sofija", ["a18"])
Q("Which publisher does the team lead Sofija Doležal answers to now work for?", "updated-chain",
  "new-lead-publisher", ["u13n", "a49"], ["Lyktan Publishing"], "now Rebecka, was Yara", ["a19"])
Q("Which print works does the man Yara Benitez takes orders from now work at?", "updated-chain",
  "new-principal-print", ["u14n", "a51"], ["Vardö Print Works"], "now Taavi, was Nelson", ["a20"])
Q("Where does the chandler Nelson Benitez reports to now live?", "updated-chain",
  "new-principal-town", ["u15n", "a52"], ["Tjörnvik"], "now Elin, was Ferran", ["a21"])
Q("At which harbour does the smokehouse boss Ferran Quintero is supervised by now work?", "updated-chain",
  "new-boss-harbour", ["u16n", "a53"], ["Kvarnbo harbour"], "now Vidar, was Rosalind", ["a22"])
Q("Which club does the coach Chidi Achebe answers to now maintain boats for?", "updated-chain",
  "new-coach-boats", ["u17n", "a50"], ["Saltsjön Boat Club"], "now Måns, was Johanna", ["a24"])
Q("Which publisher does the catalogue lead Johanna Pihl reports to now work for?", "updated-chain",
  "new-catalogue-publisher", ["u18n", "a49"], ["Lyktan Publishing"], "now Rebecka, was Valtteri", ["a25"])
Q("Which print works does the man Valtteri Pihl takes his orders from now work at?", "updated-chain",
  "new-orders-print", ["u19n", "a51"], ["Vardö Print Works"], "now Taavi, was Ewa", ["a26"])
Q("At which workshop does the restorer Ewa Nowicka answers to now rent a bench?", "updated-chain",
  "new-plate-restorer", ["u20n", "a28"], ["Torvik Instrument Workshop"], "now Ruth, was Tadeusz", ["a27"])

person("Dario Osmani")
M("r54", "2026-03-06",
  "Dario Osmani shares the delivery van with Mirela Osmani on the north route.",
  [("Dario Osmani", "shares a delivery van with", "Mirela Osmani", False)])
M("a54", "2026-03-07",
  "Dario Osmani parks the courier van overnight in Sågfors.",
  [("Dario Osmani", "parks overnight in", "Sågfors", True)], kind="fact")
TYPES["Sågfors"] = "place"

# --- distractor: 20 queries where a near-duplicate name/place is live ---
Q("At which farm does the boat owner whose hull broker is Femke Tas keep his hives?", "distractor",
  "surname-twin-hives", ["r06", "a06"], ["Örtagården Herb Farm"], "Tas twin: Hendrik asked, Femke near", ["a07"])
Q("Which harbour does the fisherman who crews with Astrid Ljunggren moor in?", "distractor",
  "surname-twin-mooring", ["r08", "a08"], ["Vindskär"], "Ljunggren twin", ["a09"])
Q("Which firm employs the chart maker who prepares charts alongside Émile Wyss?", "distractor",
  "one-edit-surname-employer", ["r10", "a10"], ["Halvorsen Cartography"], "Wyss/Weisz twin", ["a11"])
Q("For which survey company does the analyst sitting on Kavi Ramanathan's grant panel work?", "distractor",
  "surname-twin-survey", ["r12", "a12"], ["Nordhavn Hydrographic Survey"], "Ramanathan twin", ["a13"])
Q("Which garden does the curator who is Teodor Malan's aunt look after?", "distractor",
  "surname-twin-garden", ["r14", "a14"], ["Sälgen Botanical Garden"], "Malan twin", ["a15"])
Q("Which ferry operator does the engine fitter who married Sofija Doležal work for?", "distractor",
  "surname-twin-ferry", ["r17", "a17"], ["Kalvsund Ferry Line"], "Doležal twin", ["a18"])
Q("Which fish hall does the cook who shares Nelson Benitez's galley shift work at?", "distractor",
  "surname-twin-hall", ["r19", "a19"], ["Laxen Fish Hall"], "Benitez twin", ["a20"])
Q("Which glassworks does the glass blower who shares Valtteri Pihl's kiln work at?", "distractor",
  "surname-twin-glass", ["r24", "a24"], ["Tallvik Glassworks"], "Pihl twin", ["a25"])
Q("Where does the printer who produces Tadeusz Nowicki's programmes press her editions?", "distractor",
  "inflection-twin-press", ["r26", "a26"], ["Lerbäck"], "Nowicka/Nowicki twin", ["a27"])
Q("At which workshop does the restorer who buys through Beat Amsler rent a bench?", "distractor",
  "surname-twin-bench", ["r28", "a28"], ["Torvik Instrument Workshop"], "Amsler twin", ["a29"])
Q("Which co-op does the inspector who checks Santeri Kettunen's catch belong to?", "distractor",
  "surname-twin-coop", ["r30", "a30"], ["Brännö Fish Co-op"], "Kettunen twin", ["a31"])
Q("Where is the customs officer who is Selma Lindblad's brother-in-law posted?", "distractor",
  "surname-twin-customs", ["r33", "a33"], ["Norrvik harbour"], "Lindblad twin", ["a34"])
Q("At which quarry does the chemist engaged to Bojan Kovač run the lab?", "distractor",
  "surname-twin-quarry", ["r36", "a36"], ["Stenkulla Quarry"], "Kovač twin", ["a37"])
Q("Which mill houses the loom of the conservator who shares Stef Valgaeren's studio?", "distractor",
  "surname-twin-mill", ["r38", "a38"], ["Byske Weaving Mill"], "Valgaeren twin", ["a39"])
Q("Which rescue service does the ferry skipper who took over from Arjen Vandermeer work for?", "distractor",
  "surname-twin-rescue", ["r40", "a40"], ["Österhamn Rescue Service"], "Vandermeer twin", ["a41"])
Q("Where does the geologist who maps the cliffs with Tobias Feuerstein lecture?", "distractor",
  "surname-twin-lectures", ["r42", "a42"], ["Vättern Polytechnic"], "Feuerstein twin", ["a42b"])
Q("Where does the anaesthetist who shares Olavi Aalto's rota keep her horses?", "distractor",
  "surname-twin-horses", ["r43", "a43"], ["Sörgården Stables"], "Aalto twin", ["a44"])
Q("Which school employs the tutor who teaches Grigor Belov's daughter?", "distractor",
  "near-edit-surname-school", ["r45", "a45"], ["Kolmård Lyceum"], "Belova/Belov twin", ["a46"])
Q("Which sawmill does the potter who sells through Piotr Skrzypczak's shop fire at?", "distractor",
  "surname-twin-sawmill", ["r47", "a47"], ["Vikshamn Sawmill"], "Skrzypczak twin", ["a48"])
Q("Where does the courier who shares Mirela Osmani's delivery van park overnight?", "distractor",
  "surname-twin-van", ["r54", "a54"], ["Sågfors"], "Osmani twin", ["a05"])
# --- non-gold memories: context the store really holds (no answer strings) ---
M("n01", "2025-12-01",
  "The survey crew moved the tide gauge to the north quay after the November storm.", kind="observation")
M("n02", "2025-12-08",
  "Harbour meeting notes: the ferry timetable changes in March and the pilot station takes over the winter rota.",
  kind="note")
M("n03", "2026-01-13",
  "Frost kept the ferry tied up for two days; the rescue launch stood by at the pier.", kind="event")
M("n04", "2026-02-03",
  "Anselm Kirchner reported that the reflector in the lamp room cracked during the gale.", kind="observation")
M("n05", "2026-03-12",
  "The chamber orchestra moved its rehearsal into the school hall while the hotel ballroom was repainted.",
  kind="event")
M("n06", "2026-04-21",
  "Kavi Ramanathan's scouts cleared the path down to the old quarry gate.", kind="event")
M("n07", "2026-05-30",
  "The book boat's summer timetable was pinned up at the apotek door.", kind="note")
M("n08", "2026-07-08",
  "A wasp nest in the boathouse delayed the juniors' races by a week.", kind="event")
M("n09", "2026-09-02",
  "The ice season looks early; the harbourmaster asked the pilots to check their gear.", kind="note")
M("n10", "2026-10-14",
  "Someone left a crate of survey stakes on the pier; ask at the fish hall counter.", kind="observation")

TYPES.update(
    {
        "Hemmavid": "place",
        "Sågbäck mill": "organization",
        "Ångholmen slip": "place",
        "Vikshamn Sawmill": "organization",
        "Tjörnvik": "place",
        "Ekbacken": "place",
        "Saltsjön Boat Club": "organization",
        "Mossbacka": "place",
    }
)


def entity_obj(name):
    obj = {"name": name, "type": TYPES.get(name, "thing")}
    if name in ALIASES:
        obj["aliases"] = ALIASES[name]
    return obj


# Memories whose fact is stated only in prose (no agent-supplied relations):
# the hop must then come from mentions/heuristics, as in a real store.
PROSE = {
    "r02", "r05", "r08", "r11", "r14", "r17", "r20", "r23", "r26", "r29",
    "r32", "r35", "r38", "r41", "r44", "r47", "r50", "u03n", "u07n", "u11n",
    "a04", "a11", "a20", "a27", "a34", "a43", "a52", "a53",
}


def build():
    keys = [m["key"] for m in MEMS]
    assert len(keys) == len(set(keys)), "duplicate memory key"
    for m in MEMS:
        date.fromisoformat(m["day"])
        if m["end"]:
            assert date.fromisoformat(m["end"]) > date.fromisoformat(m["day"]), m["key"]
        for name in [n for (s, p, o, x) in m["rels"] for n in (s, o)] + [n for (n, t) in m["ents"]]:
            assert TYPES.get(name), f"{m['key']}: no type for {name}"
    by_key = {m["key"]: m for m in MEMS}
    cats = {}
    shapes = set()
    for q in QUERIES:
        cats[q["category"]] = cats.get(q["category"], 0) + 1
        shapes.add(q["shape"])
        assert len(q["expect"]) >= 2, q["q"]
        for k in q["expect"] + list(q["expect_absent"]):
            assert k in by_key, f"{q['q']}: missing gold {k}"
        # chain: consecutive golds must share a named entity
        for a, b in zip(q["expect"], q["expect"][1:]):
            names = {n for (s, p, o, x) in by_key[b]["rels"] for n in (s, o)}
            names |= {n for (n, t) in by_key[b]["ents"]}
            assert any(n.lower() in by_key[a]["content"].lower() for n in names), (
                f"{q['q']}: {a} shares no entity with {b}")
        last = by_key[q["expect"][-1]]
        for ans in q["answers"]:
            assert ans.lower() in last["content"].lower(), f"{q['q']}: answer not in {last['key']}"
            others = [m["key"] for m in MEMS if ans.lower() in m["content"].lower() and m["key"] != last["key"]]
            assert not others, f"{q['q']}: answer {ans} also in {others}"
        for ans in q["answers"]:
            assert ans.lower() not in q["q"].lower(), f"{q['q']}: answer leaked into question"
    print("categories:", cats, "shapes:", len(shapes), "memories:", len(MEMS))

    memories = []
    for m in sorted(MEMS, key=lambda m: (m["day"], m["key"])):
        rels = []
        seen = set()
        ents = []
        for (s, p, o, x) in m["rels"]:
            r = {
                "source": s,
                "predicate": p,
                "target": o,
                "fact": f"{s} {p} {o}",
                "exclusive": x,
                "valid_from": m["day"],
            }
            if m["end"]:
                r["valid_to"] = m["end"]
            rels.append(r)
            for n in (s, o):
                if n not in seen:
                    seen.add(n)
                    ents.append(entity_obj(n))
        for (n, t) in m["ents"]:
            TYPES.setdefault(n, t)
            if n not in seen:
                seen.add(n)
                ents.append(entity_obj(n))
        mem = {
            "key": m["key"],
            "content": m["content"],
            "kind": m["kind"],
            "tags": list(m["tags"]),
            "importance": 0.8 if "career" in m["tags"] else 0.6,
            "valid_from": m["day"],
            "entities": ents,
            "relations": rels,
        }
        if m["key"] in PROSE:
            mem["relations"] = []
        if m["end"]:
            mem["valid_to"] = m["end"]
        memories.append(mem)

    queries = []
    for q in QUERIES:
        item = {
            "q": q["q"],
            "category": q["category"],
            "shape": q["shape"],
            "expect": q["expect"],
            "answers": q["answers"],
            "k": 5,
            "note": q["note"],
        }
        if q["expect_absent"]:
            item["expect_absent"] = q["expect_absent"]
        queries.append(item)
    return {"now": NOW, "memories": memories, "queries": queries}


if __name__ == "__main__":
    out = build()
    path = "eval/multihop-dev3.json"
    with open(path, "w", encoding="utf-8") as f:
        json.dump(out, f, ensure_ascii=False, indent=1)
        f.write("\n")
    print("wrote", path, len(out["memories"]), "memories", len(out["queries"]), "queries")
