# PurpleReign

![platform](https://img.shields.io/badge/platform-macOS-8b5cf6) ![version](https://img.shields.io/badge/version-3.5.0-8b5cf6) ![license](https://img.shields.io/badge/license-MIT-8b5cf6)

A feature-rich, open-source iOS sideloader for macOS by [@shadowh4ck3r](https://github.com/shadowh4ck3r), powered by [SailorsLoot](https://sailorsloot.xyz).

Drop an app, shape it, send it to your device.

> **macOS only for now.** Other platforms may come later, but that is not a promise.

![PurpleReign Workbench](docs/workbench.png)

![PurpleReign Recipe screen](docs/recipe.png)

## Highlights

- **A new interface** with a sidebar: Workbench, Recipe, Accounts, Apple status, Recent apps and Credits.
- **Apple status** checks whether Apple sign-in and each anisette server are answering.
- **A locked device identity** used for setup, sign-in and 2FA, so it stays the same between launches. You can reset it yourself.
- **Settings that update without a rebuild**, read from [`client-config.json`](client-config.json), with a saved copy for offline use.
- **Recent apps**, a history of your installs with device and date.
- **Confetti** when an install finishes.

## Features

- Sign and sideload `.ipa` and `.tipa` apps with your Apple ID
- Change the app name, identifier, version and icon before signing
- Inject `.deb` and `.dylib` tweaks with ElleKit, and add bundles
- Replace Cydia Substrate with ElleKit for iOS 26
- Support older versions, file sharing, iPad fullscreen, Game Mode, ProMotion and Liquid Glass options
- Custom entitlements (with "Only Register Main Bundle")
- Install or export, signed with an Apple ID, ad hoc or not at all
- Auto-refresh (beta) while the app is running
- Device tools: trust your device, install or export pairing files
- Export a P12 certificate
- Menu bar icon and launch on startup

## Download

1. Open the [Actions tab](https://github.com/shadowh4ck3r/PurpleReign/actions/workflows/build-app.yml) (you need to be signed in to GitHub).
2. Open the latest successful **Build macOS app** run.
3. Download `PurpleReign-macos-universal` and unzip it.
4. Open `PurpleReign.dmg` and drag PurpleReign into Applications.

The build runs on Apple silicon and Intel Macs.

The app is not notarized by Apple, so macOS may block it the first time. Go to **System Settings → Privacy & Security** and choose **Open Anyway**.

## Build from source

You need Xcode command line tools and [Rust](https://rustup.rs).

```sh
git clone https://github.com/shadowh4ck3r/PurpleReign.git
cd PurpleReign
cargo run --release -p plumeimpactor
```

## How it works

PurpleReign does what Xcode would do, using your Apple account:

1. Registers your device with Apple and gets a signing certificate.
2. Registers the app and creates a provisioning profile.
3. Applies your changes, such as a new name or tweaks.
4. Signs the app and installs it on your device.

Your Apple ID credentials are sent only to Apple. Sign-in also uses anisette servers, listed in `client-config.json`.

**Free Apple ID limits:** apps expire after 7 days, and Apple limits how many apps you can register. A paid developer account removes the 7-day limit.

## License

MIT. See [LICENSE](LICENSE). Some components have their own licenses in their directories.
