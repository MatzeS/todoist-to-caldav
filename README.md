TODO: do not create description entry if description is empty

Deviation from standard: no folding is performed


# todoist-to-caldav

This is a simple CLI tool to migrate tasks from Todoist to CalDAV.
It connects to the Todoist API, converts tasks into CalDAV VTODO items, and uploads them to a CalDAV server.

This tool was built to migrate my own Todoist tasks to CalDAV.

## Limitations

This is a working implementation tailored to my use case of migrating all my tasks.
The following limitations arise from use cases I do not encounter, features I did not consider,
or incompatibilities between Todoist and CalDAV.

- `AM/PM` time formats are not supported; only 24-hour formats are parsed.
- Completion date recurrence (`every!`) cannot be translated (see below).
- Labels are discarded.
- Deadlines are discarded.
- Durations are discarded.
- Assignee/user information is discarded.
- Sorting/order information is discarded.
- Only english language is supported.

### every! / Completion-based Recurrence
Completion date based recurrences are converted to standard recurrences.
In practice, the `!` is simply removed from the recurrence string: `every! monday` parses as `every monday`.

CalDAV does not support this kind of recurrence.

## Details

Todoist task IDs are used as the UIDs of the VTODO items.
This maintains parent/subtask structures and makes the migration idempotent.
Hence, running the tool multiple times does not create duplicate tasks.

Todoist priorities are mapped directly:
Todoist P1 maps to CalDAV priority 1 (most urgent), and Todoist P4 maps to CalDAV priority 4.
Note that CalDAV supports priorities from 1–9. This mapping may need adaptation depending on the use case.

Todoist projects can be nested and are joined using `:` as a separator.
The Todoist section is appended at the end, also separated by `:`.
The resulting string is stored as `VTODO:CATEGORIES`.

This implementation is suitable when migrating to [cfait](https://codeberg.org/trougnouf/cfait),
but the mapping may need to be adapted for other use cases.

## Usage

Please, backup your CalDAV fully before using this tool.
If existing UIDs conflict with IDs from Todoist, the item will be overwritten.

Set the following environment variables (you may persist them in an `.env` file, which will be loaded automatically):

```bash
TODOIST_API_TOKEN=...
CALDAV_BASE_URL=https://your-server.home/
CALDAV_COLLECTION_URL=https://your-server.home/something/

# If authentication is required
CALDAV_USERNAME=...
CALDAV_PASSWORD=...
```

Run:

```bash
# First, pull tasks from Todoist
todoist-to-caldav pull tasks.json

# Then, push them to your CalDAV server
todoist-to-caldav push tasks.json
```

Storing tasks temporarily in a JSON file is recommended.
If pushing to the CalDAV server fails, you do not need to query the Todoist API again.

Alternatively, everything can be executed as a single command:

```bash
todoist-to-caldav transfer
```

## Implementation Details

Notably, this crate converts Todoist's natural language recurrence strings
(e.g., `every 2nd saturday`) into recurrence rules (`RRULE`).

Because Todoist's recurrence format is not formally defined, parsing it is difficult and sometimes ambiguous.
The current implementation should handle most inputs correctly, but there may be obscure edge cases.

If you encounter one, please submit an issue or check `src/todoist/recurrence.rs` and open a PR.

## TODO

- Improve error messages (better error typing)
  
