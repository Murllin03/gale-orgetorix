# Server feed (Orgetorix build)

The **Server** page reads a small JSON file that server admins publish. Players
paste its link once; after that the page shows each server's live status,
news, known issues, and whether their profile is ready to join.

Host the file anywhere that serves it as plain text, for example a GitHub repo
(use the **Raw** link) or a Gist. Edits show up when players press Refresh.
Admins can test a feed before publishing by pasting a file path instead of a
link.

See [`server-feed.example.json`](server-feed.example.json) for a full example.

## Fields

`servers` is a list. Every field except `name` is optional.

| Field | What it does |
| --- | --- |
| `name` | Shown as the server's title. |
| `address` | `host:port`, the address players join with (default port 2456). The app asks the server for its status and player count on the next port up (2457), the standard Valheim query port. Players can copy the address with one click. |
| `modpack` | `Owner-Name` of the server's modpack on Thunderstore or Hexium. |
| `modpackVersion` | The pack version the server runs. Players on another version get a **Switch to** button. |
| `status` | `online`, `maintenance` or `offline`: an admin note shown next to the live status. |
| `notice` | A highlighted message, for example planned downtime. |
| `discord` | Invite link, shown as a Discord button. |
| `knownIssues` | List of `{ "title", "details", "workaround" }`. |
| `news` | List of `{ "date", "title", "body" }`, newest first. Line breaks in `body` are kept. |
| `clientMods.allowed` | `Owner-Name` of extra client mods the server accepts (the greylist). Their dependencies count as allowed too. |
| `clientMods.blocked` | `Owner-Name` of client mods the server refuses. |

## The profile check

For each server with a `modpack`, the page checks the player's active profile:

- whether it has the pack, and at the server's version;
- every **enabled** mod the pack doesn't include:
  - in `blocked`: shown in red, "disable before joining";
  - not in `allowed`: shown in yellow, "the server may refuse it";
  - in `allowed` (or a dependency of one): listed as fine.

The check matches Thunderstore package names. Servers that validate plugins
(ServerManager, for example) decide by plugin, so keep `allowed` in step with
the server's own list.
