# ARther

**A fast, light desktop browser for Windows, built in Rust and made to feel like yours.**

ARther keeps its whole interface in plain HTML, CSS and JavaScript, runs the web through the system web view that ships with Windows, and spends your memory on pages instead of on itself.


https://github.com/user-attachments/assets/eb06559b-6304-4615-b91a-3b2a807c64c9


## Why ARther

- **Light by design.** One renderer process limit, a JavaScript heap cap of 192 MB, trimming of idle memory, and no timers running in the background while you do nothing.
- **Yours to shape.** 20 themes, your own picture, GIF or video as the new tab background, a clock, a calculator, notes and timers right on the new tab page.
- **Calm and private.** Built-in ad and tracker blocking, a look-alike address warning, a clean-link copy, an encrypted password vault, and separate account and private windows.
- **Made for reading and getting things done.** A full set of page tools on single Alt keys: reader mode, focus mode, link hints, image gallery, a scroll progress bar and many more.
- **Open source.** GPL-3.0-or-later.

## How light is it

Numbers measured in a preview of the interface layer (a headless run on Linux), not on a Windows machine:

| What | Measured |
|---|---|
| New tab page, JavaScript heap per tab | 0.92 MB |
| New tab page, elements in the page | 5MB |
| New tab page, running animations at rest | 0 |
| Built-in blocker, extra JavaScript heap per tab | about 2 MB |

These are tab heap figures. They are not the memory of the whole browser. Whole-browser memory depends on the pages you open and on Windows; read it in Task Manager as private bytes.

The design that keeps it low:
- a renderer process limit and a JavaScript heap cap
- a memory module that empties the working set of ARther and its web view processes
- a memory trimming loop built into the exe (`src/companion.rs`) that empties the working set of ARther and its web view processes on a short loop, which lowers the working set number Task Manager shows; it does not reduce committed memory
- interface pieces that wait for your input instead of polling

## Features

### New tab page
- 20 themes and a Customize panel for colour, clock, layout, blur, dim and glass
- Your own image, GIF or video as the background
- Quick links, search with suggestions and recent searches, calculator, converter, notes and focus timer
- Press `?` on the new tab for the shortcut card

### Quick bar
`Ctrl+K` opens a command palette. Search tabs, history and bookmarks, run commands, do maths, convert units, make a UUID, roll a dice, pick a colour, or use search shortcuts.

### Tabs and windows
- Tab bar styles, position, colour and background picture (Settings)
- Close duplicate tabs, reopen closed tabs, open a tab in a new window
- Account windows with their own data, and private windows that keep nothing on disk
- Choose where ARther keeps its data (Settings > Downloads)

### Privacy and security
- Built-in blocker for ads, trackers and video ads, with element hiding. Its data comes from public filter lists (see NOTICE)
- Fingerprint protection and a device identity with proxy settings (Settings > Advanced)
- Look-alike address warning
- Password vault: Argon2id key derivation with XChaCha20-Poly1305 or AES-256-GCM
- Password generator

### Page tools
All of these work on the page you are reading. Press `Alt+/` anywhere, or open Settings > General > Keyboard shortcuts, for the full list.

| Keys | Tool |
|---|---|
| Alt+R | Reader mode |
| Alt+D | Dark page on any site |
| Alt+1 | Focus mode (hides menus, sidebars, footers) |
| Alt+2 | Easy reading: spacing and a clear font |
| Alt+W | Narrow reading column |
| Alt+Z | Text size for this site |
| Alt+N | Warm tint for night |
| Alt+G | Calm mode: stop animations |
| Alt+B | Bionic reading |
| Alt+L | Reading line |
| Alt+O | Page outline |
| Alt+4 | Scroll progress bar, remembered per site |
| Alt+J | Auto-scroll |
| Alt+U | Vim keys: j k d u gg G |
| Alt+K | Keyboard link hints |
| Alt+A | List all links |
| Alt+I | Image gallery |
| Alt+H | Highlight selected text |
| Alt+X | Hide anything on this site (Alt+Shift+X restores) |
| Alt+V | Read aloud |
| Alt+P | Floating video |
| Alt+] and Alt+[ | Video speed up and down |
| Alt+T | Copy a table |
| Alt+E | Save the page text as a file |
| Alt+C | Emails and phone numbers on the page |
| Alt+S | Copy a link to the selected text |
| Alt+3 | Copy the page as a Markdown link |
| Alt+5 | Word count and reading time for the selection or page |
| Alt+6 | Mark links that leave this site |
| Alt+M | Pixel ruler |
| Alt+Q | Colour picker for any pixel |
| Alt+Y | Page info |
| Alt+/ | Shortcut list |

The page also remembers where you stopped reading and brings you back.

### Browser shortcuts
`Ctrl+T` new tab, `Ctrl+L` address bar, `Ctrl+J` downloads, `Ctrl+K` quick bar, `Esc` close panels.

### Extensions
Install from an extension store link or ID, a `.crx` file, or an unpacked folder. On a store page use the "Add to ARther" button at the bottom right.

## Build

Windows 10 or 11 with the web view runtime (included with current Windows).

1. Install Rust from https://rustup.rs (MSVC toolchain) and the Visual Studio Build Tools with the C++ workload.
2. In the project folder run:

       cargo build --release

3. Run `target\release\arther.exe`. It is a single file: there is no DLL to ship next to it.

If the GNU toolchain says "not a valid Win32 application", point `linker` for `x86_64-pc-windows-gnu` at the self-contained `ld.exe` of your Rust toolchain in `.cargo/config.toml`.

Optional: regenerate the blocker data with `tools/blocker` (`fetch_lists.sh`, then `python3 compile_ub.py`, then `python3 compile_data.py`).

## Status

The interface layer was checked in a headless preview. The Rust sources, including the latest merged additions (data folder choice, open in new window, device identity and proxy, account and private windows), were assembled without a Windows build in the authoring environment, so build once and report anything that fails. Password import and export, encrypted settings and history files, and a private window that wipes its folder on exit are not built yet.

## License

GPL-3.0-or-later. See `LICENSE` and `NOTICE`.
