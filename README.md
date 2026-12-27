# Kotya

A desktop cat for Linux and Windows, built in Rust. Choose a cursor or keep your system pointer and let the cat follow it. Sound starts muted.

![Kotya playground and coat picker](docs/playground.png)

## Try it

Download a package from [GitHub Releases](https://github.com/master-of-zen/kotya/releases/latest).

- **Windows x64** — Download the file ending in `-windows-x86_64.exe` and double-click it. That one file includes everything Kotya needs. You can move or rename it, or make a shortcut to it. The build is unsigned.
- **Linux x86-64** — Extract the tarball and run `./kotya`. For an application menu entry, run `./install.sh`. It installs for your account and leaves autostart unchanged.

For the playground alone, use `./kotya --preview` on Linux. On Windows you can rename the download to `kotya.exe` and run `.\kotya.exe --preview` in PowerShell.

To run from a Linux source checkout with the development packages installed, use the following commands.

```sh
cargo build --release --locked
./target/release/kotya --preview
./target/release/kotya
```

Choose **Pause** to restore the arrow. The close button hides the window when a compatible tray is available. Reopen it by clicking the tray cat or running the command again. **Quit Kotya**, Ctrl+Q or `kotya --quit` exits the desktop app. A separate preview instance has its own quit button and responds to `kotya --preview --quit`.

| Command | Result |
| --- | --- |
| `kotya --tray` | Start in the tray when available |
| `kotya --pause`, `kotya --resume` | Switch the overlay off or on |
| `kotya --toggle` | Toggle it from a desktop shortcut |
| `kotya --status` | Print the backend, pointer mode, movement, coat, face, cursor style and current action |

If Kotya loses contact with the desktop, the system pointer returns and Kotya tries to reconnect automatically. While the settings window says **Desktop offline**, choose **Retry**, reopen Kotya or run `kotya --resume` to try immediately. If you paused Kotya, choose **Resume** to turn him back on.

Preview mode leaves your saved preferences unchanged. On Windows the settings file is normally `%LOCALAPPDATA%\kotya\settings.json`. On Linux it lives in `$XDG_CONFIG_HOME/kotya/settings.json`, normally `~/.config/kotya/settings.json`. To remove the Linux installation, quit and run `./install.sh --remove`. Preferences are kept.

## Play

Choose **Pull** or **Chase** under **Movement**. Pull keeps Kotya close on a short, springy trail. In Chase, he runs faster the farther he falls behind. After a long sprint he crouches, leaps and lands with both paws at the pointer. Move the mouse midair to dodge him and he'll turn around and chase again. If you click during the chase, he taps when he catches up.

**Turn speed** controls how quickly Kotya faces a new direction. Each mode remembers its own setting from 10% to 100%. Pull starts at 50% and Chase at 100%. Even at full speed, Kotya turns in an arc when you move the pointer through him.

**Chase speed** changes his running pace from 25% to 200% of the usual speed. It starts at 100% and only applies in Chase mode. Pounces and paw taps keep their usual timing.

In both modes, the pointer can move up to 10 pixels around a resting cat or 24 pixels while he's curling up or asleep. Small adjustments leave him in place and let his nap timer run. A longer movement wakes him where he fell asleep. A long dash in Chase mode gets him running right away.

Kotya stops on the side he approached from, facing the pointer. Near a screen edge he shifts along the edge to leave room for his paws. **Cursor gap** sets that space as a percentage of his size. The default of 4% puts the dot within a short tap. With a wider gap, Kotya keeps the same short stroke and a gold ripple marks the click. Both movement modes work with any cursor style or the system pointer.

| Gesture | Cat reaction |
| --- | --- |
| Move slowly or quickly | Walk or run in Pull mode. Run and pounce over longer distances in Chase mode. |
| Left or right click | Tap forward with the matching paw while his body stays still. Hold to keep the paw down. |
| Middle click | Tap both front paws together on either side of the pointer. Hold to keep them down. |
| Drag with the left button | Carry a ball of yarn |
| Scroll | Roll with the wheel |
| Shake gently or sharply | Purr and turn with hearts, or spin and fall |
| Change output volume or mute | Meow, with an optional sound |
| Wait | Sit, stretch, curl up and nap. A small nudge lets him sleep. |
| An app requests a recognized busy cursor | Show loading dots |

Click an action below the playground to try it. **Sprite sheet** samples all 18 animations. Select one to open **Mechanism**, with eight directions, frame stepping, speed controls and an optional joint overlay.

![Ginger in the Mechanism view](docs/mechanism.png)

## Choose a cursor

Open **Playground → Cursor** to choose **Dot**, **Arrow**, **Ring**, **Crosshair**, **Paw** or **Heart**. The default is the gold dot. Aim with the tip of the arrow or the center of any other style. The cursor shrinks around the click point when Kotya taps.

Adjust **Cursor size** from 50% to 200% independently of **Cat size**. The click point stays fixed. Switch **Replace pointer** off to use your system pointer. Turn it back on to restore your chosen style and size.

![Kotya's six cursor styles with Paw selected](docs/cursors.png)

## Choose a face

In **Playground**, switch between **Coat** and **Face** above the portraits. Each thumbnail shows how the choice looks with your other selection. Mix six coats with seven faces for 42 combinations. **Classic** keeps Kotya's original look. Pick **Midnight** and **Simple** for a dark silhouette with two gold rings for eyes.

Simple keeps the face bare except for the eyes. The other presets also vary his cheeks, nose and mouth. Kotya keeps his features as he blinks, taps, pounces, meows and sleeps. The desktop app remembers both choices and uses them for the tray icon too. In `--preview` you can try every combination without changing your saved cat.

![All seven faces on each coat](docs/faces.png)

## Windows support

The single executable targets 64-bit Windows 10 and Windows 11. On first launch it unpacks the app and GTK libraries into `%LOCALAPPDATA%\kotya\runtime` (about 60 MB per build). It works offline without administrator rights and leaves the download folder untouched. Later launches reuse that copy and repair missing or damaged files automatically.

If you're upgrading from the ZIP, quit the old cat first, then open the new EXE. Your preferences carry over. To remove Kotya on Windows, quit, delete the downloaded EXE and remove `%LOCALAPPDATA%\kotya\runtime`. Keep `settings.json` if you want your preferences for a future install.

Kotya uses click-through windows and listens for mouse buttons and scrolling while the desktop cat is active. When **Replace pointer** is on, Kotya uses [Windows cursor visibility controls](https://learn.microsoft.com/en-us/windows/win32/api/magnification/nf-magnification-magshowsystemcursor). If Windows cannot hide the pointer, Kotya follows it in companion mode. You can still try all six cursor styles in the playground. Pause or quit to restore the normal pointer.

The notification area icon opens settings. Right-click it to pause, change sound or quit. Kotya checks the default audio output for volume and mute changes. It never records audio or adjusts system volume.

## Linux support

- **Plasma Wayland** uses a temporary KWin script with a small native Qt adapter. Kotya checks the running KWin version against the build version before loading it. Rebuild against the installed development files after a KWin upgrade. Sign back into Plasma first if the session is still on the previous version. The included build was tested with KWin 6.8.4.
- **X11** needs a compositor, a 32-bit visual, XInput 2, Shape and XFixes. Build with `cargo build --release --locked --no-default-features` to omit the KWin adapter and its build dependencies.
- **Other Wayland desktops** can use the playground. Desktop tracking requires KWin. If a backend cannot start, Kotya shows a preview with the reason in the footer.
- **Audio** uses a PulseAudio-compatible server, including PipeWire with pipewire-pulse. Kotya observes default output volume changes and plays two bundled sounds. It never records audio or sets the system volume.

The overlay has an empty input region. Applications receive the actual clicks and drags. The animation, controls, rendering, desktop overlays and audio run in Rust with GTK 4, Cairo, smithay-client-toolkit and x11rb. The Qt adapter in `kwin/` exposes pointer position, button, scroll and busy states over the local session bus. It manages cursor visibility in the compositor and suspends for screen locking. It restores the arrow if Kotya disconnects or stops renewing its 1.6-second timeout. Closing normally unloads the script. Its files live under `$XDG_RUNTIME_DIR/kotya`. No global cursor theme, input-device permissions or permanent KWin settings change.

## Build and check on Linux

Use a current Rust toolchain with Cargo, a linker, pkg-config, GTK 4.10+, GLib 2.80+, Cairo and libpulse. The default Plasma build also needs CMake 3.22+, a C++ compiler, Qt 6, KWin 6 development files and its KDE Frameworks dependencies. On Arch the main packages are `base-devel`, `gtk4`, `libpulse`, `cmake`, `extra-cmake-modules`, `qt6-base`, `qt6-declarative` and `kwin`.

```sh
cargo test --locked
cargo test --locked --no-default-features
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --check
./tools/package.sh
```

The packaging script puts the executable, installer, launcher, icon, documentation and license under `out/`. From source, `./packaging/install.sh` installs the release build.

For the optional desktop tests, build the default release first. Both tests create a temporary home, isolated D-Bus session and Xvfb display. They need Bash, dbus-run-session, xvfb-run and xauth. The X11 test adds xcompmgr and xdotool. The Plasma test adds kwin_wayland with the virtual backend and qdbus6.

```sh
./tests/desktop.sh x11
./tests/desktop.sh plasma
```

## Build the single Windows executable from Linux

Use Rust with the GNU Windows target, MinGW-w64 GCC and windres, pkg-config, Python 3.9+, curl, bsdtar, GNU objdump and glib-compile-schemas. The packaging script downloads the MSYS2 packages listed in `tools/windows-gtk.lock`, verifies their hashes, checks the DLL dependencies and includes the licenses and source locations.

```sh
rustup target add x86_64-pc-windows-gnu
./tools/package-windows.sh
```

The distributable EXE appears in `out/`. The script builds the GTK app first, then embeds it with its libraries and resources in a Rust launcher that depends only on Windows system DLLs.

Run `cargo test --locked --no-default-features --features windows-bundle --bin kotya-launcher` to test the cache. On a fresh Windows desktop, put the EXE in an empty folder and run `pwsh -File tests/windows.ps1 -Exe .\path\to\kotya.exe` to check first launch, relaunch, pause, resume, preview and quit. The manual **Test portable Windows release** workflow runs the same checks on a GitHub release asset after verifying its SHA-256.

## Credits

Kotya is an independent implementation inspired by [Cat Cursor](https://www.catcursor.space/) and the supplied demonstration video. The cat is drawn procedurally. The meow and purr were generated for this project with Sound, then trimmed and leveled. Kotya contains no files from the commercial app and does not import its paid pet packs.

Code license is [GPL-3.0-or-later](LICENSE).
