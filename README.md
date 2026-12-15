# FRCA Election App

A self-contained offline voting app for office bearer elections in Free Reformed Churches of Australia. Designed to run on a single laptop in the church hall with a local WiFi router. No internet required.

**Desktop downloads** · Choose your operating system in the [latest release](https://github.com/a45674567/election/releases/latest). See [Quick start](#quick-start).

> **Not sure where to begin?** See [where_to_start.md](where_to_start.md) for a signpost that points you to the right document based on your role (council member, technical volunteer, etc.).

## For other congregations considering this app

**This is one congregation's interpretation of the Election Rules. Verify against your own.**

The Rules for the Election of Office Bearers (Articles 1–13) leave room for interpretation on edge cases — for example, what counts as "valid votes cast" in Article 6a's threshold formula. This app encodes the maintaining congregation's reading, confirmed by their council. Other congregations may interpret some articles differently.

Before running an election with this software:

1. Read [`voting-app/docs/ELECTION_RULES.md`](voting-app/docs/ELECTION_RULES.md). Each article appears verbatim alongside the app's interpretation and, where the call was non-obvious, the decision provenance.
2. Compare against your congregation's own Election Rules and council practice.
3. Where they differ, fork this repository and adjust [`src/rules.rs`](src/rules.rs) (the rule arithmetic) and the corresponding sites in [`voting-app/app.py`](voting-app/app.py). Tests in [`voting-app/tests/test_rules_compliance.py`](voting-app/tests/test_rules_compliance.py) pin current behaviour and should be updated to match your interpretation.

The MIT License grants you the right to fork, modify, and run this software however suits your congregation. There is no obligation to upstream changes, though contributions are welcomed.

## Before you start

This software was built for a specific congregation and is shared freely. It is provided as-is under the MIT License, without warranty of any kind.

A few things to keep in mind:

- **This is not a commercial product.** No help desk, no guaranteed support, no service-level agreement. The author welcomes feedback but makes no commitment to act on it.
- **You are responsible for your own use.** Test thoroughly in your environment. Verify rule interpretations match your council's. Run a dry-run election before the real one.
- **Elections are serious.** Responsibility for running an election correctly rests with the church council, not with the authors of any tool used in the process.

This app works best when your congregation has someone comfortable with basic networking, a router admin page and the command line, willing to set things up, run a few dry runs, and be on hand on election day.

If you would prefer a fully supported solution, consider a commercial voting platform such as ElectionBuddy, or continue with traditional paper ballots. Both are perfectly good options.

## Appearance and voting

Use **Appearance** on the dashboard or launcher to set each interface independently. The recommended mix uses **Contemporary civic** for desktop, administration, check-in and paper counting, and **Modern ballot paper** for voter phones, the projector and printed materials. Choose **Custom** to pair either layout with a dark colour. Changes stay in SQLite. Refresh an open page or regenerate a document to see changes. **Restore recommended mix** resets only appearance.

Voter and counter pages use HTML forms with no JavaScript. Tap **Review ballot** to start the timed review. Choose **Cast now** or **Change selection**. Otherwise the server records the ballot at the displayed deadline or when voting closes, whichever comes first. The default includes eight seconds of review and two seconds for delivery. Wait for **Vote recorded** before handing over the phone with **Next voter** or following the count with **View results**.

After voting closes, **Minutes & archive** offers aggregate results as JSON. Record the SHA-256 checksum separately. Compare it with `shasum -a 256 FILE` on macOS, `sha256sum FILE` on Linux or `Get-FileHash FILE` in PowerShell. A match checks that the exported bytes are unchanged. It cannot prove inclusion of an individual vote or certify an election. See [design notes on receipts, backup and verification](voting-app/docs/FEATURE_REVIEW.md).

## What is this?

This app lets brothers cast ballots on their phones over a local WiFi network during congregational elections for elders and deacons. It runs on a single laptop. No internet connection required. Paper ballots remain available as a fallback at all times.

A typical election cycle:

1. Admin creates an election, enters candidate names, generates one-time voting codes.
2. Codes are printed on dual-sided cards (paper ballot on one side, code slip with QR on the other) and handed out after the chairman opens the election. Brothers sign the attendance register at the door.
3. Brothers vote on phone (scan QR or enter code) or on paper. If a brother doesn't have a phone, he can borrow one — the code slip is what identifies the vote, not the phone.
4. Each code can only be used once. Votes are recorded anonymously: no link between a code and the vote it cast.
5. Paper ballot tallies are entered manually after the round closes and added to digital totals.
6. Results display on a projector with full Article 6 threshold transparency. Multi-round elections carry candidates forward; per-round participants, ballots, and remaining vacancies are tracked automatically.

## Quick start

### Launch from the desktop

The [Desktop builds workflow](https://github.com/a45674567/election/actions/workflows/desktop.yml) builds the installers and app on each push to main. Download the package for your platform from [Releases](https://github.com/a45674567/election/releases). The downloads include the web interface, report generators and Python runtime. No development tools are required on the election laptop.

| System | Installation | Data folder |
|---|---|---|
| macOS on Apple silicon | Unzip the macOS archive, drag **FRCA Election.app** into Applications, then open it. | `~/Library/Application Support/FRCA Election/data` |
| Windows x64 | Run the setup EXE and choose **FRCA Election** from Start. | `%ProgramData%\FRCA Election\data` |
| Ubuntu 22.04+ or compatible Debian desktop, amd64 | In the download folder run `sudo apt install ./frca-election_*.deb` and choose **FRCA Election** from the applications menu. | `$XDG_DATA_HOME/frca-election/data` or `~/.local/share/frca-election/data` |

The packages are not publisher-signed or notarized. Only install a build you trust. On macOS you may need to approve first launch in **System Settings → Privacy & Security**.

The native window opens the admin panel in your browser. Keep the window open for the entire election. Closing the browser alone leaves the server running. Choose **Stop server** and confirm to shut it down.

1. Use a trusted, isolated election network. On first launch, log in with `admin` and change the password before connecting voters. Enter the congregation and WiFi details.
2. Use **Check the voting network**. The app listens on all IPv4 interfaces on port 5000 and tries port 80. If 80 is unavailable and there is no forwarding, include `:5000` in **both** voting URLs, for example `http://10.0.0.2:5000`. Allow inbound access from the election LAN on the chosen port. Never run the app as root to obtain port 80.
3. Test a phone on that network before printing code slips. See [hardware and router setup](voting-app/docs/SETUP.md). The local pages are [admin](http://127.0.0.1:5000/admin), [voter](http://127.0.0.1:5000/) and [projector](http://127.0.0.1:5000/display).

For an upgrade, close all instances and back up the entire data folder first. To move from a source checkout, copy the contents of `voting-app/data` into an empty installed data folder before first launch. The window shows the database in use. `FRCA_DATA_DIR` overrides the data folder and `FRCA_DB_PATH` overrides the database file.

### Run from source

Use stable Rust with Cargo, Python 3.13 and a virtual environment. On Linux install the system build dependencies listed in [desktop.yml](.github/workflows/desktop.yml). From the repository root, with the environment activated, run

```sh
python -m pip install -r voting-app/requirements-test.txt
python voting-app/packaging/build_native.py
python voting-app/desktop.py
```

Rebuild the native module after editing Rust. The existing `voting-app/start.bat` and `voting-app/run.sh` shortcuts launch the same desktop app. Use `python voting-app/desktop.py --headless` to run without the window. Source runs use `voting-app/data`.

### Test and package

```sh
cargo test --locked --release
python -m pytest -q voting-app/tests
```

Install `pyinstaller==6.22.3` in the same environment. Run `voting-app/packaging/build_unix.sh` on macOS or Ubuntu. On Windows install Inno Setup 6.3+ and Playwright with Chromium, then run `powershell -File voting-app/packaging/build.ps1`. Packages go in `voting-app/packaging/dist`. Each build runs a loopback-only election on a temporary database and checks the bundled reports.

## Election rules implementation

The app encodes Articles 1–13 of the Rules for the Election of Office Bearers. Highlights of what is and is not implemented:

| Article | Implementation |
|---------|----------------|
| 2 | Slate-size validation (2× vacancies) with Article 13 override. |
| 4 | Attendance register PDF generation; in-person count entry drives Article 6b. |
| 5 | Minutes DOCX export. |
| 6a | **Reading A**: `valid_votes_cast` is the per-office sum of candidate ticks. Blanks and spoilts excluded. (See ELECTION_RULES.md decision log.) |
| 6b | `ceil(participants × 2/5)`, fractions rounded up per Article 7. |
| 7 | Spoilt-ballot tracking per office; partial ballots accepted with warning; over-voting blocked on digital ballots. Subsequent ballots are chairman-driven. |
| 10 | Retiring-officer flag stored on candidates (informational). |
| 11 | Interim-election flag on elections; calendar-date checks skipped. |
| 13 | Slate-size override. |

Procedural articles (1, 3, 8, 9, 12) are outside the app's scope — the chairman and council own those steps.

**Full text and decision provenance:** [`voting-app/docs/ELECTION_RULES.md`](voting-app/docs/ELECTION_RULES.md).

## Project layout

```
Cargo.toml
src/
├── desktop.rs              # Native application window
├── server.rs               # HTTP listeners, request handling and shutdown
├── ballots.rs              # Code issuance, validation, review and atomic cast
└── rules.rs                # Thresholds, winners, runoffs and paper consensus
voting-app/
├── app.py                  # Flask application
├── desktop.py              # Loads the Rust module and adapts Flask to its server
├── election_rules.py       # Report and template adapters for Rust rules
├── templates/              # Jinja2 HTML templates
├── static/                 # CSS (all bundled, no CDNs)
├── data/                   # SQLite database (gitignored)
├── scripts/
│   ├── seed_demo.py        # Seed a demo election for dry runs
│   └── random_vote.py      # Cast random ballots (dry-run / load test)
├── tests/                  # pytest test suite
├── packaging/              # Desktop packaging and smoke tests
├── router/                 # flint2-setup.sh: GL.iNet Flint 2 network setup
├── docs/
│   ├── ELECTION_RULES.md   # Verbatim rules + app interpretation + provenance
│   ├── ADMIN_GUIDE.md      # How to run an election
│   ├── CONGREGATION_GUIDE.md  # What brothers see on election day
│   ├── SETUP.md            # Hardware / network setup
│   ├── SECURITY.md         # Security and anonymity model
│   └── FAILSAFE.md         # What to do when things go wrong
├── requirements.txt
└── LICENSE
LICENSE                     # Repo-root copy for GitHub auto-detect
CHANGELOG.md
```

## Technology

| Component | Technology |
|-----------|-----------|
| Desktop and election engine | Rust, eframe/egui, PyO3 |
| Web interface | Flask and Jinja2 |
| Database | SQLite (single file) |
| PDF generation | ReportLab |
| Production server | Rust, Axum and Tokio |
| Frontend | HTML/CSS, mobile-first, no JavaScript required in the voter flow |

Everything is self-contained. No CDNs, no internet dependencies, no external services. The voter flow works with JavaScript completely disabled — HTML forms with server-side validation.

## License

MIT License. See [LICENSE](LICENSE).

Built for office bearer elections in Free Reformed Churches of Australia. Released under the MIT License in the hope that it may serve any FRCA congregation, and any other organisation with similar needs.

## Contact

Jan de Mooij

For ballot-sized printing of all materials in the printer pack, [printer-admin@proecclesia.com.au](mailto:printer-admin@proecclesia.com.au) is ready to support congregations that need it.
