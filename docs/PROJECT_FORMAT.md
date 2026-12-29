# Kiri Project Format (Schema v2)

Kiri stores projects as UTF-8 JSON (`.kiri`) written atomically (same-directory temporary file, `sync_all()`, rename, Unix parent-directory sync). Files larger than **16 MiB** are rejected on open.

## Time base
- Every timestamp and duration in the model is an **integer tick** (`i64`) at **`254,016,000,000` ticks per second** (`TICKS_PER_SECOND`).
- Frame rates are exact **rational numbers** (`{ "num": u32, "den": u32 }`), both strictly positive (e.g., `24/1`, `25/1`, `30/1`, `60/1`, `24000/1001`, `30000/1001`, `60000/1001`).
- Floating-point seconds are never stored in the project file.

## Top-level structure (v2)
```json
{
  "schema_version": 2,
  "id": "proj-1798500000000-1",
  "name": "My Edit",
  "width": 1920,
  "height": 1080,
  "frame_rate": { "num": 30, "den": 1 },
  "revision": 3,
  "active_sequence_id": "seq-1",
  "sequences": [
    {
      "id": "seq-1",
      "name": "Main Sequence",
      "width": 1920,
      "height": 1080,
      "frame_rate": { "num": 30, "den": 1 },
      "tracks": [
        {
          "id": "seq-1-v1",
          "name": "V1",
          "kind": "video",
          "muted": false,
          "locked": false,
          "clips": [
            {
              "id": "clip-1",
              "name": "Intro",
              "source_id": "media-001",
              "start": 0,
              "duration": 1270080000000,
              "source_in": 0
            }
          ]
        },
        {
          "id": "seq-1-a1",
          "name": "A1",
          "kind": "audio",
          "muted": false,
          "locked": false,
          "clips": []
        }
      ]
    }
  ]
}
```

## Validation bounds & invariants
- `schema_version`: `1` (migrated) or `2` (current). Version `0` or `> 2` is rejected.
- Identifiers (`id`): ASCII letters, digits, `-`, `_`, length `1..=64`, unique within their parent container.
- Display names: non-empty trimmed UTF-8, max `128` bytes, no control characters.
- Dimensions: `1..=16384` per axis.
- Limits: max `64` sequences/project, `256` tracks/sequence, `100,000` clips/track, `512`-byte `source_id`.
- Clips: `start >= 0`, `duration > 0`, `source_in >= 0`, checked `start + duration` overflow protection, and **no overlapping clips on the same track**.

## Migrations
### v1 -> v2
Legacy schema v1 files (created in Steps 01-03) have no `active_sequence_id` or `sequences` fields. On load, `Project::from_json_bytes` transparently wraps the project dimensions and frame rate into a default `"Main Sequence"` (`seq-1`) containing empty `V1` (video) and `A1` (audio) tracks while preserving `id`, `name`, and `revision`. Saving writes schema v2.

## Rolling autosaves
- Stored under `<data_dir>/autosave/<project_id>/<timestamp_ms>-rev<revision>.kiri` (where `<data_dir>` is the platform config directory alongside `settings.json`, or `--settings` parent dir in CLI).
- Written atomically using the same temp-write-sync-rename path as manual saves.
- Controlled by settings `autosave_interval_secs` (`0` = off, or `10..=3600`, default `60`) and `autosave_versions_to_keep` (`1..=50`, default `5`). Older snapshots are pruned automatically after each write.

## Crash-recovery journal
- Stored as append-only JSON Lines under `<data_dir>/journal/<project_id>.jsonl` (read cap: **32 MiB**).
- Every mutating command (`project.rename`, `sequence.add`, `track.add`, `clip.add`, `clip.remove`, `project.undo`, `project.redo`, `history.jump`) appends one entry containing `{ seq, timestamp_ms, command_id, label, revision, project_path, project }` and calls `sync_all()` immediately.
- A clean `project.save`, `project.save_as`, `project.close`, or graceful window exit removes the journal file.
- If the process terminates unexpectedly (power loss, kill), the surviving journal is surfaced by `recovery.list` and the Welcome screen. `recovery.recover` replays valid entries into both the active project and the undo history stack (tolerating a torn trailing line from a mid-write crash). `recovery.discard` deletes the journal without modifying the saved `.kiri` file.
