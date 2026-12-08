# Mute RS

A lightweight Windows tool that mutes or lowers the volume of the active game or app with one hotkey.

![Mute RS](assets/screenshot.png)

## Download

[![Download .exe](https://img.shields.io/badge/Download-.exe-2ea44f?style=for-the-badge)](https://github.com/Sklpp3r/Mute-RS/releases/latest/download/MuteRS.exe)

A single portable `.exe`. No installer. Older versions are on the [Releases](https://github.com/Sklpp3r/Mute-RS/releases) page.

Windows SmartScreen may show an "unknown publisher" warning because the exe is not code-signed. Click **More info**, then **Run anyway**.

## Usage

1. Start Mute RS. Pick a hotkey and choose **Mute** or a volume level in **Lower to**.
2. Switch to your game or app and press the hotkey.
3. Press the hotkey again, or click **Unmute** / **Restore** in Mute RS, to bring the sound back.

## How it works

Mute RS uses the same per-app volume control as the Windows Volume Mixer (`ISimpleAudioVolume`). The hotkey is registered with `RegisterHotKey`, and the active app is found with `GetForegroundWindow`.

It does not inject code or DLLs, does not open or read game processes or memory, does not change game files, and does not send keyboard or mouse input.

## Disclaimer

Because Mute RS only uses standard Windows audio settings, there is no known reason for an anti-cheat to flag it. Still, no third-party tool can be guaranteed safe with every anti-cheat. Use it at your own risk. The author is not responsible for bans or any other action taken on your accounts.

## License

MIT © [Sklpp3r](https://github.com/Sklpp3r)
