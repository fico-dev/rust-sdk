# Decision workspace workflow

A **workspace** holds a decision model, such as an optimization model, and
everything that runs it on the FICO® platform: its **builds** (pushed
versions of its code), its **environments** (a build and its configuration,
e.g. `production` and `staging`), its **runs** (an environment's build on an
input), and its **tests**. On this machine, a workspace is a directory with
a `workspace.yaml` manifest, and its local runs live in `.fico/runs/` in it.

## Rules

- **Existing models: the manifest first.** When the user asks to run their
  own model on the platform, change as little of its code as you can. Fit
  `workspace.yaml` to the model before you touch the code, and change the
  code only where the manifest cannot cover the gap. **Translate only what
  the model already produces**: its plots become assets, its summary values
  metrics, and its parameters options. Do not invent real ones: for anything
  missing, add a clearly labeled **placeholder** (a placeholder slider,
  metric or asset) that does not change how the model runs. See
  [Connecting an existing model](#connecting-an-existing-model). Steps 1 to 9
  describe a **new** workspace, and the rules below on metrics, visuals and
  options apply to new workspaces only.
- **Language**: Python, Java and binary workspaces. A binary workspace runs
  an executable, e.g. one built from Go, Rust or C++. For a new workspace,
  ask the user which language to use. For an existing model, use the
  model's language.
- **Solver**: ask the user which solver or modeling library to use (e.g.
  Pyomo, OR-Tools, HiGHS, SimPy, Gurobi, Xpress, CPLEX, AMPL, Hexaly,
  scikit-learn, Timefold, CVXPY and others).
- **Content format**: ask the user whether the workspace uses the
  **multi-file** format or the **JSON** format. Do not pick one for them.
  - **multi-file**: the input is a directory of files, e.g. CSV, and the
    output is files written to disk (solutions, `metrics.json` and
    `assets.json`), which `workspace.yaml` locates.
  - **JSON**: the input is one JSON document on stdin, and the output one
    JSON document on stdout.
- **Keep the model platform-agnostic**: the model is plain code that reads
  files or stdin, takes its options as command-line flags, and writes files
  or stdout. Everything platform-specific (the content format, where the
  input and output are, the metrics and assets files, the options and the
  build) belongs in `workspace.yaml`.
- **Avoid boilerplate**: add as little code to the model as you can. When it
  would take a lot of code to read the input and options and write the
  output, metrics and assets, use the FICO SDK of the model's language, if
  there is one:
  - **Rust**: the FICO Rust SDK, `fico-sdk`. Its `fico_sdk::decision::runtime`
    module reads the input and options (`load`), writes the output, metrics
    and assets (`write`), and logs (`log`), where local runs and the platform
    look for them (see Step 3).
  - **Python, Java, Go and others**: there is no FICO SDK yet, so write plain
    code: the standard library in Python (`argparse`, `json`, `csv`), and
    e.g. Gson or Jackson for JSON in Java.
  - A model that already reads and writes with a library keeps it: see
    [Existing input and output code](#existing-input-and-output-code).
- **Do not** add `input` or `output` options to `workspace.yaml`: runs
  supply the input and collect the output.
- **Metrics**: every new workspace writes metrics. A multi-file workspace
  writes them to the `metrics.json` that `workspace.yaml` names, as flat
  key-value pairs (no `metrics` wrapper), and a JSON workspace puts them
  under the `metrics` key of its output.
  - **Optimization** (MIP, LP, CP, heuristics): `status` (`optimal` |
    `suboptimal` | `infeasible` | `unbounded`) and `result_value` (the
    objective value).
  - **ML classifiers**: `accuracy`, `precision`, `recall`, `f1_score`,
    `roc_auc`, `log_loss` and the confusion matrix counts, not
    `status`/`result_value`.
  - **ML regression and forecasting**: `rmse`, `mae`, `r2` and domain
    metrics, not `status`/`result_value`.
  - **Simulation and rules engines**: domain metrics, such as throughput,
    utilization or queue length.
- **Visuals**: every new workspace includes at least one visual as an asset
  (see Step 4). Use Plotly for charts.
- **Maps**: show anything geographic (locations, routes, regions) as a
  **GeoJSON** asset (`schema: geojson`), NOT a Plotly map. Plotly map traces
  (`scattergeo`, `scattermap`, `scattermapbox`, `choropleth`,
  `choroplethmap`, `choroplethmapbox`, `densitymap`, `densitymapbox`) fetch
  basemaps from external servers, which the console's Content Security
  Policy blocks ("Failed to fetch ... violates the document's Content
  Security Policy").
- **Options**: every new workspace exposes its user-facing options in
  `workspace.yaml`. A workspace that uses a random seed exposes a
  `random_seed` option (`option_type: int`, not required, no default).
- **Never** delete, promote or overwrite anything on the platform without the
  user's confirmation.

---

## Connecting an existing model

When the user already has a model and wants to run it on the platform, **fit
the manifest to the code, not the code to the manifest**. Work through these
steps in order, and stop as soon as the model runs.

1. **Read the model first.** Find out how it gets its input (stdin, a
   directory, file names), where it writes its output (files, stdout), how
   it takes parameters (command-line flags, a config file, constants), what
   it prints and where, and, if it is compiled, how it is built (Maven,
   Gradle, `go build`, `cargo build`) and what the build produces.
2. **Pick the content format that matches what the model already does**,
   then confirm it with the user:
   - It reads and writes files on disk: `multi-file`.
   - It reads JSON on stdin and writes JSON to stdout: `json`.
3. **Fit `workspace.yaml` to the existing layout, with no code changes:**
   - `type` and `runtime`: `python` and `ghcr.io/nextmv-io/runtime/python:3.11`,
     `java` and `ghcr.io/nextmv-io/runtime/java:latest`, or `binary` and
     `ghcr.io/nextmv-io/runtime/default:latest`.
   - `files`: the model's existing files and directories. Globs such as
     `configs/*.json` work, a trailing `/` stands for everything in a
     directory, and a leading `!` leaves out the files a pattern matches.
     They must include the entrypoint: for Java, the jar the build produces
     (e.g. `target/my-model-1.0-jar-with-dependencies.jar`), and for a binary,
     the executable.
   - `execution.entrypoint`: the existing entrypoint, rather than renaming it,
     e.g. `./src/solve.py`, the jar the build already produces (run with
     `java -jar`), or the executable. The defaults are `./main.py`,
     `./main.jar` and `./main`.
   - `execution.cwd`: the working directory, if the model uses paths
     relative to a subdirectory. It only sets where the model runs: the
     entrypoint, `files` and the `multi-file` paths stay relative to the
     workspace's directory.
   - Python: `python.pip-requirements`, the existing `requirements.txt` or
     `pyproject.toml`.
   - Java: `pre-push`, the project's own build command (e.g. `mvn package`,
     `./gradlew shadowJar`).
   - Binary: `build.command` and `build.environment`, the command that builds
     a Linux ARM64 executable, e.g. `go build -o main .` with `GOOS: linux`
     and `GOARCH: arm64`. A push runs `build.command` directly, not through
     a shell, and then `pre-push` through a shell: use `pre-push` for a build
     that needs one, e.g. one that copies the executable into place.
   - `configuration.content.multi-file.input.path`: the directory the model
     already reads from, relative to the workspace's directory even when
     `execution.cwd` is set: e.g. `path: data` for a model that reads
     `data/orders.csv`, but `path: src/data` for one that runs in `src/`
     (`execution.cwd: src`) and reads `data/orders.csv`. **Do not move,
     rename or copy the model's data into an `inputs/` directory**, and do
     not change the paths in the code. Each run puts its input files in the
     directory `input.path` names, so the data directory need not be in
     `files`: a local run takes it from `input_dir`, e.g.
     `input_dir="my-workspace/data"`.
   - `configuration.content.multi-file.output.solutions`, `metrics` and
     `assets`: the paths the model already writes to, relative to the
     workspace's directory in the same way.
   - `configuration.options.items`: **only** the parameters the model
     already takes (command-line flags, config values it reads), with **the
     same names** (see [Options at runtime](#options-at-runtime)). A model
     that already parses those flags needs no code change. Do not turn
     hard-coded constants into options.
   - `configuration.options.format`: the flag style the model's parser
     already expects, e.g. `["--{{name}}", "{{value}}"]` for
     `--time_limit 60`, or `["--{{name}}={{value}}"]` for `--time_limit=60`.
     Do not change the model's parser to fit the platform.
   - Check it with `decision_manifest_validate(src="my-workspace")`.
4. **Make only the code changes the model needs to run**, where the manifest
   cannot cover the gap, e.g.:
   - Reading parameters from the command line, only if the model takes them
     in a way `options.format` cannot express (e.g. positional arguments or
     a config file), and the user wants them exposed.
   - JSON workspaces: keeping the logs off stdout, by pointing `sys.stdout`
     at stderr while the model runs (Python, see Step 3), or with
     `System.setOut(System.err)` (Java).
   - Java: if the build does not produce a runnable fat jar, adding the
     `maven-assembly-plugin` (`jar-with-dependencies`, with `mainClass` set)
     or the Gradle Shadow plugin: a build change, not a model change.

   Keep the solver logic and the data handling as they are. Do not
   restructure the project, rename files or convert the input or output
   formats unless the user asks. If running it would take a lot of new code,
   see the boilerplate rule in [Rules](#rules).
5. **Translate what the model already produces, nothing more:**
   - **Summary values to metrics.** If the model already computes or prints
     summary values (an objective, a status, KPIs, counts), write those same
     values to `metrics.json` (multi-file, as flat key-value pairs) or to the
     `metrics` key (JSON). Do not compute new ones.
   - **Plots to assets.** If the model already makes plots (matplotlib,
     Plotly, etc.), recreate those same plots from the same data as Plotly
     assets (GeoJSON for maps). Leave the model's own plot output in place.
     Do not design new charts.
   - **If the model has none of these, do not invent real ones.** Expose a
     placeholder instead (see below).
6. **Expose placeholders** for the options, metrics and visuals the model
   does not have, so that the user sees them in the console and knows where
   to add their own. Every placeholder is **visibly labeled as a
   placeholder** and **does not change how the model runs** (no change to
   the solver logic, the input or the real output). See
   [Placeholders for existing models](#placeholders-for-existing-models).
7. **Tell the user** what went into `workspace.yaml`, which code or build
   changes were needed and why, what was translated from the model's own
   output, and which placeholders were added and how to replace them.

### Existing input and output code

A model that already reads its input and writes its output with a library
keeps it: do not rewrite it in plain code. For the `nextmv` Python library
(`nextmv.load`, `nextmv.write`):

- `nextmv.Manifest.from_yaml` reads only an `app.yaml`, not a
  `workspace.yaml`. If the model loads its options that way, declare them in
  code instead, with `nextmv.Options` and `nextmv.Option`, keeping the names
  and defaults of `workspace.yaml`. It is the smallest change that works.
- In a multi-file workspace, `nextmv.write` writes to `outputs/solutions`,
  `outputs/metrics.json` and `outputs/assets.json` unless it is given a
  path: point `multi-file.output` at the files it writes. It nests the
  metrics under a `metrics` key, which the platform keeps: tell the user
  that their metrics show up nested.

### Placeholders for existing models

Add only the placeholders for what is missing: e.g. if the model already has
real metrics, add a placeholder asset but no placeholder metric. Use these
names, so that the placeholders stand out in the console.

| Placeholder | Name or label | What the user sees |
| --- | --- | --- |
| Option | `placeholder_slider`, display name "Placeholder slider" | A slider in the run options |
| Metric | `placeholder_metric` | A metric of the run |
| Asset | label "Placeholder asset" | A custom tab with a labeled placeholder chart |

**Placeholder option (`workspace.yaml`)**: declared, but the model does not
read it.

```yaml
  options:
    format: ["--{{name}}", "{{value}}"]  # The model's own flag style.
    items:
      - name: placeholder_slider
        option_type: int
        default: 5
        required: false
        description: Placeholder - not used by the model. Replace with a real parameter.
        additional_attributes:
          min: 0
          max: 10
          step: 1
        ui:
          control_type: slider
          display_name: Placeholder slider
```

A slider needs `min`, `max` and `step`. A run that sets the placeholder
passes it to the model as a flag in the `options.format` style (e.g.
`--placeholder_slider 7`). Check how the model parses its arguments: if it
rejects unknown flags (e.g. Python's `argparse` with `parse_args()`, or a
Java parser that exits on an unknown argument), tell the user that setting
the placeholder fails the run until they wire it up.

**Placeholder metric and asset, multi-file (no code changes).** Ship static
placeholder files with the workspace, and point the manifest's output paths
at them:

```
placeholders/
├── metrics.json
└── assets.json
```

`placeholders/metrics.json`:

```json
{"placeholder_metric": 0}
```

`placeholders/assets.json`:

```json
{
  "assets": [
    {
      "name": "Placeholder asset",
      "content_type": "json",
      "visual": {"schema": "plotly", "type": "custom-tab", "label": "Placeholder asset"},
      "content": [
        {
          "data": [{"type": "bar", "x": ["placeholder"], "y": [1]}],
          "layout": {
            "title": {"text": "Placeholder asset - replace with your model's visuals"}
          }
        }
      ]
    }
  ]
}
```

`workspace.yaml`:

```yaml
files:
  - src/              # The model's existing files.
  - placeholders/     # The placeholder metrics and assets.
configuration:
  content:
    format: multi-file
    multi-file:
      input:
        path: data          # The directory the model already reads from.
      output:
        solutions: results  # The directory the model already writes to.
        metrics: placeholders/metrics.json  # Placeholder - point at the model's metrics file once it writes one.
        assets: placeholders/assets.json    # Placeholder - point at the model's assets file once it writes one.
```

If the model already writes real metrics or assets, point that path at the
model's file, and use a placeholder file only for the missing one.

**Placeholder metric and asset, JSON format.** A JSON workspace reports its
metrics and assets in its output, so add them where the output is built, a
change that does not touch the solve:

```python
output["metrics"] = {"placeholder_metric": 0}  # Placeholder - replace with real KPIs.
output["assets"] = [placeholder_asset]          # Placeholder - the asset of placeholders/assets.json above.
```

```java
output.put("metrics", Map.of("placeholder_metric", 0)); // Placeholder - replace with real KPIs.
output.put("assets", List.of(placeholderAsset));          // Placeholder - the asset above.
```

---

## File structure

### Python

```
my-workspace/
├── workspace.yaml    # The manifest (required)
├── main.py           # Entry point
├── visuals.py        # Plotly visuals
├── pyproject.toml    # Pinned Python dependencies (or requirements.txt)
├── <inputs>          # See "Input layout" below
└── README.md         # Short description and usage
```

### Java

```
my-workspace/
├── workspace.yaml    # The manifest (required)
├── pom.xml           # Maven build, which produces ./main.jar
├── src/main/java/com/example/
│   ├── Main.java     # Entry point
│   └── Visuals.java  # Plotly visuals
├── <inputs>          # See "Input layout" below
└── README.md         # Short description and usage
```

### Binary (e.g. Go)

```
my-workspace/
├── workspace.yaml    # The manifest (required)
├── go.mod            # Pinned Go dependencies (Cargo.toml for Rust)
├── main.go           # Entry point, built into ./main
├── <inputs>          # See "Input layout" below
└── README.md         # Short description and usage
```

### Input layout

This layout is for **new** workspaces. An existing model keeps its data where
it is, and `input.path` points at that directory (see
[Connecting an existing model](#connecting-an-existing-model)).

- **Multi-file format**: the name of the input directory is up to you, as
  long as it matches `input.path` in `workspace.yaml` (`inputs` below):

  ```
  inputs/             # Default sample input (CSV files)
  ├── orders.csv
  └── vehicles.csv
  scenarios/          # 3-5 input directories of varying size or scenario
  ├── small/
  ├── medium/
  └── large/
  ```

- **JSON format**:

  ```
  input.json          # Default sample input
  inputs/             # 3-5 inputs of varying size or scenario
  ├── small.json
  ├── medium.json
  └── large.json
  ```

---

## Step 1: Create the workspace

Create the directory, then write a sample `workspace.yaml` into it with the
`decision_manifest_init` operation, for the language (`"python"`, `"java"`,
`"binary"`, or `"go"` for a binary workspace with a Go build) and the
content format (`"multi-file"` or `"json"`) the user chose:

```
fico_operation_destructive(name="decision_manifest_init",
                           arguments={"workspace_dir": "my-workspace", "manifest_type": "python",
                                      "content_format": "multi-file"})
fico_operation_destructive(name="decision_manifest_init",
                           arguments={"workspace_dir": "my-workspace", "manifest_type": "java",
                                      "content_format": "json"})
```

It never replaces a `workspace.yaml` unless `overwrite` is set. The run tools
register the workspace on this machine the first time they run it. Then edit
`workspace.yaml` to add the workspace's own options.

---

## Step 2: Write `workspace.yaml`

`workspace.yaml` holds everything platform-specific: the language and
runtime, the build, the content format, where the input is read from, where
the solutions, metrics and assets are written to, and the options.

### Language header

**Python:**

```yaml
type: python
runtime: ghcr.io/nextmv-io/runtime/python:3.11
python:
  pip-requirements: pyproject.toml # Can be a requirements.txt

files:
  - main.py
  - visuals.py

configuration:
  options:
    format: ["--{{name}}", "{{value}}"]  # How runs pass the options.
```

**Java:**

```yaml
type: java
runtime: ghcr.io/nextmv-io/runtime/java:latest

# Builds the jar before a push. Local runs do not run it.
pre-push: mvn package

files:
  - main.jar

configuration:
  options:
    format: ["--{{name}}", "{{value}}"]  # How runs pass the options.
```

**Binary (Go):**

```yaml
type: binary
runtime: ghcr.io/nextmv-io/runtime/default:latest

# Builds a Linux ARM64 executable before a push. Local runs do not run it.
build:
  command: go build -o main .
  environment:
    GOOS: linux
    GOARCH: arm64

files:
  - main

configuration:
  options:
    format: ["--{{name}}={{value}}"]  # Go's `flag` reads a bool only as --name=true.
```

For another compiled language, e.g. Rust, `build.command` builds a Linux
ARM64 executable the same way, and `execution.entrypoint` points at it if it
is not `./main`.

### Multi-file format

The input is a directory of files, e.g. CSV, and the output is files written
to disk. The `output` block locates the files the model writes, so that runs
collect them.

```yaml
configuration:
  content:
    format: multi-file
    multi-file:
      input:
        path: inputs                    # Directory the model reads its input files from
      output:
        solutions: outputs/solutions    # Directory the model writes its solution files to
        metrics: outputs/metrics.json   # File the model writes its metrics to
        assets: outputs/assets.json     # File the model writes its visual assets to
  options:
    format: ["--{{name}}", "{{value}}"]
    strict: true
    validation:
      enforce: all
    items:
      - name: my_option
        option_type: int
        default: 10
        required: true
        additional_attributes:
          min: 1
          max: 100
          step: 1
        ui:
          control_type: slider
          display_name: My Option
```

The paths in the model's code must match the paths declared here.

### JSON format

The input is one JSON document on stdin, and the output one JSON document on
stdout.

```yaml
configuration:
  content:
    format: json
  options:
    format: ["--{{name}}", "{{value}}"]
    strict: false
    items:
      - name: duration
        option_type: int
        default: 30
        description: How long the solver may run, in seconds.
        required: false
        ui:
          control_type: input
          display_name: Duration
```

### Random seed option

```yaml
- name: random_seed
  option_type: int
  required: false
  ui:
    control_type: input
    display_name: Random Seed (optional, for reproducibility)
```

### Option types

| `option_type` | Valid `control_type` values | Notes |
| --- | --- | --- |
| `string` | `input`, `select`, `multiselect` | Use `additional_attributes.values` for select |
| `int` | `input`, `slider` | Use `additional_attributes` for min/max/step |
| `float` | `input`, `slider` | Same as int |
| `bool` | `toggle` | No additional attributes needed |

### Options at runtime

A run passes the option values set on it to the entrypoint as command-line
arguments named after the options. `configuration.options.format` sets how:
each entry becomes one argument, with `{{name}}` replaced by the option's
name and `{{value}}` by its value, and arguments that end up empty are left
out (so a `bool` option with an empty value becomes a bare flag):

| `format` | Arguments for `my_option=20` |
| --- | --- |
| `["--{{name}}", "{{value}}"]` | `--my_option 20` |
| `["--{{name}}={{value}}"]` | `--my_option=20` |
| `["-{{name}}", "{{value}}"]` | `-my_option 20` |
| not set | the platform: `-my_option=20`; local runs: `-my_option 20` |

**Always set `format`**, so that the workspace gets the same arguments on
this machine and on the platform:

- New workspaces: `["--{{name}}", "{{value}}"]` (Python, Java), or
  `["--{{name}}={{value}}"]` for Go, whose `flag` package reads a `bool`
  only as `--name=true`.
- Existing models: the style that the model's parser already expects.

Runs pass only the options set on them, not the manifest's defaults, so the
defaults in the code must match the `default` values in `workspace.yaml`.
The Rust SDK's `load` reads the options in the manifest's format and applies
its defaults itself.

After every change, check the manifest:

```
decision_manifest_validate(src="my-workspace")
```

---

## Step 3: Write the entry point

### Python: parse the options

Declare each option with `argparse`, with the manifest's name, type and
default, in the `--name value` style of `options.format`:

```python
import argparse


def parse_options():
    parser = argparse.ArgumentParser(allow_abbrev=False)
    parser.add_argument("--duration", type=int, default=30,  # The default of workspace.yaml.
                        help="How long the solver may run, in seconds.")
    options, _ = parser.parse_known_args()
    return options
```

A `bool` option comes as text (`--verbose true`): parse it with
`type=lambda value: value.lower() == "true"`, not `type=bool`. Pass plain
values (e.g. `options.duration`) into the solver code.

### Python: multi-file format

Read the input files from the input directory, and write the output files to
the paths in `workspace.yaml`. Plain `print(...)` works for logs: a
multi-file workspace's stdout goes to the run's logs.

```python
import argparse
import csv
import json
import os

from visuals import build_chart

# Must match configuration.content.multi-file in workspace.yaml.
INPUT_DIR = "inputs"
SOLUTIONS_DIR = os.path.join("outputs", "solutions")
METRICS_FILE = os.path.join("outputs", "metrics.json")
ASSETS_FILE = os.path.join("outputs", "assets.json")


def parse_options():
    parser = argparse.ArgumentParser(allow_abbrev=False)
    parser.add_argument("--my_option", type=int, default=10)  # The default of workspace.yaml.
    options, _ = parser.parse_known_args()
    return options


def main():
    options = parse_options()

    with open(os.path.join(INPUT_DIR, "orders.csv"), newline="") as f:
        orders = list(csv.DictReader(f))

    print(f"Loaded {len(orders)} orders")

    results, objective, status = solve(orders, my_option=options.my_option)

    # Solution files.
    os.makedirs(SOLUTIONS_DIR, exist_ok=True)
    with open(os.path.join(SOLUTIONS_DIR, "results.csv"), "w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=[...])
        writer.writeheader()
        writer.writerows(results)

    # Metrics: flat key-value pairs, no wrapper.
    with open(METRICS_FILE, "w") as f:
        json.dump({"result_value": objective, "status": status}, f, indent=2)

    # Assets: the top level MUST be {"assets": [...]}.
    with open(ASSETS_FILE, "w") as f:
        json.dump({"assets": [build_chart(results, orders)]}, f)


if __name__ == "__main__":
    main()
```

### Python: JSON format

Read the input from stdin, and write one JSON document to stdout with the
`solution`, `metrics` and `assets` keys. stdout holds only the output, so
everything else goes to stderr: point `sys.stdout` at stderr while the model
runs, so that `print` and the solver's logs go there, and back right before
the output.

```python
import json
import sys

from visuals import build_chart


def main():
    stdout = sys.stdout
    sys.stdout = sys.stderr  # print and solver logs go to stderr.
    options = parse_options()  # The argparse parser above.

    data = json.load(sys.stdin)
    print(f"Loaded {len(data['orders'])} orders")

    solution, objective, status = solve(data, duration=options.duration)

    output = {
        "solution": solution,
        "metrics": {"result_value": objective, "status": status},
        "assets": [build_chart(solution, data)],
    }
    sys.stdout = stdout  # stdout again, for the output.
    json.dump(output, sys.stdout)


if __name__ == "__main__":
    main()
```

### Java: parse the options

Read the options from `args`, in the `--name value` style of
`options.format`, and keep the fallback defaults in step with
`workspace.yaml`:

```java
// Parses --name value, as options.format ["--{{name}}", "{{value}}"] passes them.
static Map<String, String> parseOptions(String[] args) {
  Map<String, String> opts = new HashMap<>();
  for (int i = 0; i + 1 < args.length; i += 2) {
    if (!args[i].startsWith("--")) {
      throw new IllegalArgumentException("unexpected argument: " + args[i]);
    }
    opts.put(args[i].substring(2), args[i + 1]);
  }
  return opts;
}

// In main():
Map<String, String> opts = parseOptions(args);
int myOption = Integer.parseInt(opts.getOrDefault("my_option", "10")); // The default of workspace.yaml.
```

### Java: multi-file format

Read the input files from the input directory, and write the output files to
the paths in `workspace.yaml`. Plain `System.out.println` works for logs: a
multi-file workspace's stdout goes to the run's logs. For CSV files with
quoted fields, use a permissively licensed library, such as Apache Commons
CSV or OpenCSV.

```java
package com.example;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

public final class Main {
  // Must match configuration.content.multi-file in workspace.yaml.
  static final Path INPUT_DIR = Paths.get("inputs");
  static final Path SOLUTIONS_DIR = Paths.get("outputs", "solutions");
  static final Path METRICS_FILE = Paths.get("outputs", "metrics.json");
  static final Path ASSETS_FILE = Paths.get("outputs", "assets.json");

  public static void main(String[] args) throws IOException {
    Map<String, String> opts = parseOptions(args);
    int myOption = Integer.parseInt(opts.getOrDefault("my_option", "10"));

    List<Map<String, String>> orders = readCsv(INPUT_DIR.resolve("orders.csv"));
    System.out.println("Loaded " + orders.size() + " orders");

    Result result = solve(orders, myOption);

    // Solution files.
    Files.createDirectories(SOLUTIONS_DIR);
    writeCsv(SOLUTIONS_DIR.resolve("results.csv"), result.rows());

    Gson gson = new GsonBuilder().setPrettyPrinting().create();

    // Metrics: flat key-value pairs, no wrapper.
    Map<String, Object> metrics = new LinkedHashMap<>();
    metrics.put("result_value", result.objective());
    metrics.put("status", result.status());
    Files.writeString(METRICS_FILE, gson.toJson(metrics));

    // Assets: the top level MUST be {"assets": [...]}.
    Files.writeString(ASSETS_FILE, gson.toJson(Map.of("assets", List.of(Visuals.buildChart(result, "Solution")))));
  }
}
```

### Java: JSON format

Read the input from stdin, and write one JSON document to stdout with the
`solution`, `metrics` and `assets` keys. stdout holds only the output, so
the logs go to `System.err`. If the solver library prints to stdout, point
`System.out` at `System.err` during the solve, and back before the output.

```java
public static void main(String[] args) {
  PrintStream stdout = System.out;
  System.setOut(System.err); // Prints and solver logs go to stderr.

  Map<String, String> opts = parseOptions(args);
  int myOption = Integer.parseInt(opts.getOrDefault("my_option", "10"));

  Gson gson = new Gson();
  Input input = gson.fromJson(new InputStreamReader(System.in, StandardCharsets.UTF_8), Input.class);
  System.err.println("Loaded " + input.orders.size() + " orders");

  Result result = solve(input, myOption);

  Map<String, Object> output = new LinkedHashMap<>();
  output.put("solution", result.solution());
  output.put("metrics", Map.of("result_value", result.objective(), "status", result.status()));
  output.put("assets", List.of(Visuals.buildChart(result, "Solution")));

  System.setOut(stdout); // stdout again, for the output.
  System.out.println(gson.toJson(output));
}
```

### Binary: Go

The same contract, in plain Go: parse the options with the `flag` package
(`--name=value`, as in the Go header above), read stdin or the input
directory, and write stdout or the output files. A JSON workspace writes its
logs to stderr, e.g. with `log`, which writes there by default.

```go
duration := flag.Int("duration", 30, "How long the solver may run, in seconds.") // The default of workspace.yaml.
flag.Parse()
```

### Binary: Rust

The Rust SDK reads the input and options and writes the output, metrics and
assets where runs look for them, for both content formats:

```rust
use fico_sdk::decision::runtime::{self, RuntimeLoadParams, RuntimeWriteParams};
use serde_json::json;

let run = runtime::load(RuntimeLoadParams::default()).await?;
runtime::log("Solving...");
let duration = run.options["duration"].as_i64().unwrap_or(30);
// ... solver, on run.input (json) or the files under run.input_dir (multi-file) ...
runtime::write(RuntimeWriteParams {
    output: Some(solution),
    metrics: Some(json!({ "result_value": objective, "status": "optimal" }).as_object().cloned().unwrap_or_default()),
    assets: Some(vec![chart]),
    ..RuntimeWriteParams::default()
})
.await?;
```

---

## Step 4: Write the visuals

### Python: `visuals.py`

Build the Plotly figure, and return it in an asset, as a plain dict:

```python
import json

import plotly.graph_objects as go


def build_chart(solution, input_data, label="Solution"):
    fig = go.Figure()
    fig.add_trace(go.Scatter(...))
    fig.update_layout(title=label)

    return {
        "name": label,
        "content_type": "json",
        "visual": {"schema": "plotly", "type": "custom-tab", "label": label},
        "content": [json.loads(fig.to_json())],
    }
```

In each asset, use `visual.schema` and `visual.type` (NOT `visual_schema` or
`visual_type`), and keep `content` a list (do not unwrap it with `[0]`).

### Java: `Visuals.java`

Build the Plotly figure (`data` and `layout`) as plain maps, and wrap it in
the asset. The keys are exactly `name`, `content_type`, `visual.schema`,
`visual.type`, `visual.label` and `content` (a list).

```java
static Map<String, Object> buildChart(Result result, String label) {
  Map<String, Object> trace = new LinkedHashMap<>();
  trace.put("type", "bar");
  trace.put("x", result.labels());
  trace.put("y", result.values());

  Map<String, Object> figure = new LinkedHashMap<>();
  figure.put("data", List.of(trace));
  figure.put("layout", Map.of("title", Map.of("text", label)));

  Map<String, Object> visual = new LinkedHashMap<>();
  visual.put("schema", "plotly");
  visual.put("type", "custom-tab");
  visual.put("label", label);

  Map<String, Object> asset = new LinkedHashMap<>();
  asset.put("name", label);
  asset.put("content_type", "json");
  asset.put("visual", visual);
  asset.put("content", List.of(figure));
  return asset;
}
```

A binary workspace builds the same structure, e.g. with `encoding/json` in
Go or `serde_json::json!` in Rust.

### Maps: a GeoJSON asset

Do NOT use Plotly map traces (`scattergeo`, `scattermap`, `scattermapbox`,
`choropleth*`, `densitymap*`): they load basemaps from external servers,
which the console's Content Security Policy blocks. Show a map as a GeoJSON
`FeatureCollection` instead, which the console draws on its own basemap.

- Coordinates are **`[longitude, latitude]`** (the GeoJSON order, not
  lat/lon).
- Geometries: `Point` (locations), `LineString` (routes), `Polygon`
  (regions).
- `properties.style` sets the look (`color`, `fillColor`, `fillOpacity`,
  `weight`, `opacity`).
- `properties.metadata` is a list of `{"key", "value"}` pairs, shown when the
  feature is clicked.
- `content` is the `FeatureCollection` itself (an object, not a list).

**Python:**

```python
def build_map(routes, label="Routes"):
    features = [
        {
            "type": "Feature",
            "geometry": {
                "type": "LineString",
                "coordinates": [[stop["lon"], stop["lat"]] for stop in route["stops"]],
            },
            "properties": {
                "name": route["id"],
                "style": {"color": route["color"], "weight": 3, "opacity": 0.9},
                "metadata": [
                    {"key": "Vehicle", "value": route["id"]},
                    {"key": "Stops", "value": len(route["stops"])},
                ],
            },
        }
        for route in routes
    ]

    return {
        "name": label,
        "content_type": "json",
        "visual": {"schema": "geojson", "type": "custom-tab", "label": label},
        "content": {"type": "FeatureCollection", "features": features},
    }
```

**Java:** the same structure, with maps: `visual.schema` is `"geojson"` and
`content` is the `FeatureCollection` map.

```java
Map<String, Object> asset = new LinkedHashMap<>();
asset.put("name", label);
asset.put("content_type", "json");
asset.put("visual", Map.of("schema", "geojson", "type", "custom-tab", "label", label));
asset.put("content", Map.of("type", "FeatureCollection", "features", features));
```

---

## Step 5: Pin the dependencies

- **Python**: pin every dependency in `pyproject.toml` (or
  `requirements.txt`), including `plotly`.
- **Java**: pin every version in `pom.xml` (the solver, Gson or Jackson, the
  CSV library). Use the `maven-assembly-plugin` with `jar-with-dependencies`,
  `mainClass` set to the entry class, `outputDirectory` `.`, `finalName`
  `main` and `appendAssemblyId` `false`, so that `mvn package` produces
  `./main.jar`.
- **Binary**: pin them in the language's own file, e.g. `go.mod` and
  `go.sum`, or `Cargo.toml` and `Cargo.lock`.

---

## Step 6: Create input files

- **Multi-file format**: the inputs are directories of files, e.g. CSV. Put
  the default sample input in the directory of `input.path`, and add a
  `scenarios/` directory with 3 to 5 directories that vary the problem's
  size, how tight its constraints are, or its scenario. An existing model's
  own data directory is its default input: do not reorganize it.
- **JSON format**: the inputs are JSON files. Add `input.json`, the default,
  and an `inputs/` directory with 3 to 5 files that vary the problem's size,
  how tight its constraints are, or its scenario.

---

## Step 7: Run on this machine

A local run runs the files the manifest lists, as they are: build a compiled
workspace (Java, Go, Rust) for this machine first, e.g. `mvn package` or
`go build -o main .`. Local runs run `java -jar <entrypoint>` for Java, so
they need a JDK. Pushing builds the workspace for the platform with the
manifest's `build` and `pre-push` commands, so build it for this machine
again after a push.

### Run

**Multi-file format:**

```
decision_local_run_create(src="my-workspace", input_dir="my-workspace/inputs")
decision_local_run_create(src="my-workspace", input_dir="my-workspace/scenarios/large", options={"my_option": "20"})
```

`input_dir` is the directory whose files the run gets: they go in the
`input.path` directory. For an existing model that reads from `data/`, use
`input_dir="my-workspace/data"`.

**JSON format:**

```
decision_local_run_create(src="my-workspace", input_file="my-workspace/input.json")
decision_local_run_create(src="my-workspace", input_file="my-workspace/inputs/large.json", options={"duration": "10"})
```

The tool waits up to `wait_seconds` (60 by default) and returns the run's
status and metrics. Add its output, logs, input or visuals with `include`:
large ones come back as file paths to read.

### Inspect runs

```
decision_local_run_list(src="my-workspace")
decision_local_run_get(src="my-workspace", run_id="<local run ID>", include=["logs"])
decision_run_compare(run_ids=["<local run ID>", "<local run ID>"], src="my-workspace")
```

Check that the metrics and assets show up in the run. If a multi-file run
has none, check that the paths in the code match the `multi-file.output`
paths in `workspace.yaml`. If a run with `options` fails on its arguments,
check that `configuration.options.format` matches the style the model's
parser expects. A failed run's logs say why it failed. Run it again with
another input or other options with `from_run_id`.

### Sync to the platform

Upload local runs to a platform workspace, as tracked runs that platform
tools can list, compare and test with:

```
decision_local_workspace_sync(src="my-workspace", workspace_id="<workspace ID>")
```

---

## Step 8: Write `README.md`

Include these sections: the workspace's name and a one-sentence description,
Approach, Options (a table), Input format, Output (solution, metrics,
visuals), Building (Java and binary), Running locally (the tool calls) and
Syncing to the platform.

---

## Step 9: Deploy to the platform

No single tool deploys a workspace: chain the operation tools. Find each one
and its arguments with `fico_operation_search`, then call it with the tool of
its risk level (`fico_operation_read`, `fico_operation_write` or
`fico_operation_destructive`).

### 1. Create the platform workspace (first time only)

```
fico_operation_write(name="decision_platform_workspace_create",
                     arguments={"workspace_id": "my-workspace", "name": "My Workspace"})
```

### 2. Push the code and create a build

A push runs the manifest's `build` command and then its `pre-push` command
(e.g. `mvn package`), before it uploads the code.

```
fico_operation_destructive(name="decision_platform_workspace_push",
                           arguments={"workspace_id": "my-workspace", "src": "my-workspace"})
fico_operation_write(name="decision_platform_build_create",
                     arguments={"workspace_id": "my-workspace", "build_id": "v1", "name": "Build v1"})
```

A push replaces the workspace's code, and a build captures what was pushed.
Build and environment names need at least 3 characters, and names and
descriptions may not hold `+`, `=`, `@`, `"` or HTML tags.

### 3. Create the environments

```
fico_operation_write(name="decision_platform_environment_create",
                     arguments={"workspace_id": "my-workspace", "build_id": "v1",
                                "environment_id": "production", "name": "Production"})
fico_operation_write(name="decision_platform_environment_create",
                     arguments={"workspace_id": "my-workspace", "build_id": "v1",
                                "environment_id": "staging", "name": "Staging"})
```

Check what exists with `decision_workspace_get`.

### 4. Run every input on the platform

**Multi-file format:**

```
decision_run_create(workspace_id="my-workspace", environment_id="staging", input_dir="my-workspace/scenarios/small")
```

**JSON format:**

```
decision_run_create(workspace_id="my-workspace", environment_id="staging", input_file="my-workspace/inputs/large.json")
```

### 5. Create an input set

```
fico_operation_write(name="decision_platform_input_set_create",
                     arguments={"workspace_id": "my-workspace", "name": "Test inputs",
                                "environment_id": "staging", "maximum_runs": 10})
```

### 6. Run a scenario test

Compare option values or environments side by side:

```
decision_scenario_create(workspace_id="my-workspace", input_set_id="<input set ID>",
                         scenarios=[{"environment_id": "staging", "options": {"duration": ["5", "30"]}}])
```

### 7. Run an acceptance test

Check a candidate environment against a baseline:

```
decision_acceptance_create(workspace_id="my-workspace", candidate_environment_id="staging",
                           baseline_environment_id="production", input_set_id="<input set ID>",
                           metrics=[{"field": "result_value", "metric_type": "direct-comparison",
                                     "statistic": "mean",
                                     "params": {"operator": "le", "tolerance": {"type": "relative", "value": 5}}}])
```

A `relative` tolerance is a percentage: `5` is 5%. Get the results later
with `decision_get` and kind `acceptance`.

### 8. Promote (only with the user's confirmation)

**Always ask the user before you promote a build to production.** Push again,
create the new build, and point the environment at it:

```
fico_operation_destructive(name="decision_platform_environment_update",
                           arguments={"workspace_id": "my-workspace", "environment_id": "production",
                                      "build_id": "<new build ID>"})
```

---

## Other operations

Shadow and switchback tests, ensembles, managed inputs, secrets collections
and updates have no tool of their own: find them with `fico_operation_search`.
For example, to start a shadow test, search for `shadow create`, then call
`decision_platform_shadow_create` with `fico_operation_write`.

---

## Checklist

- [ ] The user chose the language (Python, Java or binary) and the content
      format (multi-file or JSON)
- [ ] Existing model: the changes went into `workspace.yaml` first, and the
      code changes are as few as possible
- [ ] Existing model: only its own plots, summary values and parameters
      became assets, metrics and options
- [ ] Existing model: anything missing is a labeled placeholder
      (`placeholder_slider`, `placeholder_metric`, "Placeholder asset") that
      does not change how the model runs, and the user knows of any risk
      from how the model parses its arguments
- [ ] Existing model (multi-file): `input.path` points at the directory the
      model already reads from, and the data was not moved or renamed
- [ ] Boilerplate kept to a minimum: plain code, or the FICO SDK of the
      model's language if there is one
- [ ] `workspace.yaml` has the user-facing options and no `input` or
      `output` options, and `decision_manifest_validate` accepts it
- [ ] `configuration.options.format` is set, the code parses options in that
      style, and its defaults match `workspace.yaml`
- [ ] Multi-file: `workspace.yaml` locates the input directory, the
      solutions directory, `metrics.json` and `assets.json`
- [ ] Java and binary: the `pre-push` or `build` command builds the
      executable that `files` lists
- [ ] Metrics are in `metrics.json` as flat key-value pairs (multi-file), or
      under the `metrics` key of the output (JSON)
- [ ] At least one visual as an asset
- [ ] Maps are GeoJSON assets (`[lon, lat]`), never Plotly map traces
- [ ] Logs: stdout is fine for multi-file, stderr only for JSON
- [ ] Dependencies are Apache 2.0, MIT or BSD licensed, and pinned
- [ ] Sample inputs: files in the `input.path` directory and `scenarios/`
      (multi-file), or `input.json` and `inputs/` (JSON), 3 to 5 varied
- [ ] Local runs succeed with the expected metrics and assets (compiled
      workspaces: rebuilt first)
- [ ] At least one non-default option tested
- [ ] Pushed, built, and the environments created
- [ ] An acceptance test of staging against production, reviewed
- [ ] **The user confirmed** before promoting to production
