# Foreground games on Windows

Based on Overlayed v0.6.2 (5000e290aa9aa37073ead63d5b3b1450005aeb17).
Upstream credits and AGPL-3.0 terms remain in the project.

Open Settings > Games on Windows. Choose a visible app or type its executable name,
such as VALORANT-Win64-Shipping.exe or NMS.exe, then select Add. Enable the
checkbox to limit the HUD to those games. An empty list hides it everywhere.
The system tray Settings and Show Overlayed commands both open Settings in
filtered mode. Disable the checkbox to reposition the HUD or restore normal
manual behavior. Pin and click-through remain separate.

Only executable basenames are matched, ignoring case. This is a display preference,
not an identity or security check. Names and the enabled flag are stored in
foreground-games.json in the app config directory. The process picker lists
visible windows on demand. The worker checks the foreground process every
250 ms while enabled and sleeps indefinitely in manual mode. Unknown or
inaccessible processes hide the HUD. Exclusive fullscreen may prevent an
independent window from appearing. Try borderless mode.

## Build and check

Use Node, pnpm 9.1.1, stable Rust MSVC, Visual Studio C++ Build Tools and
WebView2 on Windows. From the repository root run

    pnpm install --frozen-lockfile
    pnpm --filter desktop build
    cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml games::tests
    pnpm --filter desktop exec tauri build --no-bundle

For the isolated UI check use a fresh checkout without installed workspace
dependencies and install these test packages in the directory above the checkout
(or in a separate directory on NODE_PATH). The test runs the Settings view with
Radix tabs and a simulated Tauri bridge.

    npm install --no-save react@18 react-dom@18 @radix-ui/react-tabs esbuild@0.25 jsdom@24 @testing-library/react@14 @testing-library/user-event@14
    cd <checkout>/apps/desktop
    node scripts/test-games.cjs

Use a disposable Windows profile for manual testing. The executable uses
the upstream application identifier. Do not launch alongside a regular install
in the same profile. Add Notepad.exe and enable the filter. Verify focus stays
in Notepad while typing, Alt+Tab hides the HUD, returning restores it, and
closing Notepad hides it. Repeat pinned and unpinned, restart to check disk
persistence, remove the last item, then disable filtering from the tray.
