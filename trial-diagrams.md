# Trial of diagram variants (temporary, removed before the pull request)

## A: wrapping width set

```mermaid
%%{init: {"flowchart": {"wrappingWidth": 400}}}%%
flowchart TB
    headless["preck-headless<br/>scripts and tests"]

    subgraph first["First process"]
        direction LR
        ui["Interface<br/>today: servoshell<br/>in review: our own window"]
        api["Servo embedding API"]
        services["Engine services<br/>network, storage, fonts, painting"]
        ui --> api --> services
    end

    subgraph content["Content process: one for each tab and site"]
        direction LR
        page["Page code<br/>scripts, layout and style"]
        seam["preck-js, the seam<br/>one set of names for two engines"]
        sm["SpiderMonkey, C++<br/>runs every page today"]
        boa["Boa and Wasmtime, Rust<br/>being built: runs tests, no pages yet"]
        page --> seam
        seam --> sm
        seam -.-> boa
    end

    headless -->|WebDriver| first
    first <-->|messages| content
```

## B: short lines

```mermaid
flowchart TB
    headless["preck-headless<br/>scripts, tests"]

    subgraph first["First process"]
        direction LR
        ui["Interface<br/>servoshell<br/>today"]
        api["Servo<br/>embedding<br/>API"]
        services["Network,<br/>storage, fonts,<br/>painting"]
        ui --> api --> services
    end

    subgraph content["Content process: one for each tab and site"]
        direction LR
        page["Page code<br/>scripts, layout,<br/>style"]
        seam["preck-js<br/>the seam"]
        sm["SpiderMonkey<br/>C++, runs every<br/>page today"]
        boa["Boa, Wasmtime<br/>Rust, being<br/>built"]
        page --> seam
        seam --> sm
        seam -.-> boa
    end

    headless -->|WebDriver| first
    first <-->|messages| content
```

## C: Markdown strings

```mermaid
flowchart TB
    headless["`**preck-headless**
    scripts and tests`"]

    subgraph first["First process"]
        direction LR
        ui["`**Interface**
        today: servoshell
        in review: our own window`"]
        api["`**Servo embedding API**`"]
        services["`**Engine services**
        network, storage, fonts, painting`"]
        ui --> api --> services
    end

    subgraph content["Content process: one for each tab and site"]
        direction LR
        page["`**Page code**
        scripts, layout and style`"]
        seam["`**preck-js**, the seam
        one set of names for two engines`"]
        sm["`**SpiderMonkey**, C++
        runs every page today`"]
        boa["`**Boa and Wasmtime**, Rust
        being built: runs tests, no pages yet`"]
        page --> seam
        seam --> sm
        seam -.-> boa
    end

    headless -->|WebDriver| first
    first <-->|messages| content
```

## D: one line each

```mermaid
flowchart TB
    headless["preck-headless: scripts and tests"]

    subgraph first["First process"]
        direction LR
        ui["Interface: servoshell today, our own window in review"]
        api["Servo embedding API"]
        services["Engine services: network, storage, fonts, painting"]
        ui --> api --> services
    end

    subgraph content["Content process: one for each tab and site"]
        direction LR
        page["Page code: scripts, layout and style"]
        seam["preck-js, the seam: one set of names for two engines"]
        sm["SpiderMonkey, C++: runs every page today"]
        boa["Boa and Wasmtime, Rust: being built, runs tests, no pages yet"]
        page --> seam
        seam --> sm
        seam -.-> boa
    end

    headless -->|WebDriver| first
    first <-->|messages| content
```
