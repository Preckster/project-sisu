# Security policy

## Reporting a vulnerability

Please report security problems **privately**. Do not open a public issue, pull request or discussion for a vulnerability, because everything in this repository is public.

Use GitHub's private vulnerability reporting:

1. Go to the repository's **Security** tab.
2. Choose **Report a vulnerability**, or use the [direct link](https://github.com/preck-dev/project-sisu/security/advisories/new).
3. Describe the problem: what is affected, how to reproduce it, and what you think the impact is.

Only the repository owner, Preck.Dev, and the people they add to the report can see it.

## What to expect

Preck.Dev will read the report, ask for more detail if it is needed, and tell you what is decided. We follow the ideas in ISO/IEC 29147 and 30111 for receiving and handling vulnerability reports. We do not promise a fixed response time or a release date.

## Supported versions

Only the [newest release](https://github.com/preck-dev/project-sisu/releases/latest) gets security fixes. Older releases do not: a fix comes as a new release, not as a change to an old one, and the way to get it is to download the newest release. Reports about older releases and about code that is not released yet are still welcome.

## How fast we mean to be

When a fault of high or critical impact is public, in our code or in code that we build on, and a web page can reach it in a published build, our goal is a release that mends it within 3 days. **This is a goal for ourselves and not a promise.** What counts, and when the clock starts and stops, is in [`docs/security-releases.md`](docs/security-releases.md#the-goal).

## Scope

This policy covers the code and documents in this repository. If a problem is in a dependency, such as Servo itself, please also report it to that project.
