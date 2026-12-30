# Installing SwitchBlade

**Consilium users** get the built-in harness in Consilium versions that bundle it. Those copies update with the app. The instructions below install a separate command-line program for other clients. They do not install a model or start a background model server.

## Install from source

Use this method to build a local copy without downloading a prebuilt executable. Install [stable Rust](https://rustup.rs/) 1.95 or later with its platform build tools, then clone the project or extract the GitHub source ZIP. The first build needs access to Cargo dependencies unless you have cached them.

~~~sh
git clone https://github.com/Ag3nt47/Local-A.I.-Super-Harness.git
cd Local-A.I.-Super-Harness
~~~

Run the script from the project directory as your normal user. The last command in each example puts the install location on your current session's command search path. To keep it for future sessions, add that directory to your user PATH.

### Windows x64 · PowerShell

~~~powershell
.\install.ps1 -Source
$env:Path = "$env:LOCALAPPDATA\Lash\bin;$env:Path"
lash --version
~~~

If your computer restricts PowerShell scripts, run `cargo build --release --locked` in the checkout and use `.\target\release\lash.exe` directly.

### macOS and Linux · x64 or ARM64

~~~bash
bash install.sh --source
export PATH="$HOME/.local/bin:$PATH"
lash --version
~~~

For a build without installing a copy, run `cargo build --release --locked` and use `./target/release/lash`.

## Install or update from GitHub Releases

For the [latest release](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/releases), run the installer without the source flag. It downloads the matching native executable and verifies its SHA-256 against `SHA256SUMS` from the same GitHub release, then checks its version before replacing the installed program. These checks detect corruption. You still have to trust the project and GitHub release account. Binaries are unsigned. Linux binaries target glibc systems. If your system is incompatible, build from source.

| Action | Windows PowerShell | macOS and Linux |
| --- | --- | --- |
| Install or update once | `.\install.ps1` | `bash install.sh` |
| Install and enable daily updates | `.\install.ps1 -AutoUpdate` | `bash install.sh --auto-update` |
| Build now and enable future release updates | `.\install.ps1 -Source -AutoUpdate` | `bash install.sh --source --auto-update` |
| Disable updates and keep SwitchBlade | `.\install.ps1 -DisableAutoUpdate` | `bash install.sh --disable-auto-update` |

An installed copy of 0.6.1 or later does this by itself, without the script:

| Action | Any system |
| --- | --- |
| Find and install the newest release | `lash update` |
| Only look | `lash update --check` |
| Also update daily from now on | `lash update --auto` |
| Stop the daily updates | `lash update --manual` |

It writes to the same per-user location as the installer, also when you started a copy from somewhere else.

Automatic checks are optional and run outside the request path. They contact GitHub once a day when the OS scheduler permits, sending no prompts, responses or model configuration. The scheduled script only installs a higher numeric release version. Until a first release exists, the checks will fail without replacing your source build. Manual source installs always use the local checkout. To preserve custom changes, leave automatic updates disabled.

The installer saves a local copy of the update script and registers one per-user job. If the scheduler is unavailable or local policy prevents registration, keep using manual updates.

- **Windows** uses Task Scheduler, task `LASH-Update-<your SID>` and `%LOCALAPPDATA%\Lash\update.ps1`. Your user must be logged in and allowed to run the script.
- **macOS** uses the `io.github.ag3nt47.lash-update` LaunchAgent.
- **Linux** needs a systemd user session for `lash-update.timer`. Inspect it with `systemctl --user status lash-update.timer`.
- **macOS and Linux** store the updater in `~/.local/share/lash/update.sh` and need Bash, curl and either sha256sum or shasum.

An update takes effect on your next launch. If Windows reports that the file is in use, stop SwitchBlade and rerun the installer. To uninstall, disable automatic updates first, then remove `%LOCALAPPDATA%\Lash\bin\lash.exe` or `~/.local/bin/lash`. Remove any PATH entry you added solely for SwitchBlade.

## Maintainers

CI builds, tests, lints and exercises the source installer on all five targets. Only pushing a version tag matching the binary's version (for example `v0.1.0`) publishes the native executables and `SHA256SUMS` together. Regular pushes, pull requests and manual CI runs only produce workflow artifacts.

## Use the engine from another app

A Rust app can build the question engine in with `default-features = false`. Any app can also start a released copy and talk to it, which lets the engine update without the app:

~~~sh
lash engine
~~~

It first prints its version and the form of its messages, then reads one JSON object per line and prints one for each, in order.

~~~text
{"engine":"0.6.2","protocol":1}
> {"id":1,"task":"What is 17.5% of 360?"}
{"id":1,"route":"math","answer":"63","hint":"","location":null}
~~~

- `answer` is the exact result, or `null` when a tool has none. `hint` is then short guidance to put before a model, often empty.
- `location` is the line and column of a diagnostic in the question, or `null`.
- `error` appears instead when a line is not a question. A line over 1 MiB ends the program, and so does the end of its input.
- It reads no project, opens no connection and calls no model. Programs in a question run in the sandbox.
- Stop and restart it if a reply takes longer than your app can wait, and keep a fallback.
