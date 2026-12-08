# Mute RS

A lightweight Windows tool I made to mute or lower the volume of the active game or app with one hotkey.

![Mute RS](assets/screenshot.png)

## Download

[![Download .exe](https://img.shields.io/badge/Download-.exe-2ea44f?style=for-the-badge)](https://github.com/Sklpp3r/Mute-RS/releases/latest/download/MuteRS.exe)

It's a single portable `.exe`, no installer. You can find older versions on the [Releases](https://github.com/Sklpp3r/Mute-RS/releases) page.

The exe isn't code-signed, so Windows SmartScreen may show an "unknown publisher" warning. Click **More info**, then **Run anyway**.

## Usage

1. Start Mute RS. Pick a hotkey and choose **Mute** or a volume level in **Lower to**.
2. Switch to your game or app and press the hotkey.
3. Press the hotkey again, or click **Unmute** / **Restore** in Mute RS, to bring the sound back.

## How it works

I built Mute RS on the same per-app volume control that the Windows Volume Mixer uses (`ISimpleAudioVolume`). The hotkey is registered with `RegisterHotKey`, and the active app is found with `GetForegroundWindow`.

It doesn't inject code or DLLs, doesn't open or read game processes or memory, doesn't change game files, and doesn't send keyboard or mouse input.

## Disclaimer

Mute RS only uses standard Windows audio settings, so I don't know of any reason an anti-cheat would flag it. Still, I can't guarantee that any third-party tool is safe with every anti-cheat. Use it at your own risk. I'm not responsible for bans or any other action taken on your accounts.

## License

MIT © [Sklpp3r](https://github.com/Sklpp3r)
