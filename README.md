![Kadrigo](docs/banner.png)

Kadrigo fills in titles, descriptions and keywords for stock photos and footage. You give it a folder, it gives you back
copies with the metadata inside, ready for Adobe Stock, Shutterstock and other agencies.

The texts can come from AI, using your own Claude API key, or you can type them in yourself. The app is free and open
source, and it runs on Windows 10 and 11.

It's a beta. Read what it wrote before you upload.

![Describing a folder of photos](docs/describe.png)

## Download

Get the installer from the [latest build](../../actions/workflows/windows.yml?query=is%3Asuccess+branch%3Amain): open the
top run and pick **installer** under Artifacts. You need to be signed in to GitHub. Unzip it and run the setup file.

The app isn't signed yet, so Windows may warn you about it. Click "More info", then "Run anyway".

## How it works

Choose a folder with JPG, TIFF, MP4 or MOV files, then click **Describe** or **Write myself**. When the texts look right,
click **Save**. Copies land in a new folder next to the original one, along with CSV files for Adobe Stock and
Shutterstock. The originals stay as they were.

Shooting editorial? Set the city, country and date once and they go in front of every description, for example
`KRAKOW, POLAND – DECEMBER 23, 2026:`.

Everything you describe is kept in History, where you can search it and copy it by hand if an upload form ignores the
metadata.

In commercial files, the AI also points out the brands and texts it can see. Treat it as a hint: small ones can slip
through.

![History of described files](docs/history.png)

## What leaves your computer

Nothing, if you write the texts yourself. With AI, Anthropic gets a photo scaled down to 1024 px or six frames from a
clip, with GPS and camera data removed. Your API key is stored in Windows Credential Manager.

You pay Anthropic for the AI directly. Expect around $0.40 per 1,000 photos in Fast mode and about 20 times more in
Precise, which writes noticeably better.

## Not there yet

- RAW files
- other AI providers
- macOS
- uploading to agencies

Missing something, or found a bug? [Open an issue](../../issues/new/choose).

## Building

Tauri 2, Rust and React. The Windows installer is built on Linux.

```bash
npm install
cargo test -p kadrigo-core   # needs ffmpeg and exiftool
scripts/build-windows.sh
```

There is more in [CONTRIBUTING.md](CONTRIBUTING.md). Security problems go [here](SECURITY.md).

Kadrigo is designed and tested by [Ircys](https://github.com/Ircys), with code written with the help of AI.

## License

[GPL-3.0](LICENSE). Kadrigo comes with [FFmpeg and ExifTool](installer/THIRD-PARTY-LICENSES.txt). The photos in the
screenshots are public domain, from [scikit-image](https://scikit-image.org). This project has no ties to Adobe,
Shutterstock or Anthropic.
