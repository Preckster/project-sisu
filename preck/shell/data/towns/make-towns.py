# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Makes the list of towns (`towns.tsv`) from the files that GeoNames offers for download.

Usage:

    python3 make-towns.py CITIES15000_ZIP ADMIN1_CODES_ASCII COUNTRY_INFO OUTPUT

`CITIES15000_ZIP` is `cities15000.zip`, `ADMIN1_CODES_ASCII` is `admin1CodesASCII.txt` and `COUNTRY_INFO` is
`countryInfo.txt`, all fetched from https://download.geonames.org/export/dump/ (README.md, beside this file, says
when, and gives the SHA-256 of each). The script reads these three files and nothing else, fetches nothing, and
writes `OUTPUT`. The window's build reads the result (`preck/shell/src/settings/towns.rs`).

What it does, which is what README.md and the licence page say it does:

* Of each place only the name, the country, the region and the position (latitude and longitude, as GeoNames
  gives them) are kept. The country and the region are written as names, which come from `countryInfo.txt` and
  `admin1CodesASCII.txt`. Nothing is changed by hand, and no name is changed or taken in another language; a space
  at either end of a name is taken off, which is all that is done to a name.
* Some places are left out. A section of a town (feature code PPLX), a place that is abandoned (PPLQ), historical
  (PPLH), destroyed (PPLW) or religious (PPLR) is not a town to choose. Of two places that would still read alike
  with their region added, the one with more people stays and the other is left out. The script says how many
  places it left out, and for which reason, on its standard error.
* No two rows read alike. A row reads `name, country`; where two places have the same name in the same country
  (compared with capital letters and small ones taken as the same), each of them reads `name, region, country`.
* The file is in another form: tab-separated, one place on each line, the largest first (by the number of people
  that GeoNames gives, which is not kept).

The first line of the file is a comment, and carries the notice that GeoNames' licence asks for.
"""

import sys
import zipfile
from collections import Counter, defaultdict
from dataclasses import dataclass

# The feature codes of GeoNames that are not a town to choose a place from.
LEFT_OUT_CODES = {
    "PPLX": "a section of a town",
    "PPLQ": "abandoned",
    "PPLH": "historical",
    "PPLW": "destroyed",
    "PPLR": "religious",
}

FIRST_LINE = (
    "# Towns: data from GeoNames (https://www.geonames.org/), changed. Licence: Creative Commons Attribution 4.0 "
    "International, https://creativecommons.org/licenses/by/4.0/ - see README.md beside this file."
)

COLUMNS = "name\tcountry\tregion\tlatitude\tlongitude"


@dataclass
class Place:
    name: str
    country: str
    region: str
    latitude: str
    longitude: str
    people: int
    geoname_id: int

    def shown(self, with_region: bool) -> str:
        parts = [self.name]
        if with_region and self.region:
            parts.append(self.region)
        parts.append(self.country)
        return ", ".join(parts)


def read_table(text: str) -> list[list[str]]:
    return [line.split("\t") for line in text.split("\n") if line and not line.startswith("#")]


def read_countries(path: str) -> dict[str, str]:
    with open(path, encoding="utf-8") as file:
        return {row[0]: row[4].strip() for row in read_table(file.read())}


def read_regions(path: str) -> dict[str, str]:
    with open(path, encoding="utf-8") as file:
        return {row[0]: row[2].strip() for row in read_table(file.read())}


def read_places(path: str, countries: dict[str, str], regions: dict[str, str]) -> tuple[list[Place], Counter[str]]:
    with zipfile.ZipFile(path) as archive:
        text = archive.read("cities15000.txt").decode("utf-8")
    places = []
    left_out: Counter[str] = Counter()
    for row in read_table(text):
        if len(row) != 19:
            raise SystemExit(f"a row of cities15000.txt has {len(row)} columns, and 19 were expected: {row[:2]}")
        geoname_id, name, _ascii_name, _other, latitude, longitude, _class, code, country_code, _cc2 = row[:10]
        name = name.strip()
        admin1 = row[10]
        people = int(row[14] or 0)
        if code in LEFT_OUT_CODES:
            left_out[f"{code}: {LEFT_OUT_CODES[code]}"] += 1
            continue
        country = countries.get(country_code)
        if country is None:
            raise SystemExit(f"no name for the country {country_code!r} of {name!r} in countryInfo.txt")
        if "\t" in name or name.startswith("#") or not name.strip():
            raise SystemExit(f"the name {name!r} cannot be written in the list")
        places.append(
            Place(
                name=name,
                country=country,
                region=regions.get(f"{country_code}.{admin1}", "") if admin1 else "",
                latitude=latitude,
                longitude=longitude,
                people=people,
                geoname_id=int(geoname_id),
            )
        )
    return places, left_out


def shown_rows(places: list[Place], left_out: Counter[str]) -> list[tuple[str, Place]]:
    """The places that stay, each with the name that it is shown under, which no other row has."""
    # The largest first, then by GeoNames' number, so that the same files always give the same list.
    places.sort(key=lambda place: (-place.people, place.geoname_id))
    by_name_and_country: dict[tuple[str, str], int] = Counter(
        (place.name.casefold(), place.country) for place in places
    )
    rows: list[tuple[str, Place]] = []
    seen: set[str] = set()
    for place in places:
        shown = place.shown(by_name_and_country[(place.name.casefold(), place.country)] > 1)
        if shown.casefold() in seen:
            # The same name, country and region as a place with more people, which came first.
            left_out["a place that reads like one with more people, with its region added"] += 1
            continue
        seen.add(shown.casefold())
        rows.append((shown, place))
    return rows


def write(path: str, rows: list[tuple[str, Place]]) -> None:
    with open(path, "w", encoding="utf-8", newline="\n") as file:
        file.write(FIRST_LINE + "\n")
        file.write("# " + COLUMNS + "\n")
        for _shown, place in rows:
            file.write(f"{place.name}\t{place.country}\t{place.region}\t{place.latitude}\t{place.longitude}\n")


def main(arguments: list[str]) -> int:
    if len(arguments) != 4:
        print(__doc__, file=sys.stderr)
        return 2
    cities, admin1, country_info, output = arguments
    countries = read_countries(country_info)
    regions = read_regions(admin1)
    places, left_out = read_places(cities, countries, regions)
    by_country: dict[str, list[Place]] = defaultdict(list)
    for place in places:
        by_country[place.country].append(place)
    rows = shown_rows(places, left_out)
    write(output, rows)
    print(f"{len(rows)} places written to {output}", file=sys.stderr)
    for reason, count in sorted(left_out.items()):
        print(f"  left out, {reason}: {count}", file=sys.stderr)
    print(f"  countries: {len(by_country)}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
