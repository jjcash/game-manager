// SPDX-License-Identifier: GPL-3.0-or-later
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { URL } from "node:url";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const base = JSON.parse(read("../tauri.conf.json"));
const { bundle } = JSON.parse(read("../tauri.installer.conf.json"));
const { scripts } = JSON.parse(read("../../package.json"));
const installer = read("./installer.nsi");

test("development bundling leaves the unbundled app identity and ordinary build separate", () => {
  const overlay = JSON.parse(read("../tauri.installer.conf.json"));
  assert.deepEqual(Object.keys(overlay), ["bundle"]);
  assert.equal(base.identifier, "io.github.game-manager.desktop");
  assert.equal(base.bundle.active, false);
  assert.match(scripts["desktop:build"], /--no-bundle/);
  assert.match(
    scripts["desktop:package:windows-dev"],
    /--target x86_64-pc-windows-msvc/,
  );
  assert.match(
    scripts["desktop:package:windows-dev"],
    /--bundles nsis --no-sign -- --locked$/,
  );
  assert.equal(bundle.active, true);
  assert.deepEqual(bundle.targets, ["nsis"]);
  assert.equal(bundle.useLocalToolsDir, true);
  assert.equal(bundle.windows.nsis.installMode, "currentUser");
  assert.equal(bundle.windows.allowDowngrades, false);
  assert.equal(bundle.windows.webviewInstallMode.type, "offlineInstaller");
  assert.match(installer, /RequestExecutionLevel user/);
  assert.match(installer, /DeleteRegKey HKCU "\$\{UNINSTKEY\}"/);
  assert.match(installer, /!insertmacro MUI_UNPAGE_CONFIRM/);
  for (const [source, target] of Object.entries(bundle.resources)) {
    assert.match(target, /^licenses\/Tauri-.*\.txt$/);
    assert.ok(read("../" + source).trim());
  }
});

test("uninstall only removes declared package files and retains app data", () => {
  const uninstall = installer
    .split("Section Uninstall\n")[1]
    .split("SectionEnd")[0];
  assert.doesNotMatch(
    installer,
    /DeleteAppData|ConfirmShow|^\s*RmDir\s+\/r\b/im,
  );
  assert.doesNotMatch(
    uninstall,
    /\$APPDATA|\$LOCALAPPDATA|GAME_MANAGER_DATA_DIR/,
  );
  assert.match(uninstall, /Delete "\$INSTDIR\\\$\{MAINBINARYNAME\}\.exe"/);
  assert.match(uninstall, /Delete "\$INSTDIR\\uninstall\.exe"/);
  assert.match(uninstall, /RMDir "\$INSTDIR"/);
});

test("installer aborts on open app or uncertain Restart Manager status", () => {
  const guard = installer
    .split("!macro RequireAppClosed executablePath\n")[1]
    .split("!macroend")[0];
  assert.match(guard, /StrCpy \$AppFilesAvailable 0/);
  assert.match(
    guard,
    /RmGetList[\s\S]+\$0 = 0[\s\S]+\$1 = 0[\s\S]+StrCpy \$AppFilesAvailable 1/,
  );
  assert.match(guard, /!insertmacro RestartManager_EndSession/);
  assert.match(guard, /AppFilesAvailable != 1[\s\S]+SetErrorLevel 1\s+Abort/);
  assert.doesNotMatch(
    installer,
    /!insertmacro CheckIfAppIsRunning|RmShutdown|TerminateProcess/,
  );
  assert.match(
    installer,
    /reinst_uninstall:\s+!insertmacro RequireAppClosed[\s\S]+ExecWait/,
  );
  assert.match(
    installer,
    /Section Install\n[\s\S]+!insertmacro RequireAppClosed[\s\S]+File "\$\{MAINBINARYSRCPATH\}"/,
  );
  assert.match(
    installer,
    /Section Uninstall\n[\s\S]+!insertmacro RequireAppClosed[\s\S]+Delete "\$INSTDIR\\\$\{MAINBINARYNAME\}\.exe"/,
  );
});

test("an older installer aborts before any maintenance or uninstall page", () => {
  const startup = installer
    .split("Function .onInit\n")[1]
    .split("FunctionEnd")[0];
  const policy = startup
    .split('!if "${ALLOWDOWNGRADES}" == "false"')[1]
    .split("!endif")[0];
  assert.match(
    policy,
    /Call FindWixInstall[\s\S]+ReadRegStr[\s\S]+SemverCompare/,
  );
  assert.match(policy, /\$\{If\} \$R0 = -1[\s\S]+SetErrorLevel 1\s+Abort/);
  assert.doesNotMatch(
    policy.split("Call FindWixInstall")[0],
    /\$\{Silent\}|\$PassiveMode|\$UpdateMode/,
  );
  assert.match(startup, /!insertmacro RequireAppClosed/);
});
