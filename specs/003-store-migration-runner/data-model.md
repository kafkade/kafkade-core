# Data model: migration progress

## In the database file

| Place | Meaning |
| --- | --- |
| `application_id` | Which migration set the file belongs to: a fingerprint of the set's name. 0 means none |
| `user_version` | The last step applied. 0 means none |

## States

| `application_id` | `user_version` | Schema in `main` | State | What the runner does |
| --- | --- | --- | --- | --- |
| 0 | 0 | no schema objects | **Empty** | Marks it, then applies every step |
| this set | 1 to last | any | **Behind** or **current** | Applies the missing steps, or nothing |
| this set | above last | any | **Ahead** | Refuses: a newer app wrote it |
| another set | any | any | **Another set's file** | Refuses |
| 0 | 0 | any schema object | **Unmarked, not empty** | Refuses, until the app carries it over (D3) |
| 0 | above 0 | any | **Unmarked, numbered** | Refuses: something else set the version |

```text
Empty ──mark and step 1──▶ step 1 ──step 2──▶ … ──step N──▶ current
Empty ──mark (a set with no steps)──▶ step 0
Unmarked, not empty ──app carries it over──▶ step k ──▶ …   (only once, by the app)
```

Each arrow is one transaction. A failed step leaves the previous state; a failed first step leaves the file empty and
unmarked. A file marked for this set at step 0 is "behind" or "current" like any other step.

## In the app

| Entity | Fields | Rules |
| --- | --- | --- |
| **Migration** | Step number, name, SQL | Numbers start at 1 and go up by 1, with no gaps or repeats. The name is for messages only |
| **Migration set** | Name, ordered list of migrations | The name is fixed forever. Changing it makes every existing file another set's |
| **Fingerprint list** | Step number and fingerprint, committed in the app | A test compares the current SQL against it (D2) |
