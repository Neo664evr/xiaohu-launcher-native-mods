# Xiaohu 4.0.1-amd1: Native on a Radeon, a test

Thank you for trying this. Please read this page once before you start.

## What it is

- A test of **Native**, the second engine of Xiaohu, on Radeon cards. **Nobody has played with it on such a card yet.** It may crash, show a wrong picture or stop the graphics card for a moment, so save your work and close other programs first.
- **Classic**, the engine you know, is in this package too, as before.
- **Your saves are copied, not touched.** Native plays the copy in a folder of its own. What you play in Native does not come back into Classic.
- This is not a release. It neither offers nor takes updates. Unpack it into a folder of its own, beside your normal Xiaohu.

## What you need

- A Radeon RX 6000 or newer. The RX 5000 and older cards cannot run Native.
- A current AMD driver.
- AMD's files for FSR (about 85 MB, from AMD's own page on GitHub): start **`Get-AMD-FSR.cmd`** once before you play. Without them a Radeon has no FSR in Native, so the picture is softer and it can make no generated frames at all. If you forget it, the launcher asks after PLAY: please say Yes.
- About 15 GB of free disk space for the first setup.

## The first start takes long

Native first converts the shaders of your game and then compiles about 104,000 pipelines for your card. The 8,449 that are used most come first.

- **Our guess is half an hour, perhaps more.** Nobody has measured it on a Radeon. On an NVIDIA card it took about 9 minutes, and here Native uses fewer threads, because AMD's compiler needs much memory for each.
- You can stop it with "Stop, go on later". What is done is kept, and the next start goes on there.
- If AMD's compiler crashes in it, Native starts it again by itself and goes on.

The second file below uses the same pipelines, so it should start much faster.

## What to do

1. Start **`Get-AMD-FSR.cmd`** and wait until it says "Done". Once is enough.
2. Start **`PLAY-NATIVE-RADEON.cmd`** (ray tracing off) and press PLAY in the window. The launcher says which card it draws with.
3. Play about ten minutes: drive through the city, go into a garage or past large windows, and see rain and night if you can.
4. Close the game and start **`REPORT.cmd`**. It writes `victory-report.txt` and puts the records of the run (`record-....txt`) beside it, in this folder. Send us the files it names.
5. Do the same with **`PLAY-NATIVE-RADEON-RAYS.cmd`** (ray tracing on), and start `REPORT.cmd` again. This file is for cards with 12 GB of memory or more; with less it says so and does not start.

Close the launcher window of one file before you start the other. In both files ray tracing is fixed for that start and generated frames are off, so that we can compare: you cannot change them in the menu (F1). Your own settings stay as they are.

Please tell us as well: your card, your driver's version, what looked wrong and where, and whether it felt smooth.

## If the graphics card stops

The picture freezes or goes black for some seconds, and the game ends. Then:

- The launcher says so, and PLAY starts **Classic** from then on. That is meant to be so.
- Please start `REPORT.cmd` first: the record of that run is what helps us most.
- **"Try again"** starts Native once more. That start may be slower, because Native then writes down what the card is doing.
- If the whole PC froze, restart it and start `REPORT.cmd` afterwards. The record is still there.

You can go back to your normal Xiaohu at any time. To remove the test, delete its folder. Native's copy of your saves and its compiled pipelines are in `%LOCALAPPDATA%\victory\data-native` and `%LOCALAPPDATA%\victory\cache-native`; a normal Xiaohu 4.0 uses the same two folders for Native.
