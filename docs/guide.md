# Kadrigo guide

[Back to the main page](../README.md) · [Po polsku](guide.pl.md)

- [Describing a folder](#describing-a-folder)
- [Files it opens and saves](#files-it-opens-and-saves)
- [Agencies](#agencies)
- [Brands in the picture](#brands-in-the-picture)
- [Trimming, stabilizing and slow motion](#trimming-stabilizing-and-slow-motion)
- [Retouching](#retouching)
- [Choosing the AI](#choosing-the-ai)
- [What leaves your computer](#what-leaves-your-computer)

## Describing a folder

Choose a folder with photos or clips, then click **Describe** or **Write myself**. When the descriptions look right,
click **Save**. Copies land in a new folder next to the original one, along with CSV files for your
agencies. The originals stay as they were. If a file already has a description inside, from Lightroom for example, you start
with those.

![Six described files](describe.png)

The AI does not guess places, so tell it where you were: once for the whole folder, or for a single file. Write in any
language. The descriptions are always in English, unless you ask for another language there.

The app also tells you when a file does not meet the technical rules of your agencies, for example when a photo is under
4 MP or a clip is longer than 60 seconds. It points out files that look out of focus, and shots that look
almost the same, since agencies often refuse those. Right-click a file for more
tools, such as trimming and retouching, or **Leave out** to skip it.

Tick a few files to work only on them: change their keywords, license or place together, copy a description from one to the
others, or save just those. **Templates** add the keywords, notes and places you use often with one click.

![A few files selected](selected.png)

When shots look almost the same, **Compare** puts them side by side, and all of them zoom to the same spot.

![Comparing similar shots](compare.png)

Keywords are tiles that you can drag into another order, because agencies weigh the first ones most.

Shooting editorial? Set the city, country and date once and they go in front of every description, for example
`KRAKOW, POLAND – DECEMBER 23, 2026:`.

![License, place and notes for a whole folder](folder.png)

Folders stay in the side bar until you remove them. Your descriptions and notes are kept as you work, so closing the app or a power
cut does not take them away, even before you save the copies. Previews
stay on your disk too, so a folder opens at once the next time.

New files that you put into the open folder join the list within a few seconds. In a long list, **Search** (Ctrl+F) finds files
by name, title, description and keywords.

Everything you describe is also kept in History, where you can search it and copy it by hand if an upload form ignores the
metadata.

![History of described files](history.png)

## Files it opens and saves

Kadrigo opens these files:

- Photos: JPG, PNG, HEIC, TIFF, WebP, AVIF, BMP
- Clips: MP4, MOV, M4V, MKV, AVI, WebM, MTS, M2TS, MPG, WMV, 3GP

Copies come out in formats that agencies take. Photos become JPG in sRGB. Only a PNG with an empty background stays a PNG,
because Adobe Stock and Vecteezy take those. Clips other than MOV become MP4, H.265 becomes H.264, HDR ones get ordinary brightness, and a clip at 29.9 or 24.95 frames per
second gets a round number. You can turn this off in **Settings** for files that agencies would take as they are.

![Settings](settings.png)

If you send your originals and only need the descriptions, choose **Save only the CSV** from the **…** menu at the
bottom. The CSV files land next to the originals and no copies are made.

**Remove metadata** works the other way round: it makes a copy without descriptions, camera data, date and place, for one file or
for the whole folder. These copies go to a folder with "- clean" in its name. The picture is not compressed again, and
the color profile and rotation stay, since the photo would look different without them. The extra HDR layer in JPGs from some
phones goes away with the rest.

Clips can be saved without sound. Shutterstock refuses commercial clips with unnecessary sound, and voices need a model
release.

## Agencies

Click **Agencies** and tick the ones you sell on. The same window shows what each of them wants.

![Choosing agencies](agencies.png)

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
those with one file first. If one fails, please [open an issue](../../../issues/new/choose).

Adobe Stock read the title and keywords from both a photo and a clip, and the category from the CSV. Shutterstock read them
from the photo only. Its clips need the CSV, and so do the categories of all files. If nothing changes after you upload
it, refresh the page.

## Brands in the picture

Agencies reject commercial files with visible trademarks, and those with recognizable people need a signed model
release. The AI points out both while describing. When you want a closer look, click **Check for brands**. It goes
through up to 20 large frames of a clip, or a photo in four parts. The app tells you the price before it starts.

![A brand found in a clip, and the part without it](brands.png)

Treat the check as help, not as a guarantee. Something small can still slip through.

## Trimming, stabilizing and slow motion

If only a part of a clip is clean, the app tells you which one, and **Trim** opens with that part already set. You can
start and end at any frame. The part is then compressed again at high quality, or, if you prefer, it keeps the original
compression and the start moves to the nearest key frame.

Shot handheld? **Stabilize** in the **Trim** window evens the clip out, on your computer and without AI. It
enlarges the picture a little to hide the moving edges. For a crooked horizon there is **Straighten**: draw a line along it
and the clip is turned until the line is level.

Clips shot at 48 or more frames per second can be slowed down with **Speed**. It shows every frame for longer and makes
up none, so the picture stays as sharp as it was. A clip at 50 fps becomes slow motion at 25 fps, without sound.

The window can also save a single frame as a photo. A frame of a 4K clip has 8 MP, and agencies ask for at least 4.

![Trimming a clip](trim.png)

## Retouching

**Retouch** removes what you mark and fills the place with its surroundings. It can also blur, and crop or straighten
photos: draw a line along a crooked horizon and it becomes level. This runs on your computer, without AI, so it costs
nothing.

![Removing a text from a photo](retouch.png)

![Cropping a photo](crop.png)

**Dust** finds the small dark spots that dust on the sensor leaves in the sky and removes them all at once. In a clip the
spots stay in one place while everything behind them moves. The app measures how much light each one takes away and gives
it back, so the details behind it stay too.

![Dust spots found in the sky](dust.png)

It does well with texts and logos on plain or evenly patterned surfaces. It has no idea what it is looking at, so large
things and faces come out wrong:

![What removing can and cannot do](retouch-example.jpg)

In a clip, draw a rectangle on one frame and the app follows the thing under it through the others, also when the camera
moves, turns or comes closer:

![A banner removed from a drone shot](retouch-clip.jpg)

This is meant for flat things, such as signs, walls and devices. A logo on cloth that folds is better blurred. When
something disappears for a while and comes back, mark it again there. The new clip is compressed again at high quality.

## Choosing the AI

Click **Set up AI**, or **Settings** later on. Every key is kept, so you can switch between them.

![Choosing the AI](ai.png)

| AI | What you need | 1,000 photos, Fast | 1,000 photos, Precise | Tested |
| --- | --- | --- | --- | --- |
| Claude | [API key](https://platform.claude.com/settings/keys) with credit | about $0.30 | about $6 | on real photos and clips |
| Gemini | [API key](https://aistudio.google.com/apikey) with billing | about $3 | about $10 | not with a real account |
| OpenAI | [API key](https://platform.openai.com/api-keys) with credit | about $0.80 | about $8 | not with a real account |
| Local model | [Ollama](https://ollama.com/download) and a good graphics card | free | | on three files, with gemma3:4b |

The prices are from December 2026. For Claude they were measured, for Gemini and OpenAI they come from the price lists.
The instructions for the AI were written and tested with Claude, so other models may follow them less closely. If you use
Gemini or OpenAI, please [say how it went](../../../issues/new/choose).

For a local model, install Ollama, type `ollama pull gemma3:4b` in the Terminal and pick the model in the app. Its descriptions are
simpler and need more corrections: expect 10 to 15 keywords, and sometimes a missing category. **Check for brands** needs a paid AI.

## What leaves your computer

Nothing, if you write the descriptions yourself or use a local model. Otherwise the company behind the AI you chose gets a photo scaled down to 1024 px or six frames from a
clip, with GPS and camera data removed. **Check for brands** sends more and larger pictures, only for the file you
click. Your API keys are stored in Windows Credential Manager.

You pay that company for the AI directly. With Claude, Precise writes noticeably better than Fast, and **Check for brands**
costs up to about $0.12 per clip in Precise and under $0.01 in Fast. The app adds up what you spend each month, and you can
set a limit it will not go over.
