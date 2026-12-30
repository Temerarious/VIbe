# Mod settings in the launcher

**Tools > Mod Settings** shows the settings of every installed mod that keeps them in an `.ini` file. It works with the Native method, whose mods are in `bases\vibe-2.0`.

## Without doing anything

Every `.ini` in `plugins` and `scripts`, or in a folder directly in them, gets a page. The comment above a setting is what the page says of it.

- `0`/`1`, `true`/`false`, `yes`/`no` and `on`/`off` become a switch. A comment that explains a third value, such as `2 = ...`, makes it a number.
- A number with its range in the comment, such as `(0-100)`, becomes a slider.
- Everything else is a field for a number or for text.

A key that is in a section more than once is left out. So are files called `state.ini`: a mod's own notes can go there.

## With a description

Put a `.json` file into the folder `mod-settings`, beside `plugins`. A mod in the store can have that folder in its download, next to its `plugins` folder.

```json
{
  "name": "My mod",
  "file": "plugins/my-mod.ini",
  "settings": [
    { "key": "enabled", "label": "Rain sounds", "detail": "Plays rain in the car.", "type": "toggle", "default": "1" },
    { "section": "sound", "key": "volume", "label": "Volume", "type": "number", "min": 0, "max": 100, "step": 5, "default": "60" },
    { "section": "look", "key": "style", "type": "choice", "default": "a",
      "options": [ { "value": "a", "label": "Calm" }, { "value": "b", "label": "Storm" } ] },
    { "key": "title", "type": "text" }
  ]
}
```

| Field | What it is |
| --- | --- |
| `name` | The mod's name on the page |
| `file` | Its settings file, an `.ini` or `.cfg` inside `plugins`, `scripts` or `mods` |
| `section`, `key` | Where the setting is in that file; no `section` means before the first one |
| `label`, `detail` | What the page calls it, and a line about it |
| `type` | `toggle`, `number`, `choice` or `text` |
| `min`, `max`, `step` | For a number. With both ends it is a slider |
| `options` | For a choice |
| `default` | Shown while the file does not have the setting, and what its reset button goes back to. Always written as text: `"60"` |

Only the settings in the list are shown. Without `settings`, the page is made out of the file as above.

A change is saved at once. It replaces that one value in the file, or adds the setting to its section; comments and everything else stay. The file has to be UTF-8 text.
