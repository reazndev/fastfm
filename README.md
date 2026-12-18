# fastfm

A self-hosted copy of the Last.fm API. It imports your scrobbles into SQLite, keeps them in sync,
and answers the same requests as `ws.audioscrobbler.com/2.0/`. Change the base URL and API key
in any Last.fm app, and your history comes back in milliseconds, with no rate limit.

## What it serves

- **Your listening data** (recent tracks, top lists, charts, loved tracks, library) comes from
  local data. The fixture suite checks it against recorded Last.fm responses.
- **Catalogue data** (artist and track info, tags, charts, search) is fetched from Last.fm once,
  then cached. FastFM compresses large cached responses with zstd as it refreshes them.
- **Scrobbles and loves** are saved locally, then forwarded to Last.fm.

The [full-history baseline](conformance/expected.txt) covers 410 of 420 recorded responses.
CI replays all 420 cases twice using the 1,000 plays available in Git. It checks for
[regressions](conformance/README.md#offline-ci) with an empty cache and again with a warm cache.
Generated links encode literal plus signs as `%252B`. During playback, extended recent tracks
keep the artist path from Last.fm's track link. See [docs/api.md](docs/api.md#limits-and-known-differences).

## Run it

You need a Last.fm API key and shared secret: <https://www.last.fm/api/account/create>.

```sh
docker run -d --name fastfm -p 3055:3055 -v fastfm-data:/data \
  -e LASTFM_API_KEYS=YOUR_KEY -e LASTFM_API_SECRET=YOUR_SECRET \
  ghcr.io/reazndev/fastfm
```

Or with Compose: copy [.env.example](.env.example) to `.env`, fill it in, and run
`docker compose up -d`.

1. Open <http://localhost:3055/> and sign up. The first account becomes the admin.
2. Enter your Last.fm username on the home page. The import runs in the background.
3. Create a key under **API keys**, then point your app at `http://HOST:3055/2.0/`.

```sh
curl 'http://localhost:3055/2.0/?method=user.getRecentTracks&user=YOU&api_key=YOUR_KEY&format=json'
```

To serve it publicly, set `LFM_PUBLIC_URL`, `LFM_TRUST_PROXY` and `LFM_SETUP_TOKEN`. See
[docs/operations.md](docs/operations.md) for every setting, HTTPS, backups and upgrades.

## Track public profiles

Open **Profiles** and enter a public Last.fm username. Each active member has a personal
list. Members can try to add profiles five times per rolling hour, including duplicates and
failed Last.fm lookups. Linking a username on Home with the shared key uses the same budget.
Viewing and removing profiles have no limit. Admins are exempt and
can use **Admin → Instance profiles** to track a profile independently of any account.

FastFM needs a shared Last.fm key to start tracking. Everyone following the same profile
shares one import and sync job. Tracking gives no permission to write to Last.fm.

Admins can select a name in **Requests for other profiles** to fill in the instance form.
Each successful addition counts as one request by the person adding it, except for their
own linked profile. Background sync doesn't count. **Stop tracking** keeps imported history.
Sync continues while an active member follows or links the profile, an admin tracks it for
the instance, or the operator lists it in `LFM_FOLLOW`.

## Scrobble storage

FastFM updates only changed plays during sync and packs track counts by time range.
On startup, FastFM backs up and verifies an existing database before applying pending
migrations. It compacts older databases once and reclaims unused pages each minute.
The backup stays beside the database. Use the [restore command](docs/operations.md#restore-a-backup)
to recover to a new path. FastFM keeps disposable catalogue responses in a separate file.
For the first upgrade, allow about three times the database size in free space for the
backup and compaction. See [Upgrades and migrations](docs/operations.md#upgrades-and-migrations).

## Admin

Open **Admin** to see every account, its linked profile and its local scrobble count. Storage
includes occupied SQLite pages in the main database and the catalogue cache. It excludes
reusable pages, temporary write logs and backups.

The account table shows 30 days of API requests, incoming query and body bytes, and outgoing
body bytes after compression. Totals include exports and cache hits. They follow the owner of
the API key, so a shared key combines traffic from everyone who uses it.

The second table shows who requested each other Last.fm profile over the last 30 UTC dates.
It includes profiles outside the instance. Successful user and library reads count even on
cache hits. Catalogue requests count only when FastFM finds the local profile and its music data.
Linking a profile clears your earlier requests for it. Use **Show more** to load another 50 rows.

The Angular app uses the local Ruby UI 0.1.0 package in `web/vendor/`. The web and Docker
builds use the same archive and need no separate Ruby UI checkout. Ruby UI handles navigation,
copy buttons, import progress, account badges and settings alongside the forms and tables.

## Docs

- [API reference](docs/api.md): every method, how it is served, auth, known differences
- [Operations](docs/operations.md): configuration, accounts, backups, reverse proxy
- [Contributing](CONTRIBUTING.md): development setup and checks
- [PLAN.md](PLAN.md): the design record

Last.fm's API terms apply to the data you store. A mirror of your own history is the intended
use. If you run an instance for other people, you are responsible for staying within the terms.

## Licence

`AGPL-3.0-or-later`, as declared in `Cargo.toml`. The repository has no `LICENSE` file yet.
