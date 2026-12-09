# A privacy-first web browser on a fork of Servo

This project is a general-use web browser built on a fork of the [Servo](https://servo.org/) engine, with every part of the stack written in Rust. It is made by Preck.Dev for people who put privacy and security first.

## Credit to Servo

This repository is a GitHub fork of [Servo](https://github.com/servo/servo). The engine is the work of the [Servo project](https://servo.org/) and its contributors, and we are grateful to them. This project is not part of Servo and is not endorsed by it.

What sets it apart from Chromium-based browsers:

- **Independence:** an engine controlled by neither Google nor Mozilla.
- **Memory safety:** a Rust core, which removes a whole class of security bugs from the engine's own code.
- **A new-engine story:** something no Chromium reskin can claim.

## Status

**There is nothing of ours to download, build or run yet.** The source tree is still Servo's, unchanged, as it was when this repository was forked from [servo/servo](https://github.com/servo/servo). The project's own work has not started, and no release has been made. What we have added so far is documents: this README, the [roadmap](ROADMAP.md) and the community files.

## The name is undecided

The browser does not have a name yet. The name used in the repository's address is a working codename only, and it is not the name of the product. The name, and the domain that goes with it, are still open questions in the [roadmap](ROADMAP.md).

## Roadmap

The plan, the phases, the engine choice and the project's commitments are in [ROADMAP.md](ROADMAP.md). The websites the browser aims to work on are listed in [compatibility-target-sites.csv](compatibility-target-sites.csv).

## Contributing

Contributions are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) first. Everyone taking part is expected to follow the [Code of Conduct](CODE_OF_CONDUCT.md). To report a security problem, follow [SECURITY.md](SECURITY.md) and do not open a public issue.

## Who maintains this repository

The person who created this repository is somewhat technically challenged. Until someone capable can take over, the repository is managed mainly by AI agents. They write most of the code and documentation, and they review, test and merge pull requests, including pull requests from outside contributors. The owner sets the direction and makes the decisions that only the owner can make. If you are able and willing to help maintain the project, please say so in an issue.

## Licence

All of the project's code is under the [Mozilla Public License 2.0](LICENSE), the same licence as Servo. Every new file of ours carries a Preck.Dev copyright notice, which the licence forbids removing. Servo's existing files keep their own headers and notices.

The future name and logo stay with Preck.Dev as a trademark, so a fork must rename itself.
