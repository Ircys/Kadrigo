# Changelog

## 0.25.1

- **The check before upload only checks.** Repairing files is gone, because the result was often worse than the original and the same file kept coming back. You decide what to leave out
- **Stabilize** is gone from the Trim window too, because it made the picture wobble
- **Sharp clips** in the Trim and Retouch windows: up to 1920 pixels instead of 960, so that defects can be seen

## 0.25.0

- **Check before upload.** Kadrigo finds what agencies often refuse: shaky or flickering clips, noise, very dark or burnt pictures, a tilted horizon and black frames at the start or end. It works on your computer, without AI and for free
- **Repair with one click**, one file or all of them. The repaired file takes the place of the original on the list, with its description, and you can compare the two. The original stays as it is
- **New History**: a gallery by days with the texts next to it, separate lists of photos and clips, and a button that opens the folder of a file. It stays up to date while files are being described
- **Delete many files from History** at once, a whole day, or everything

## 0.24.1

- **Folders with thousands of files** open much faster, and the app stays quick while they load. There was never a limit on the number of files, but from about a thousand it got very slow

## 0.24.0

- **New files** put into the open folder join the list on their own
- **Search** in the open folder, by name, title, description and keywords. Ctrl+F goes there
- Descriptions in Polish: guessed places, seasons and origins are removed from the keywords, like in English, and the AI is reminded of the language for every file
- **Compare**: click a picture to zoom in on that spot, or use the − and + buttons
- **Settings** stay open after a change of language, and closing Agencies, AI or What's new leads back to them
- **Donate** also opens Ko-fi, or buycoffee.to when the app is in Polish, and shows a QR code for paying with a phone

## 0.23.0

- **Select many files.** Tick them, or use Shift, and change only those together: license, place, note, keywords and categories. Save, describe, leave out and the other tools at the bottom also work only on them
- **Copy a description** from one file to the selected ones, with Undo
- **Keywords as tiles.** Drag them into another order, or edit them as text like before
- **Templates** add your usual keywords, notes for the AI and places with one click
- **Compare** similar shots side by side. Zoom in on one and all of them zoom to the same spot
- Fixed: a change typed while other files were being saved or described could get lost
- Fixed: upright clips from phones showed up small and with swapped dimensions in the trimming window
- Fixed: pressing Esc twice closed Retouch without asking, and F5 reloaded the app in the middle of the work
- Fixed: an update could close the app while a photo was open in Retouch

## 0.22.0

- **Kadrigo in Polish.** Choose the language in Settings or in the guide. The app remembers it, also after an update
- **AI descriptions are always in English**, whatever the language of the app. To get another one, ask for it in the notes for the AI
- Shorter and simpler wording in the whole app

## 0.21.0

- **Folders load much faster.** A clip shows up after its first picture, and the rest is read in the background
- **No more waiting for the last file.** You can write, describe and save while the other files are still loading
- Known folders open at once also after an update of the app

## 0.20.0

- A **What's new** window opens once after each update. It is also in Settings
- **Update** next to the name looks for a new version and installs it. The app connects to GitHub only when you click it
- **Donate** moved to the bottom, next to the version. After 100, 500 and every 1,000 saved files a line at the bottom mentions it
- Removed: links to agency websites after saving, which looked like the app could upload. They are still in Agencies

## 0.19.1

- Fewer buttons on the screen. Right-click a file for its tools, and click **…** at the bottom for those of the whole folder
- Removed: marking which agencies already have a file

## 0.19.0

- **Save only the CSV** puts the CSV files next to the originals, without making copies
- **Remove metadata** makes a copy without texts, camera, date and place, for one file or the whole folder
- After saving clips for Shutterstock, a reminder that their texts come only from the CSV
- Adobe Stock and Shutterstock tested with real uploads, of the files and of the CSV

## 0.18.2

- Tried on 1,000 photos and clips from real phones, cameras and programs
- Fixed: photos of 200 MP, for example from a Samsung Galaxy S24 Ultra, could not be saved
- Fixed: a clip was refused when its sound was longer than the picture, as in some recordings of the screen

## 0.18.1

- Fixed: installing or uninstalling while Kadrigo was open ended with an error about a file. Now you are asked to close the app first

## 0.18.0

- PNG photos. A picture with an empty background stays a PNG, for Adobe Stock and Vecteezy. Any other becomes JPG
- WebP, AVIF and BMP photos become JPG
- M4V, MKV, AVI, WebM, MTS, M2TS, MPG, WMV and 3GP clips become MP4 in H.264. They can be trimmed and retouched too
- **Donate** at the top of the window. Kadrigo stays free with all its features
- **Feedback** opens a form and prepares the details for a bug report, without names of your files. The app sends nothing on its own
- Fixed: after opening a folder again, an uneven frame rate such as 24.95 was no longer corrected in the copies

## 0.17.1

- Fixed: a local model stopped working once the monthly limit for paid AI was reached, although it is free
- Fixed: answers that could not be used were paid for but missing from the monthly sum
- Fixed: pressing Enter in the window about closing during work closed the app. Now it keeps working
- Fixed: a message about Ollama could show up next to another AI
- Fixed: a valid OpenAI key could be refused when the model thought for longer during the check

## 0.17.0

- Choose whose AI writes the texts: Claude, Gemini or OpenAI, each with your own API key
- Free models on your own computer, through Ollama. Your files do not leave it then
- The monthly limit counts all paid AI together, and the estimated price follows the AI you choose
- Gemini and OpenAI have not been tried with a real account yet

## 0.16.0

- New look: files are in a grid, and the texts and tools of the chosen one are in a panel on the right, next to the settings of the whole folder
- Move between files with the arrow keys, or with Page Up and Page Down while typing
- The title bar of the window is dark too
- Folders stay in the side bar until you remove them, each with the number of files that are not saved yet
- Notes for the AI, the license, the place and the choice of files left out come back with the folder, also after a power cut
- A folder opened before shows up at once, because its previews stay on disk. They take up to 2 GB, and the ones not used for the longest time go first
- Settings, with the options for copies, the key and the language. For now there is only English
- Fixed: during a long run of the AI new texts could wait for its end before they were kept

## 0.15.0

- Mark which files you have uploaded to which agency, for the whole folder or for one file. History shows it too

## 0.14.0

- Agencies: choose the ones you sell on out of ten, see what each of them wants, and get warnings for those only
- CSV files for Pond5, iStock, Depositphotos, 123RF, Vecteezy and Magnific (Freepik), next to Adobe Stock and Shutterstock
- Names of copies come without accents and special characters, because some agencies drop them and then the CSV does not match

## 0.13.0

- Dust: the Retouch window finds small dark spots that dust on the sensor leaves in the sky, and removes them with one click. In a clip the details behind them stay
- Fixed: retouching a clip could change its colors a little when the camera saved the color information only inside the picture
- Fixed: retouched H.264 and ProRes clips with 4:2:2 color lost half of the color detail

## 0.12.0

- Straighten clips too: draw a line along the horizon in the Trim window or move the slider. A frame saved as a photo is turned as well
- The Trim window leaves more room for the picture when the window is low

## 0.11.0

- Slow motion: clips shot at 48 or more frames per second can be slowed down in the Trim window. The AI is told about it
- Straighten: photos with a crooked horizon can be turned in the Retouch window. Draw a line along the horizon or move the slider

## 0.10.0

- Steady a shaky picture: an option in the Trim window for clips shot handheld
- A note for the AI about a single photo or clip, for example the name of a mountain, next to the one about the whole folder
- Trimming and saving a retouched clip show how much is done, and Stop ends them
- The app asks before it closes in the middle of the work
- Fixed: closing the app in the middle of saving left unfinished files and a program working in the background
- Fixed: the last words typed just before closing the window could be lost

## 0.9.0

- A folder can be dragged onto the window to open it. So can a few files from it
- The window opens in the size and place where you left it
- Save frame as photo: any frame of a clip becomes a separate photo, in full size. The button is in the Trim window
- After saving, links to the upload pages of Adobe Stock and Shutterstock
- A note on photos and clips that are partly damaged, for example copied only halfway from a memory card
- A note when a description has under 5 words or there are fewer than 7 keywords, because Shutterstock wants more
- The AI also says when a photo or clip shows a recognizable person, because commercial files with people need a signed model release
- The short clips of Live Photos from an iPhone stay off the list, because agencies take clips from 5 seconds
- Folders with more than 4 files cost less to describe, because the API keeps the instructions instead of charging for them in full with every file
- Fixed: a photo and a clip with the same name, such as IMG_1.HEIC and IMG_1.MOV from an iPhone, could fail to save when both were converted at the same time
- Fixed: "To check" did not change right after the formats of copies were switched on or off

## 0.8.0

- HEIC photos from iPhones and other phones open like any other file. Their copies are JPG in sRGB
- Copies come out in formats that agencies take: TIFF files and photos in Adobe RGB or Display P3 become JPG in sRGB, and H.265 clips become H.264. HDR clips get ordinary brightness, also in the preview, and a clip at 29.9 or 24.95 frames per second gets a round number. A checkbox turns it off
- A note on photos and clips that look out of focus. The check runs on your computer and needs no AI
- The licenses of all libraries come with the app, in `THIRD-PARTY-LICENSES.txt`

## 0.7.1

- Fixed: trimming or retouching a ProRes clip saved it as H.264. It stays ProRes now, with the same amount of color
- Fixed: a file with a keyword such as 1.50 or True could not be saved
- Fixed: clips with an extra track of spatial sound, such as those from new iPhones, could not be retouched
- Files with the same name in different subfolders get unique names of copies, so that the CSV and the agencies can tell them apart
- A big folder waits out the limit of requests per minute instead of reporting an error, and a used-up spending limit of the API key is explained and stops the work
- Saving waits when an antivirus or another program holds the new file for a moment, and says when the old copy is open elsewhere
- Opening the app again brings back its minimized window
- Photos and clips of types that the app does not open, such as HEIC or PNG, are counted under the folder name instead of missing without a word

## 0.7.0

- A warning when two files on the list look almost the same or have the same title, because agencies refuse such pairs. This also covers a photo or clip next to its retouched or trimmed version
- Leave out: the cross on a card takes a file off the job without touching it on the disk. The app remembers it for the folder
- The API key window shows what you spent on the AI this month, and you can set a monthly limit there
- Files described earlier in another program, such as Lightroom, open with their title, description and keywords already filled in
- Save clips without sound: an option for the whole folder, because Shutterstock refuses clips with unnecessary sound. The picture is not compressed again
- On longer lists you can show only the files that are not described yet, need a check, are ready to save, are saved or are left out
- The AI no longer adds places such as Alps or Mediterranean that it only guessed, or a plural of a word that is already there
- Folders with hundreds of files load faster

## 0.6.0

- Retouch for clips: draw a rectangle around a logo or text on one frame, and it is removed or blurred in the whole clip. The app follows it when the camera moves, turns or comes closer, and shows the result in the player before you save. The new clip goes to the Retouched folder

## 0.5.1

- Fixed: removing text from a plain surface could leave a line or a copy of something nearby
- Fixed: clips cut without compression in another program showed hidden frames on the trim timeline

## 0.5.0

- Retouch for photos: paint over a logo or text and it is gone, or blurred. It runs on your computer, without AI and at no cost. The new photo is saved in the Retouched folder and the original stays as it was
- Cropping in the same window, with a warning when the photo gets too small for agencies

## 0.4.2

- Copy from original: a trimmed clip can take over the title, description, keywords and categories of the clip it was cut out of
- A note on the card when a file does not meet the technical requirements of Adobe Stock or Shutterstock, such as size, length, frame rate or color profile
- Describe with AI on every card, not only on those with texts
- Fixed: the suggested clean part could still contain a brand that was only hard to read there
- Seasons no longer appear among the keywords when nothing else mentions them

## 0.4.1

- A new trim window with a player, a timeline and handles you can drag. Clips can start and end at any frame
- Trimming between key frames compresses the part again at high quality. A checkbox keeps the original compression instead
- Icons for the actions on each card
- Check for brands asks first: what it costs, who charges for it and whether to trim the clip before
- Fewer false alarms in Check for brands, such as blank signs in the distance
- The AI no longer guesses mountain ranges, or summer from green grass

## 0.4.0

- Check for brands: a closer look for small logos and texts, with the price shown up front. For clips, it says when each one is visible and suggests the longest part without any
- Trimming clips without losing quality. The new clip is saved next to the originals, in the Trimmed folder
- Shortened names keep the number at the end
- The AI checks its keywords once more and drops guesses, for example about places, species and ethnicity

## 0.3.1

- Descriptions are never cut mid-sentence. A text over the limit is marked on the card instead of being shortened on save
- Description and keyword fields grow with the text
- Copies with long names get a name of up to 30 characters, so that Adobe Stock can match them with the CSV. A checkbox turns it off
- The AI points out visible brands, logos and texts in commercial files
- Less guessing: tree species, sunsets, contradictory seasons and remarks about a still camera
- Click a thumbnail to see it larger. For clips you can step through the frames

## 0.3.0

- History of every text, with search and copy buttons
- CSV files for Adobe Stock and Shutterstock
- Commercial and editorial files, with place and date in front of editorial descriptions
- Categories for both agencies
- Adding and removing keywords in a whole folder
- Titles no longer end mid-phrase
