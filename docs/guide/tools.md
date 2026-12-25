# Tools for a whole model

Some tasks take a model as a whole: moving it, splitting it, migrating it to
another release, finding out why it does not lie on the others, or exchanging
costs, schedules and handover sheets with other programs. Every language
binding runs these tools by name through one call; the
[command line](/guide/cli) has them as commands.

| Tool | Arguments | Does |
| --- | --- | --- |
| `global-ids` | `all` | New GlobalIds for those that are missing, malformed or used twice, or for all |
| `move` | `by`, `turn` | Moves the building by metres, after a turn in degrees counter-clockwise; it ends up elsewhere on the map |
| `origin` | `at` | Measures the model from another point, metres; it stays where it is on the map |
| `context-origin` | `keep`: `numbers` or `positions` | Resets the origin of the representation contexts |
| `absolute-coordinates` | `beyond` | Takes far-off coordinates out of the shapes, into the placements |
| `migrate` | `to`: `ifc2x3`, `ifc4` or `ifc4x3` | Writes the model in another release |
| `extract` | `include`, `exclude` | Keeps only the elements [selectors](/guide/selectors) select |
| `merge` | `separate`; another model | Joins the other model under this project |
| `split` | | Gives a STEP file for each storey |
| `doctor` | `fix`; optionally a reference model | Finds what is wrong with a valid model, and fixes one of it |
| `cost` | `item`, `quantity`, `on` | Works out a cost item |
| `work` | `resource` | Works out what a construction resource has to do |
| `export-costs` | `schedule`, `format`: `csv`, `tsv` or `xlsx`, `quantity`, `on` | Gives a cost schedule as a table |
| `import-costs` | `name`, `format`, `predefined_type`, `decimal_comma`; data | Builds one from a table |
| `export-plan` | `schedule`, `format`: `msproject` or `p6` | Gives a work schedule as XML |
| `import-plan` | `created`; data | Builds one from such XML |
| `export-cobie` | `format`: `xlsx` or `csv`, `phase`: `design` or `construction`, `include`, `attribute_category` | Gives the COBie 2.4 sheets, checked |

Each takes `dry_run` as well, which reports what would change and changes
nothing. The tables, schedules and sheets are described with the
[commands](/guide/cli).

## What comes back

A report and the files written. The report has the same fields in every
language:

| Field | Holds |
| --- | --- |
| `tool` | The name |
| `applied` | Whether the model was changed |
| `entity` | The schedule an import made |
| `changes` | Entities changed, by what was done to them |
| `notes` | What was found or could not be carried over: a `code` that stays the same, the entities, a message, and for `doctor` the `fixes` to pass as `fix` |
| `values` | What `cost` and `work` came to |
| `files` | The names of the files |

Read the notes. A migration never refuses for what it cannot carry, and an
incomplete handover is still written; what is missing is only said there.

A refused call leaves the model unchanged and raises the error every binding
shares, with its code: `invalid-value` for an unknown tool or argument,
`invalid-selector`, `parse` for data that cannot be read, `invalid-model` and
`unsupported` for a model the tool refuses.
