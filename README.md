<p align="center"><img src="logo.png" width="108" alt="Omni Explorer logo"></p>

# Omni Explorer 0.9.5

**Free Air Explorer alternative for Windows x64 — Skip the ZIP. Transfer straight to your PC.**

A dark, dual-pane file manager built with Rust, egui and rclone. Stop waiting for Google Drive to split and zip huge folders: browse cloud files on the left, your computer on the right, and drag in either direction to copy.

<p>
  <a href="https://github.com/rohitm1234/omni-explorer/releases/download/v0.9.5/Omni-Explorer-0.9.5-Setup.exe"><strong>Download 1-click Setup.exe</strong></a>
  &nbsp;·&nbsp;
  <a href="https://rohitm1234.github.io/omni-explorer/">GitHub Pages</a>
  &nbsp;·&nbsp;
  <a href="https://omni-explorer.web.app/">Website</a>
  &nbsp;·&nbsp;
  <a href="https://buymeacoffee.com/rohitmamodia"><img src="https://img.shields.io/badge/Buy%20me%20a%20coffee-FFDD00?style=flat-square&logo=buy-me-a-coffee&logoColor=black" alt="Buy me a coffee" align="absmiddle"></a>
</p>

Omni Explorer is free and open source. If it saves you time, you can [support Rohit with a coffee](https://buymeacoffee.com/rohitmamodia). Donations are optional and unlock no extra features. The link opens Buy Me a Coffee in your browser.

## Run the Windows release

Extract the whole ZIP and open **Omni Explorer.exe**. Keep rclone.exe in the same folder. The portable app is unsigned. No Omni account or subscription is required. Storage providers apply their own permissions and quotas.

## Connect Google accounts

1. Choose **Add Google Drive**, or press **Ctrl + K** and select **Add Google Drive**.
2. Omni uses your Google display name and profile picture automatically. Matching names are distinguished by email. Initials appear if the picture is unavailable. Use the refresh icon in Accounts to retry profile loading.
3. In **Standard**, with a saved Desktop OAuth client, select **Continue with Google** and choose the intended account in the browser. Each account authorizes separately. If you use multiple saved clients, choose which one to use.
4. In **Advanced**, [create a Desktop OAuth client](https://rclone.org/drive/#making-your-own-client-id) and drop the downloaded JSON onto the setup window or paste its local path. Select **Continue with Google**. Portable downloads contain no client credentials. This app requests Google Drive read and write access for transfers. If the project is in testing, add each intended Google account as a test user.
5. Repeat for more accounts. Click tabs or press **Ctrl + 1** through **Ctrl + 9**. The current folder for each tab is remembered for this session. Use **Accounts** at small window heights or to see other rclone locations.

Existing RZE Explorer connections remain available under the same Windows user. Google client settings are read from the old RZE Explorer clients directory and the new Omni Explorer clients directory. The app can also start rclone setup for OneDrive and Dropbox.

## Workspace

- Drag tabs to reorder. Swipe horizontally on the strip or press Ctrl+1 through Ctrl+9. The × or Ctrl+W closes a tab while keeping the account connected. Use Undo, Ctrl+Shift+T or Accounts to reopen it. Each account keeps its own folder during the session. An incomplete legacy account can be hidden this way. Signing in again creates a separate connection.
- Open Settings with the gear to set a colour for each drive, bookmark folders, set a bandwidth limit in MiB/s per new job or enable sidebar reveal on hover. The upper-left menu toggles shared locations. Find an owner by email, select Folders or browse Workspace Shared drives where available.
- Ctrl+K opens commands. F11 toggles focus mode. Search includes names in the open PC folder and scans the My Drive trees of connected Google accounts including hidden tabs, returning up to 250 matches per account. Large drives take longer. Choose a match to browse its folder. Each pane has a local name filter and a file type menu. F5 refreshes.
- Space or double-click opens Quick Look for a selected file. Text previews read up to 64 KiB. Local thumbnails, video details and silent proxy clips (up to six seconds) use optional, separately installed FFmpeg and FFprobe. Put them on PATH or use the Windows WinGet links directory. Enable local details under the gear for resolution, duration, frame rate and codec. Select clips on the right and choose **Compare selected PC videos** in the command palette for a table. Cloud previews fetch up to the first 48 MiB on request. Some formats require the full file, including videos with metadata at the end.

Unavailable Google profiles stay hidden in Accounts, tabs and search. Open Accounts or press F5 to check again. This leaves the saved sign-ins intact.

## Right-click menus

- Choose **Open in Explorer** on a local item or a transfer with a PC endpoint. Files are highlighted in Windows File Explorer. Folders open directly. For a pending or paused download whose file does not exist yet, Omni opens the destination folder.

- Right-click a file or folder on either side. Right-clicking a selected item keeps your selection. Copy names or paths, upload or download the selection, open a folder, bookmark it or preview a file. The cloud pane also offers copying to another account. Select local videos to compare their details.
- Right-click a transfer row or the active file in the bottom bar. Active downloads can pause, resume or cancel. Waiting jobs can be held individually. Cancelled and failed jobs offer Retry. Interrupted jobs offer Resume. Open the source or destination folder, copy the destination path or remove a finished entry from history. Removing history leaves files alone.
- Pause retains progress. Cancelling an active download discards the current partial file. Retry starts the cancelled file again and skips completed files. Uploads and the upload phase of a cloud copy support cancellation.

## Transfers

- Cloud is on the left, PC on the right. Double-click folders to enter. Ctrl-click toggles selections and Shift-click selects ranges. Drag files or folders between panes to copy into the currently displayed folder. A folder row under the pointer does not change the destination.
- Select a regular destination folder in the other cloud tab first. Shared views fall back to the account root shown in the copy dialog. Return to the source tab, select items, press Ctrl+K and choose **Copy selection to another drive**. Confirm the destination shown. Omni downloads the whole selected item to Windows Temp and uploads it to the other account. Allow enough disk space and bandwidth for both stages. The original stays in place.
- When a selected file matches a file in the destination listing, compare checksums if available, skip, keep both with a numbered name, or replace explicitly. Folder merges and copies between cloud drives skip existing names. Local downloads check available space against known file sizes.
- The bottom bar shows transfer speed, progress and estimated time. On wide windows it also shows the network adapter link rate. Click the list icon for queue and history. Hold queue delays new work. Pause and resume downloads with the round button. Uploads can be cancelled and retried.
- Choose **Save queue and exit**, then **Resume** in the queue after reopening. Files with known size and MD5 can reuse verified partial data. Files without those details, uploads and staged drive copies can restart. Retry uses skip-existing protection. Provider-generated exports can lack range support. Verify important copies before removing originals.
- The queue, up to 100 recent entries, preferences and bookmarks are saved locally in %LOCALAPPDATA%\Omni Explorer\workspace.bin using Windows DPAPI. Use only one instance at a time. Local .omni-*.part files and temporary copies are unencrypted. See the bundled privacy notice for cleanup.

## Build and test

Use Windows x64, a recent stable Rust toolchain with edition 2024, and a Windows resource compiler. The tested build used Rust GNU with MinGW-w64 including windres. Download [rclone](https://rclone.org/downloads/) separately. The tested release uses rclone 1.76.1.

~~~powershell
cargo build --release --locked
Copy-Item C:\tools\rclone.exe target\release\rclone.exe
$env:OMNI_TEST_BIN = (Resolve-Path target\release\rclone.exe).Path
cargo test --release --locked
.\target\release\omni-explorer.exe
~~~

Adjust the rclone path for your machine. Unit tests use generated temporary files and simulated account names. Use an isolated rclone test configuration for development.

## Privacy and contributions

Keep the rclone configuration, OAuth files, account labels and real file listings out of source control. From v0.7, new connections use separate encrypted rclone configurations in %LOCALAPPDATA%\Omni Explorer\connections. Windows DPAPI protects each key and saved client settings for your Windows user. Old labels are ignored. Your original JSON and any earlier labels remain readable. Earlier rclone accounts and prior client files are unchanged and may be unencrypted. For a new Google Drive connection use **Accounts → trash icon → Remove from this PC**. To revoke Google access also use [Google Account connections](https://myaccount.google.com/connections). See [Privacy](src/privacy.txt) and [Terms](src/terms.txt) in the source or in the Google setup window. Contact rzemediacreations@gmail.com for support and privacy requests. Share only the source or portable release ZIP.

When contributing, describe the change, run cargo fmt and the tests, and use fictional data in screenshots. Include recovery steps and tests for any feature that changes or deletes user files.

## License

Omni Explorer's original code is available under the MIT license. See LICENSE and THIRD-PARTY-NOTICES.txt. The generated logo is included with this project. rclone is distributed as a separate executable in the portable build. Its [source](https://github.com/rclone/rclone/tree/v1.76.1) and dependency terms are separate.
## Windows 0.9.5 preview

Run the per-user Setup executable for desktop and Start menu shortcuts. Close the previous installed version first. Windows Settings > Apps > Installed apps removes program files and keeps your saved accounts and queue. Portable users should keep OmniTools.exe and rclone.exe beside the main executable.

During a transfer, close the window and choose **Keep transferring in tray**. Click the notification area icon to return. Keep the PC awake.

Settings > Transfers offers two optional startup actions.

- Resume interrupted downloads to local destinations. Existing destinations are left for manual review. A held queue and individually paused jobs stay held. Partial files can be reused when size and checksum match. Other downloads may restart. Uploads and cloud copies require manual restart.
- Check for updates. The Windows helper checks a signed release manifest over HTTPS and asks before downloading setup. After download, exit Omni to install. Portable users can install a separate copy. Windows Authenticode signing is not included.

The UI and transfer engine are Rust. The optional Windows helper uses the installed .NET Framework 4.5 or newer. Run BuildWindows.ps1 from the source directory and place OmniTools.exe beside the Rust executable. BuildWindows.ps1 -Setup embeds the packaged Windows ZIP from ../../outputs. Release.cs contains the public verification key. Keep your own private release key outside the source tree if distributing a fork.

Public Drive link preview
Open Settings > Transfers > Download public Drive link, or Ctrl+Shift+V. Paste a public file or folder link and select a local destination. Items are saved under their Drive names directly in the chosen destination. Google may reject private, restricted or quota-limited links. Signed-in account fallback is not included in this preview.
Pause and resume restart the request using saved partial data where supported. Cancelling a public link transfer removes its temporary download. Folder progress shows bytes present, including previous runs, and total size may be unavailable until completion.
Keep the DriveLink subfolder beside Omni Explorer.exe. It bundles gdown 7.0.1 and Python, so Python installation is unnecessary. Optional helper increases package size.
## Chrome extension

The Windows installer includes the optional Chrome extension. In Chrome, open chrome://extensions, enable Developer mode, select Load unpacked, and choose the included chrome-extension directory. Use the arrows on Drive file cards or Download folder beside the folder name to send a transfer to Omni. A second launch reuses the current window.

### Bundled Google sign-in and Chrome setup

The Windows packages include Omni's Desktop OAuth client, so users can choose Sign in with Google without generating a JSON file. Google verification and project audience restrictions still apply. Chrome setup is offered by the installer and is also available in Settings > Transfers > Set up Chrome extension. Chrome requires Load unpacked once per profile.
