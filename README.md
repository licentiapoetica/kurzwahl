# Kurzwahl

A lightweight SIP softphone for Linux: a Rust and Qt 6 port of
[MicroSIP](https://www.microsip.org) 3.23.7. Windows support is dropped entirely.

![Kurzwahl's dial pad in the system style (KDE Breeze Dark)](docs/screenshot.png)

- **SIP and media:** [PJSIP](https://www.pjsip.org) (pjsua), the same stack MicroSIP
  uses, linked statically through the `pjsua-sys` crate in this repository.
- **UI:** Qt 6 Quick Controls via [CXX-Qt](https://github.com/KDAB/cxx-qt). Kurzwahl
  uses KDE's desktop style when it is installed and Fusion otherwise, takes its icons
  from the system theme, and lives in the system tray.
- **Data:** stays compatible with MicroSIP. The settings use the same INI keys, the
  call history uses the same SQLite `call_log` schema, and contacts use the same
  `Contacts.xml` format.

## Building

Requirements (Arch package names): `rust`, `qt6-base`, `qt6-declarative`, `clang`,
`pkgconf`, and the libraries pjproject links against: `alsa-lib`, `opus`, `libsrtp`,
`speex`, `speexdsp`, `gsm`, `openssl`, `util-linux-libs` (uuid), `opencore-amr`.
Optional: `qqc2-desktop-style` for the native KDE look.

pjproject is not packaged in Arch's official repositories, so build a static copy
into `./.deps/pjproject` first:

```sh
scripts/build-pjproject.sh        # once; takes a few minutes
cargo build --release
```

`pjsua-sys` looks for pjproject in `$PJPROJECT_DIR`, then in `./.deps/pjproject`, then
through `pkg-config` (a system-wide install, e.g. the AUR package).

To install to `~/.local`, with a desktop entry, an icon, and handlers for
`sip:`/`tel:`/`callto:` links:

```sh
scripts/install.sh            # or: scripts/install.sh /usr/local
```

## Usage

```
kurzwahl [--minimized] [NUMBER | sip:URI | tel:NUMBER | callto:NAME]
kurzwahl --answer | --hangupall
```

Only one instance runs at a time. Later invocations hand their number or command to the
running instance over `$XDG_RUNTIME_DIR/kurzwahl.sock`. MicroSIP's `/answer`,
`/hangupall` and `/minimized` spellings are accepted as well.

Files:

| What | Where |
|---|---|
| Settings and accounts | `~/.config/kurzwahl/kurzwahl.ini` (mode 0600) |
| Window geometry | `~/.config/kurzwahl/kurzwahl.conf` |
| Call history | `~/.local/share/kurzwahl/calls.db` |
| Contacts | `~/.local/share/kurzwahl/Contacts.xml` |
| SIP log (if enabled) | `~/.local/share/kurzwahl/kurzwahl.log` |
| Recordings | `~/Recordings/Kurzwahl` (configurable) |

### Coming from MicroSIP

- **Settings:** use *Menu → Import / export → Import MicroSIP settings…* and pick your
  `MicroSIP.ini`. MicroSIP stores passwords encrypted with a key that is not in its
  public source, so you have to re-enter them.
- **Contacts:** import MicroSIP's `Contacts.xml` (or a CSV) in the same menu.
- **Call history:** import MicroSIP's call database there too.

## What was ported

- Several accounts, one of them active, plus the serverless local account for direct IP
  calls.
- Account options: UDP/TCP/TLS, proxies, SRTP, DTLS-SRTP, ICE, STUN, DNS SRV, public
  address, keep-alive, NAT rewrite, session timers, hidden caller ID, dialing prefix and
  MicroSIP's dial-plan syntax.
- Calls: post-dial DTMF (`100,,1234`), redial, hold, mute, speaker and microphone
  volume, DTMF (auto, in-band, RFC 2833 or SIP INFO, with local key tones), blind and
  attended transfer, connecting two calls, conferences, WAV recording (manual or
  automatic), and automatic hang-up.
- Incoming calls follow MicroSIP's rules:
  - **Do not disturb:** calls still arrive and are listed in the main window, but without
    ringtone, popup window or tray notification; turning it off while a call is waiting starts the ringing.
  - **Rejection:** the "deny incoming" modes, a second call from the
    same party, the call-waiting setting and the concurrent-call limit.
  - **Auto answer:** via the menu toggle, for every call, or when the caller asks for it
    (`X-AUTOANSWER`, `Call-Info: answer-after=`), with a delay and a number filter.
  - **Forwarding:** by 302 redirect, with an optional delay.
  - **Caller information:** `P-Asserted-Identity` / `Remote-Party-ID` caller ID and
    `Diversion` info.
- Sounds: ringtone (the built-in one or your own WAV) on a separate ring device,
  ringback, call-waiting tone, hang-up and message tones.
- Contacts with favourites and presence (BLF); call pickup through the feature code.
- Call history with search and a missed-calls filter, and CSV export.
- SIP MESSAGE chat, the voicemail indicator (MWI), and the speed-dial buttons with all
  of MicroSIP's actions.
- Event hooks that run a command on outgoing, incoming, ring, answer, busy, start and
  end events.
- A tray icon with notifications and a small always-on-top window for each ringing call.

## Skins

*Menu → Skin* (or *Settings → General → Skin*) switches between:

- **System style:** the full window with tabs for the dial pad, contacts, history and chat.
- **Sketch:** a hand-drawn dial pad on white paper. The green handset dials or answers,
  the red one hangs up or declines, and the gear opens the menu. Contacts, history and
  chat are only in the system style.
- **Retro:** a monochrome candybar phone with an 84×48 dot-matrix LCD. The Navi key
  under the screen does what its LCD label says (Menu, Call, Answer, Hold/Resume,
  End). The C key deletes a digit (hold: clear), declines or ends a call. The up/down
  rocker steps through recent numbers, or sets the volume during a call. The window has
  no frame and is transparent around the phone: drag the phone to move it, right-click
  it for the menu (which then also offers *Hide window*). Holding 1
  calls voicemail, holding 0 types `+`. On a keyboard: digits, Enter = Navi,
  Escape = C, arrow keys = rocker.

The sketch artwork is generated by `scripts/gen-sketch-skin.py` (rerun it after editing
the shapes; the output is deterministic).

## Not ported

- **Windows-only parts:** registry integration, jump lists, the HID headset support, the
  Windows audio device notifications, power and session events, the self-updater, and
  the WebView build.
- **Features:**
  - video calls
  - the remote users directory
  - the port knocker
  - MP3 recording (Kurzwahl records WAV)
  - UI translations (strings are marked with `qsTr`, but there are no catalogues yet)
- **Automatic re-registration after a network change.** Use *Menu → Reconnect*; SIP
  keep-alives cover most NAT timeouts.
- **Encrypted passwords.** MicroSIP's password encryption is not ported. Passwords are
  stored in the INI file, which only your user can read.

## Development

```sh
cargo test                       # unit tests: URI/dial plan/INI/history/contacts/IPC, and QML↔Rust key checks
KURZWAHL_DEBUG=1 kurzwahl        # pjsip log to stderr
KURZWAHL_NULL_AUDIO=1 kurzwahl   # no sound card needed
KURZWAHL_SCREENSHOT=/tmp/shot@3000@1235 QT_QPA_PLATFORM=offscreen kurzwahl   # screenshots (optional typed number), then quit
```

Layout:

```
pjsua-sys/        bindgen FFI to pjsua
src/core/         pure logic: SIP URIs, dial plan, settings (INI), call log, contacts, tones
src/sip/          pjsua wrapper (engine.rs) and callbacks → events
src/app/          controller: MicroSIP's call handling, independent of the UI
src/ui/phone.rs   the Phone QObject exposed to QML
src/native/       a little C++ for Qt setup that CXX-Qt does not cover
qml/              the user interface
```

## License

Kurzwahl is written by Kibi Kelburton. It is licensed GPL-2.0-or-later, like MicroSIP
(see `COPYING`), and based on MicroSIP, © 2011–2026 MicroSIP (www.microsip.org).
