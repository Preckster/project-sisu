<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The list of towns

`towns.tsv` in this folder is data from [GeoNames](https://www.geonames.org/). It is not this project's work and it is not under the Mozilla Public License. GeoNames offers its data under the Creative Commons Attribution 4.0 International licence, https://creativecommons.org/licenses/by/4.0/, and the list is passed on here under that licence. The file carries no header of ours. This project claims nothing in the changes it made to the list.

`GeoNames-readme.txt` is GeoNames' own readme, unchanged, as it stood on the day below. It says which licence the data is under, and that it comes without warranty.

## Where it is from

Fetched on 2026-12-17 from https://download.geonames.org/export/dump/:

| File | SHA-256 of the file as fetched |
| --- | --- |
| `cities15000.zip` | `da7dae05e969538610ec7f3cae3f22261a59d38212af5415305d6cb2b6393562` |
| `admin1CodesASCII.txt` | `ba73af817b69f27cf741a8e5254bb602c5ddcf34e3c085cd71177d6e99d5acb9` |
| `countryInfo.txt` | `79f8f59ea01cbb40438bf1856dd6c2ff201f03f8fc72d0530b2646aaf603ef04` |
| `readme.txt`, kept here as `GeoNames-readme.txt` | `b1957379b6c1242c700c98ac9a8aa0a09f56c3c0a50ee72175527005f48ef2c5` |

GeoNames gathers its data from many sources and names them at https://www.geonames.org/datasources/.

## What was changed

Of each place only the name, the country, the region and the position are kept; some places are left out; and the file is in another form. `make-towns.py` in this folder makes the list from the fetched files, and says which places it leaves out.

- **Kept:** the name as GeoNames gives it, the position (latitude and longitude) as GeoNames gives it, the name of the country (from `countryInfo.txt`) and the name of the region (from `admin1CodesASCII.txt`, which may be empty). Nothing is changed by hand, and no name is changed or taken in another language; the only thing done to a name is that a space at either end of it is taken off (`countryInfo.txt` has one with a space at its end). A place whose status is disputed has the country that GeoNames gives it.
- **Left out:** of the 34,295 places of `cities15000.zip` on the day of the fetch, 2,574 are left out: 2,441 sections of a town (feature code `PPLX`), 9 places that are abandoned (`PPLQ`), 8 that are historical (`PPLH`), 5 that are destroyed (`PPLW`) and 1 that is religious (`PPLR`); and 110 that would read like a place with more people even with the region added. The list holds 31,721 places in 244 countries, in a file of 1,513,188 bytes.
- **Another form:** one place on each line, five columns separated by a tab (name, country, region, latitude, longitude), after two lines of comment, and the largest place first. The order follows the number of people that GeoNames gives, which is not kept.
- **No two rows read alike.** A row is shown as `name, country`. Where two places have the same name in the same country, each is shown as `name, region, country`. The window's tests hold the list to that.

## What a build carries

The licence page of every program that holds the list has the part "The list of towns" (`etc/about.hbs`). That part and this file must say the same. `docs/licences.md` has the rows for this folder. The window reads the list from this file at the build (`preck/shell/src/settings/towns.rs`): the file's bytes are inside the program, nothing is fetched by the build or by the browser, and finding a town sends nothing to anybody.

## Renewing the list

Fetch the files and the readme again, put the new day and the new SHA-256 values into the table above, and run the script:

```console
$ python3 preck/shell/data/towns/make-towns.py cities15000.zip admin1CodesASCII.txt countryInfo.txt preck/shell/data/towns/towns.tsv
```

Copy the new `readme.txt` over `GeoNames-readme.txt` unchanged, and put the figures that the script prints into "What was changed". If the readme no longer holds the sentence "This work is licensed under a Creative Commons Attribution 4.0 License", stop, and ask the team's legal counsel before anything is merged.

GeoNames says of its data: The Data is provided "as is" without warranty or any representation of accuracy, timeliness or completeness. GeoNames has nothing to do with this project and has not approved it.
