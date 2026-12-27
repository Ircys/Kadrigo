![Kadrigo](docs/banner.png)

[![Version](https://img.shields.io/github/v/release/Ircys/Kadrigo?label=version&color=f0a53a)](../../releases/latest)
[![Tests](https://img.shields.io/github/actions/workflow/status/Ircys/Kadrigo/windows.yml?branch=main&label=tests)](../../actions/workflows/windows.yml)
[![License](https://img.shields.io/github/license/Ircys/Kadrigo?color=555)](LICENSE)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-555)

**English** · [Polski](README.pl.md)

# Kadrigo: keywords and metadata for stock photos and videos

Kadrigo is a free Windows app that writes titles, descriptions and keywords for your stock photos and 4K clips, with AI or
without it. Give it a folder and it gives you back copies with the metadata inside, plus CSV files for Adobe Stock,
Shutterstock and other microstock agencies.

<a href="https://github.com/Ircys/Kadrigo/releases/latest/download/Kadrigo-setup.exe"><img src="docs/download.png" height="56" alt="Download for Windows"></a>

Open source, in English and Polish.

![Choosing a folder, describing six files and saving them](docs/demo.gif)

<sub>Sample files. The wait for the AI is shortened.</sub>

**[Watch the one-minute video](https://youtu.be/b76wdj0wFk8)** or visit the [website](https://ircys.github.io/Kadrigo/).

## What it does

- **Describes photos and 4K clips with AI**, or lets you type everything yourself
- **Leaves your originals alone.** The descriptions go into copies
- **Prepares CSV files** and checks your files against the rules of 9 agencies
- **Points out problems before the agency does:** brands, people, blurry shots, shots that look almost the same
- **Changes many files at once:** keywords, places, licenses, your own templates
- **Fixes the files too:** trims, stabilizes and slows down clips, removes logos and sensor dust, straightens horizons

| Compare similar shots | Find brands |
| --- | --- |
| ![Two similar shots side by side](docs/compare.png) | ![A brand found in a clip](docs/brands.png) |
| **Remove a text or a logo** | **Clean sensor dust** |
| ![Marking a text on a photo](docs/retouch.png) | ![Dust spots found in the sky](docs/dust.png) |

All of it is described in the [guide](docs/guide.md).

## How it works

1. **Choose a folder** and click **Describe**. If you know where the pictures were taken, tell the AI in the notes.
2. **Read the descriptions** and change what you want.
3. **Click Save** and upload the copies to your agencies. The CSV files are in the same folder.

## Agencies

Tested with real uploads: **Adobe Stock** and **Shutterstock**.

Also supported: Pond5, Magnific (Freepik), iStock, Depositphotos, 123RF, Vecteezy, Dreamstime and Alamy. These
haven't been tested with a real upload yet, so start with one file. The [guide](docs/guide.md#agencies) says what works with each.

## Download

**[Download Kadrigo for Windows](../../releases/latest/download/Kadrigo-setup.exe)** and open the file. It works on
Windows 10 and 11. The link always leads to the newest version that has passed all tests. Older versions, starting with 0.24.0, are in
[Releases](../../releases), and the [changelog](CHANGELOG.md) says what changed.

It's an alpha: new versions come out often, and some things will still change. Read the descriptions before you upload.

## Questions

<details>
<summary><b>Why does Windows warn me about the installer?</b></summary>

The app isn't signed yet, and Windows warns about every program like that. Click **More info**, then **Run anyway**. The code is open,
and every [release](../../releases/latest) lists the SHA-256 of its installer, so you can check that you have the same file.
</details>

<details>
<summary><b>How much does the AI cost?</b></summary>

The app is free. You pay the AI company directly, with your own API key. With Claude, 1,000 photos cost about $0.30 in Fast
and about $6 in Precise. You can set a monthly limit in the app. A [model on your own computer](docs/guide.md#choosing-the-ai)
is free, but it needs a good graphics card and more corrections.
</details>

<details>
<summary><b>Can I use it without AI?</b></summary>

Yes. Click **Write myself**. Templates, CSV files, trimming, retouching and the agency checks work without AI.
</details>

<details>
<summary><b>What leaves my computer?</b></summary>

Nothing, if you don't use AI or run a local model. Otherwise the AI company gets a small version of the photo, or six
frames from a clip, without GPS and camera data. The app collects nothing about you. More in the
[guide](docs/guide.md#what-leaves-your-computer).
</details>

<details>
<summary><b>Can it damage my files?</b></summary>

It never writes to the originals. The descriptions go into copies in a separate folder.
</details>

<details>
<summary><b>Does it work on a Mac, or with RAW files?</b></summary>

Not yet. Uploading straight to agencies isn't there either.
</details>

## Help and feedback

Ask in [Discussions](../../discussions). If something doesn't work or you have an idea,
[open an issue](../../issues/new/choose). **Feedback** in the app prepares the details for you, without the names of your files.

## Support

Kadrigo is free, with all its features. If it saves you time, you can support it on
[GitHub Sponsors](https://github.com/sponsors/Ircys), [Ko-fi](https://ko-fi.com/ircys) or, from Poland,
[buycoffee.to](https://buycoffee.to/ircys). Starring the repository helps too, because more people will find it.

## Source code

Tauri 2, Rust and React. The core is in [`crates/core/src`](crates/core/src), the interface in [`src`](src) and the window in
[`src-tauri/src`](src-tauri/src). The Windows installer is built on Linux:

```bash
npm install
PATH="$(scripts/test-tools.sh):$PATH" cargo test -p kadrigo-core
scripts/build-windows.sh
```

There is more in [CONTRIBUTING.md](CONTRIBUTING.md). Security problems go [here](SECURITY.md).

## License

[GPL-3.0](LICENSE). Kadrigo is designed and tested by [Ircys](https://github.com/Ircys), with code written with the help
of AI. It comes with [FFmpeg and ExifTool](installer/THIRD-PARTY-LICENSES.txt), and the installed app lists the licenses of
all its libraries in `THIRD-PARTY-LICENSES.txt`.

The photos in the screenshots are public domain, from [scikit-image](https://scikit-image.org). The clips, the light meter
and the flag come from [Pexels](https://www.pexels.com). The dust on the flag was painted in for the screenshot. This
project has no ties to Anthropic, Google, OpenAI, Ollama or any of the agencies.
