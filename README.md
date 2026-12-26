![Kadrigo](docs/banner.png)

Kadrigo fills in titles, descriptions and keywords for stock photos and footage. You give it a folder, it gives you back
copies with the metadata inside, ready for Adobe Stock, Shutterstock and other agencies.

The descriptions can come from AI, from Claude, Gemini, OpenAI or a free model on your own computer, or you can type them in yourself. The app is free and open
source, and it runs on Windows 10 and 11.

It's an alpha: new versions come out often, and some things will still change. Read what it wrote before you upload.

![Describing a folder of photos](docs/describe.png)

## Download

### [Download Kadrigo for Windows](../../releases/download/current/Kadrigo-setup.exe)

Open the downloaded file to install the app. The link always leads to the newest version that has passed all tests. What
changed is in the [changelog](CHANGELOG.md).

The app isn't signed yet, so Windows may warn you about it. Click "More info", then "Run anyway".

The app is in English and Polish. You can switch the language in Settings.

## How it works

Choose a folder with photos or clips, then click **Describe** or **Write myself**. When the descriptions look right,
click **Save**. Copies land in a new folder next to the original one, along with CSV files for your
agencies. The originals stay as they were. If a file already has a description inside, from Lightroom for example, you start
with those.

The AI does not guess places, so tell it where you were: once for the whole folder, or for a single file. Write in any
language. The descriptions are always in English, unless you ask for another language there.

The app also tells you when a file does not meet the technical rules of your agencies, for example when a photo is under
4 MP or a clip is longer than 60 seconds. It points out files that look out of focus, and shots that look
almost the same, since agencies often refuse those. Right-click a file for more
tools, such as trimming and retouching, or **Leave out** to skip it.

Tick a few files to work only on them: change their keywords, license or place together, copy a description from one to the
others, or save just those. **Templates** add the keywords, notes and places you use often with one click.

![A few files selected](docs/selected.png)

When shots look almost the same, **Compare** puts them side by side, and all of them zoom to the same spot.

![Comparing similar shots](docs/compare.png)

Keywords are tiles that you can drag into another order, because agencies weigh the first ones most.

Kadrigo opens these files:

- Photos: JPG, PNG, HEIC, TIFF, WebP, AVIF, BMP
- Clips: MP4, MOV, M4V, MKV, AVI, WebM, MTS, M2TS, MPG, WMV, 3GP

Copies come out in formats that agencies take. Photos become JPG in sRGB. Only a PNG with an empty background stays a PNG,
because Adobe Stock and Vecteezy take those. Clips other than MOV become MP4, H.265 becomes H.264, HDR ones get ordinary brightness, and a clip at 29.9 or 24.95 frames per
second gets a round number. You can turn this off for files that agencies would take as they are.

If you send your originals and only need the descriptions, choose **Save only the CSV** from the **…** menu at the
bottom. The CSV files land next to the originals and no copies are made.

**Remove metadata** works the other way round: it makes a copy without descriptions, camera data, date and place, for one file or
for the whole folder. These copies go to a folder with "- clean" in its name. The picture is not compressed again, and
the color profile and rotation stay, since the photo would look different without them. The extra HDR layer in JPGs from some
phones goes away with the rest.

Clips can be saved without sound. Shutterstock refuses commercial clips with unnecessary sound, and voices need a model
release.

Shooting editorial? Set the city, country and date once and they go in front of every description, for example
`KRAKOW, POLAND – DECEMBER 23, 2026:`.

![License, place and notes for a whole folder](docs/folder.png)

Folders stay in the side bar until you remove them. Your descriptions and notes are kept as you work, so closing the app or a power
cut does not take them away, even before you save the copies. Previews
stay on your disk too, so a folder opens at once the next time.

New files that you put into the open folder join the list within a few seconds. In a long list, **Search** (Ctrl+F) finds files
by name, title, description and keywords.

Everything you describe is also kept in History, where you can search it and copy it by hand if an upload form ignores the
metadata.

![History of described files](docs/history.png)

## Agencies

Click **Agencies** and tick the ones you sell on. The same window shows what each of them wants.

![Choosing agencies](docs/agencies.png)

| Agency | Checks files | CSV |
| --- | --- | --- |
| Adobe Stock | photos, clips | tested with real uploads |
| Shutterstock | photos, clips | tested with real uploads |
| Pond5 | photos, clips | official format |
| Magnific (Freepik) | photos, clips | official format |
| iStock (Getty Images) | no, the rules need an account | unconfirmed |
| Depositphotos | photos, clips | unconfirmed |
| 123RF | photos, clips | unconfirmed |
| Vecteezy | photos, clips | unconfirmed |
| Dreamstime | photos | none, descriptions go inside the files |
| Alamy | photos | none, descriptions go inside the files |

Unconfirmed means that the agency does not describe the format openly, so it comes from descriptions by other contributors. Try
those with one file first. If one fails, please [open an issue](../../issues/new/choose).

Adobe Stock read the title and keywords from both a photo and a clip, and the category from the CSV. Shutterstock read them
from the photo only. Its clips need the CSV, and so do the categories of all files. If nothing changes after you upload
it, refresh the page.

## Settings

![Settings](docs/settings.png)

## Brands in the picture

Agencies reject commercial files with visible trademarks, and those with recognizable people need a signed model
release. The AI points out both while describing. When you want a closer look, click **Check for brands**. It goes
through up to 20 large frames of a clip, or a photo in four parts. The app tells you the price before it starts.

![A brand found in a clip, and the part without it](docs/brands.png)

If only a part of a clip is clean, the app tells you which one, and **Trim** opens with that part already set. You can
start and end at any frame. The part is then compressed again at high quality, or, if you prefer, it keeps the original
compression and the start moves to the nearest key frame.

Shot handheld? **Stabilize** in the same window evens the clip out, on your computer and without AI. It
enlarges the picture a little to hide the moving edges. For a crooked horizon there is **Straighten**: draw a line along it
and the clip is turned until the line is level.

Clips shot at 48 or more frames per second can be slowed down with **Speed**. It shows every frame for longer and makes
up none, so the picture stays as sharp as it was. A clip at 50 fps becomes slow motion at 25 fps, without sound.

The window can also save a single frame as a photo. A frame of a 4K clip has 8 MP, and agencies ask for at least 4.

![Trimming a clip](docs/trim.png)

**Retouch** removes what you mark and fills the place with its surroundings. It can also blur, and crop or straighten
photos: draw a line along a crooked horizon and it becomes level. This runs on your computer, without AI, so it costs
nothing.

**Dust** finds the small dark spots that dust on the sensor leaves in the sky and removes them all at once. In a clip the
spots stay in one place while everything behind them moves. The app measures how much light each one takes away and gives
it back, so the details behind it stay too.

![Dust spots found in the sky](docs/dust.png)

![Cropping a photo](docs/crop.png)

![Removing a text from a photo](docs/retouch.png)

It does well with texts and logos on plain or evenly patterned surfaces. It has no idea what it is looking at, so large
things and faces come out wrong:

![What removing can and cannot do](docs/retouch-example.jpg)

In a clip, draw a rectangle on one frame and the app follows the thing under it through the others, also when the camera
moves, turns or comes closer:

![A banner removed from a drone shot](docs/retouch-clip.jpg)

This is meant for flat things, such as signs, walls and devices. A logo on cloth that folds is better blurred. When
something disappears for a while and comes back, mark it again there. The new clip is compressed again at high quality.

Treat the check as help, not as a guarantee. Something small can still slip through.

## Choosing the AI

Click **Set up AI**, or **Settings** later on. Every key is kept, so you can switch between them.

![Choosing the AI](docs/ai.png)

| AI | What you need | 1,000 photos, Fast | 1,000 photos, Precise | Tested |
| --- | --- | --- | --- | --- |
| Claude | [API key](https://platform.claude.com/settings/keys) with credit | about $0.30 | about $6 | on real photos and clips |
| Gemini | [API key](https://aistudio.google.com/apikey) with billing | about $3 | about $10 | not with a real account |
| OpenAI | [API key](https://platform.openai.com/api-keys) with credit | about $0.80 | about $8 | not with a real account |
| Local model | [Ollama](https://ollama.com/download) and a good graphics card | free | | on three files, with gemma3:4b |

The prices are from December 2026. For Claude they were measured, for Gemini and OpenAI they come from the price lists.
The instructions for the AI were written and tested with Claude, so other models may follow them less closely. If you use
Gemini or OpenAI, please [say how it went](../../issues/new/choose).

For a local model, install Ollama, type `ollama pull gemma3:4b` in the Terminal and pick the model in the app. Its descriptions are
simpler and need more corrections: expect 10 to 15 keywords, and sometimes a missing category. **Check for brands** needs a paid AI.

## What leaves your computer

Nothing, if you write the descriptions yourself or use a local model. Otherwise the company behind the AI you chose gets a photo scaled down to 1024 px or six frames from a
clip, with GPS and camera data removed. **Check for brands** sends more and larger pictures, only for the file you
click. Your API keys are stored in Windows Credential Manager.

You pay that company for the AI directly. With Claude, Precise writes noticeably better than Fast, and **Check for brands**
costs up to about $0.12 per clip in Precise and under $0.01 in Fast. The app adds up what you spend each month, and you can
set a limit it will not go over.

## Not there yet

- RAW files
- macOS
- uploading to agencies

Missing something, or found a bug? [Open an issue](../../issues/new/choose).

## Support

Kadrigo is free, with all its features. If it saves you time, you can support it on
[GitHub Sponsors](https://github.com/sponsors/Ircys), [Ko-fi](https://ko-fi.com/ircys) or, from Poland,
[buycoffee.to](https://buycoffee.to/ircys). There is a **Donate** button in the app too.

**Feedback** in the app helps with bug reports. It lists the version, the types of your files and the last errors, without
names of files, and you decide whether to send it. The app collects nothing and sends us
nothing. **Update** asks GitHub for the latest version, only when you click it.

## Building

Tauri 2, Rust and React. The Windows installer is built on Linux.

```bash
npm install
PATH="$(scripts/test-tools.sh):$PATH" cargo test -p kadrigo-core
scripts/build-windows.sh
```

There is more in [CONTRIBUTING.md](CONTRIBUTING.md). Security problems go [here](SECURITY.md).

Kadrigo is designed and tested by [Ircys](https://github.com/Ircys), with code written with the help of AI.

## License

[GPL-3.0](LICENSE). Kadrigo comes with [FFmpeg and ExifTool](installer/THIRD-PARTY-LICENSES.txt), and the installed app
lists the licenses of all its libraries in `THIRD-PARTY-LICENSES.txt`. The photos in the screenshots are public domain,
from [scikit-image](https://scikit-image.org), and the clips, the light meter and the flag come from
[Pexels](https://www.pexels.com). The dust on the flag was painted in for the screenshot. This project has no ties to
Anthropic, Google, OpenAI, Ollama or any of the agencies.
