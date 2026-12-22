# ETS2 Mod Updater

A Rust CLI tool that checks Euro Truck Simulator 2 (ETS2, AppID `227300`) Steam Workshop mods against the latest live ETS2 game version and reports which mods are up-to-date or outdated.

## Features

- **Live ETS2 Game Version Detection**: Fetches the latest ETS2 version from the TruckersMP API (`https://api.truckersmp.com/v2/version`) with an automatic fallback to the official Steam News API (`ISteamNews/GetNewsForApp/v2`).
- **Steam Workshop Discovery & Metadata**: Discovers a Steam user's published ETS2 Workshop items without requiring a Steam Web API key (default user: `penu01`, with fallback to the 6 known mod IDs) and fetches item details via `ISteamRemoteStorage/GetPublishedFileDetails/v1`.
- **Version Parsing & Comparison**: Parses single versions (`1.61`, `1.61.*`, `1.61.1.0s`), ranges (`1.50 - 1.53`), and minimum versions (`1.53+`) and compares them against the live ETS2 version.
- **Optional Local Repository Check**: Scans a local mod repository (e.g., `C:\Users\penu\Documents\GitHub\ETS2-ATS-XP-Mods`), reads `versions.sii`, `manifest.sii`, and `description.txt`, and matches them to Workshop mods.
- **Readable Table & JSON Output**: Prints a formatted CLI table with status labels (`UP TO DATE`, `OUTDATED`, `UNKNOWN`) or structured JSON with `--json`.

## Usage

```powershell
# Default run (checks penu01's ETS2 Workshop mods)
cargo run

# Check specific Workshop IDs
cargo run -- --ids 2933707467,2965081731,2965100835,2965104012,2965105819,2974901730

# Include local repository comparison
cargo run -- --local-repo C:\Users\penu\Documents\GitHub\ETS2-ATS-XP-Mods

# Output as JSON
cargo run -- --json

# Launch the embedded Web UI dashboard (http://127.0.0.1:3847)
cargo run -- --ui

# Launch Web UI on a custom port and open browser automatically
cargo run -- --ui --port 8080 --open

# Stage 2: Backup def.scs from Steam and extract via scs_extractor.exe
cargo run -- --extract --local-repo C:\Users\penu\Documents\GitHub\ETS2-ATS-XP-Mods

# Stage 2: Preview vanilla vs mod diff (read-only)
cargo run -- --diff --local-repo C:\Users\penu\Documents\GitHub\ETS2-ATS-XP-Mods

# Stage 2: Dry-run local mod rebase & description update
cargo run -- --update --dry-run --local-repo C:\Users\penu\Documents\GitHub\ETS2-ATS-XP-Mods

# Stage 2: Apply updates to specific mods
cargo run -- --update --mods ETS2-2X-MOD,ETS2-4X-MOD --local-repo C:\Users\penu\Documents\GitHub\ETS2-ATS-XP-Mods
```

## Web UI Endpoints

When running with `--ui`, the local server exposes:
- `GET /` — Interactive ETS2 Workshop dashboard
- `GET /api/health` — Server health check (`{"status":"ok"}`)
- `GET /api/config` — Default `steam_user`, `local_repo`, `ids`, `game_dir`, and `extractor_dir`
- `GET /api/report?steam_user=<user>&local_repo=<path>&ids=<csv>` — Live `CliReport` JSON
- `POST /api/extract` — Backup `def.scs` and run `scs_extractor.exe`
- `POST /api/diff` — Preview vanilla `economy_data.sii` & `description.txt` diff per mod
- `POST /api/update` — Rebase selected local mods (supports `dry_run: true`)

## Testing

```powershell
cargo test
cargo clippy --all-targets
```
