<p align="center">
  <img src="varlik/notch.png" width="112" alt="Notch icon">
</p>

<h1 align="center">Notch</h1>

<p align="center">A live notch for the top of your Windows 11 screen.</p>

<p align="center">
  <a href="https://github.com/interwolf01/Notch/releases/latest"><img src="https://img.shields.io/github/v/release/interwolf01/Notch?style=flat-square&label=release&color=1c1c1e" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/interwolf01/Notch?style=flat-square&color=1c1c1e" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/Windows-11-1c1c1e?style=flat-square" alt="Windows 11">
</p>

<p align="center">
  <img src="varlik/readme/demo.gif" width="900" alt="The notch opens to the music page, slides to System and AI usage, shows a notification and turns into a search bar">
</p>

Closed, it shows the time and whatever is playing. Point at it and it opens into music controls, system readings, a file shelf and more. Press `Ctrl+Space` and it becomes a search bar.

It is a single 2 MB `.exe` written in Rust and drawn with Direct2D. There is no browser engine inside, and it draws nothing while nothing changes.

**[Download Notch](https://github.com/interwolf01/Notch/releases/latest/download/notch.exe)**

## What it does

<table>
  <tr>
    <td width="50%"><img src="varlik/readme/home.png" alt="Music controls, app volumes and the week"><br><b>Music and sound.</b> Controls for the playing app, a volume slider for each app, and the week at a glance. Optional lyrics in the closed notch.</td>
    <td width="50%"><img src="varlik/readme/search.png" alt="Search results for cal"><br><b>Search.</b> Apps, files, Windows settings and quick sums with <code>Ctrl+Space</code>.</td>
  </tr>
  <tr>
    <td><img src="varlik/readme/system.png" alt="System gauges and quick buttons"><br><b>System.</b> Processor, memory, disk and network, plus Wi-Fi, Bluetooth, microphone, night light and other switches.</td>
    <td><img src="varlik/readme/usage.png" alt="Usage rings for Claude, Codex and Antigravity"><br><b>AI usage.</b> How much is left on Claude, Codex and Antigravity, and which tasks are still running.</td>
  </tr>
  <tr>
    <td><img src="varlik/readme/shelf.png" alt="Files waiting on the shelf"><br><b>File shelf.</b> Drop files, pick them up in another window, or zip them all. The originals are never moved or deleted.</td>
    <td><img src="varlik/readme/clipboard.png" alt="Recent clipboard items"><br><b>Clipboard.</b> Recent text and images. Kept in memory only, and it skips what password managers mark as private.</td>
  </tr>
  <tr>
    <td><img src="varlik/readme/notes.png" alt="A short to-do list"><br><b>Notes and focus timer.</b> A short to-do list and a countdown that stays visible in the closed notch.</td>
    <td><img src="varlik/readme/widgets.png" alt="Widgets beside the closed notch"><br><b>Widgets.</b> Usage, battery, volume and more, beside the closed notch or inside it.</td>
  </tr>
</table>

It also shows short notifications for volume, brightness, battery, finished downloads and messages. Every page and notification can be turned off in Settings.

<p align="center">
  <img src="varlik/readme/settings.png" width="720" alt="The Settings page">
</p>

## Install

1. Download [`notch.exe`](https://github.com/interwolf01/Notch/releases/latest/download/notch.exe) and put it in a folder you can write to, for example `%LOCALAPPDATA%\Programs\Notch`.
2. Run it. Windows SmartScreen may warn you because the file has no paid code-signing certificate. Choose **More info**, then **Run anyway**.
3. To start it with Windows, right-click the tray icon and choose **Start with Windows**.

The interface is in Turkish if Windows is in Turkish, and in English otherwise.

**Updates.** Notch checks the latest GitHub release once at startup and tells you if there is a new one. Nothing is installed until you press **Update** in Settings. The download is checked against a signature, and the old version comes back if the new one fails to start.

## Shortcuts

| Keys | Action |
|---|---|
| `Ctrl+Space` | Search |
| `Ctrl+Shift+1` … `9` | Open a page |
| `Ctrl+Enter` in search | Show the file in its folder |
| `Ctrl+Shift+C` in search | Copy the file's path |

## Privacy

There is no account and no telemetry. Notch connects to the internet only for these:

- **Updates:** the latest release on GitHub.
- **AI usage:** the usage pages of Claude and Codex, with the sign-in those tools already keep on your PC. Turn off the services you don't use. These endpoints are not official APIs and can change.
- **Weather:** public files from the Turkish weather service, `mgm.gov.tr`. Your province is never sent.
- **Lyrics:** the song title and artist go to `lrclib.net`. Off by default.

## Good to know

- Weather covers Turkey only.
- Detailed graphs and per-app readings on the System page need [Argus](https://github.com/Ray-lea/Argus) with its AI access setting turned on. The basic readings work without it.

## Build from source

You need Rust with the `x86_64-pc-windows-gnu` toolchain, and `windres` from MinGW-w64 on your `PATH`.

```sh
git clone https://github.com/interwolf01/Notch.git
cd Notch
cargo test
cargo build --release
```

The code and its comments are in Turkish. Issues and pull requests in English or Turkish are welcome.

## License

[MIT](LICENSE). The AI usage reader is adapted from Muelle, also MIT: [MUELLE-LISANS.txt](MUELLE-LISANS.txt).
