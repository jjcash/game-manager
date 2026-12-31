# Windows development installer

This is an unsigned development test artifact for Windows 11 x64. Use a
disposable Windows guest and a standard user for installer acceptance.

From `apps/desktop`, run `pnpm test:installer` to check the package configuration
and installer source. Run `pnpm desktop:package:windows-dev` to build the locked x64
executable and the per-user NSIS setup package. The existing
`pnpm desktop:build` command continues to build the unbundled executable for CI.
The first packaging build can download the official tools and the Evergreen
WebView2 offline installer; the package embeds the runtime installer for use
when WebView2 is absent.

Use the same application identity and installation directory for manual upgrades.
Close Game Manager normally before starting setup or uninstall. The installer
refuses downgrades and aborts when it detects an active app or cannot confirm
that the installed executable is available.

Uninstall removes the package files, shortcuts, and its Installed Apps entry.
It retains the library, artwork originals, and restore material under
`%LOCALAPPDATA%\io.github.game-manager.desktop`, or in the separate root set
through `GAME_MANAGER_DATA_DIR`. Removing user data is a separate manual action.
Preserve the library and artwork originals before removing an owned data
directory. Keep exported backups and external game files separate.

The NSIS template derives from
[Tauri CLI 2.12.4 at commit 993038c](https://github.com/tauri-apps/tauri/blob/993038c49185307dfc895ab7657d77ca0d5ed7c7/crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi).
Its original SHA-256 is
`d00089d3b1a2c4a30d7b6e098079100cb8f25e980f84d4515aca4597b95e967d`.
The local changes remove recursive app-data deletion and replace forced process
shutdown with a Restart Manager check that aborts. The template applies the
version gate before the interactive upgrade and maintenance pages as well. Keep the accompanying MIT and Apache 2.0 notices. Review the template against the matching upstream
version when upgrading Tauri CLI.

## Hosted lifecycle check

The [installer lifecycle workflow](../../.github/workflows/installer-lifecycle.yml)
runs for installer-related pull requests. It is separate from the unbundled
Windows quality workflow. The hosted check builds two unsigned test packages
with the same app identity and successive patch versions. It verifies a
per-user install, running-app rejection, upgrade, downgrade rejection,
uninstall, and reinstall. The test uses the application-resolved default
data root and a synthetic library, original artwork, a completed recovery
record, and an inert external file. It checks the installed executable and
registration as well as data integrity and retention. CI prints package
hashes and leaves the packages and fixtures on the disposable runner.

Hosted Windows can run with administrator privileges and UAC disabled. The
guest checks below still cover the standard-user GUI, offline behavior,
SmartScreen, supported schema migrations and interrupted recovery, and the
separate configured data root.

## Guest acceptance before delivery

1. Install as a standard user and launch from Start while offline. Record the
   Windows and WebView2 versions, executable and installer hashes, app-data
   location, and Installed Apps entry.
2. Seed a disposable library with artwork, groups, launch profiles, recovery
   material, backup/export files, and inert game-file sentinels. Record logical
   SQLite state and hashes for files expected to survive.
3. Upgrade between two identified builds in the same directory. Verify the
   recorded data, a supported historical-schema migration, and the startup
   recovery path using a disposable fixture. Check that trying to upgrade or
   uninstall while the app runs leaves it active and leaves records intact.
   Verify an older package is refused before it offers to uninstall the newer one.
4. Uninstall and reinstall. Verify package registrations are removed and then
   recreated, SQLite integrity passes, and the old library, artwork, and
   recovery files reopen. Repeat retention with a separate configured data root
   and confirm external game-file sentinel hashes.
