# Data model: Financial Operating System

Common fields are in `SD-05`. Retention: workspaces while in use plus 1 year; assistant conversations 7 years.

| Entity | Key fields | Rules |
|---|---|---|
| **Workspace** (`DE-96`) | `name`, `windows[]`, `links[]`, `context`, `version`, `owner` | Rights are checked when opened; two versions are never merged silently |
| **Application** (`DE-97`) | `id`, `suite`, `views[]`, `rights[]`, `opens[]` | Draws no navigation or brake |
| **Object address** | `kind`, `id`, `view`, `period`, `scenario` | One of nineteen kinds |
| **Figure** | `amount`, `unit`, `as_of`, `source`, `environment` | All five required by type |
| **Page end** | `old`, `decision`, `new`, `reason` | Keep, move, merge or retire; one for each page |

Constrained fields, each cited by the task that enforces it: `Application.opens`, `Application.rights`, `Application.views`, `Figure.as_of`, `Figure.environment`, `Figure.source`, `Object address.kind`, `Page end.decision`, `Page end.new`, `Workspace.context`, `Workspace.links`, `Workspace.owner`, `Workspace.version`, `Workspace.windows`.

## State changes

**Window**: opening → one of the eight states of a view → closed.

**Page**: old → both → moved → old address leads to the new.
