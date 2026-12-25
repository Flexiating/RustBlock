# Smooth scrolling and graph editor

**Why.** Cropy, after 0.2.0: scrolling lags and the graph editor lags, on the Mac and in Parallels.

**What was found.** Floem draws the whole window for each picture. Without a graphics card that took 20 to 27 ms at 200%, so a screen of 60 pictures a second got 30. The work of the app itself for each picture is next to nothing. The nodes of the graph editor were moved only 30 times a second, on every computer.

## Approaches

| Way | For | Against |
|---|---|---|
| **Make each full drawing lighter** (chosen) | Small change in one crate, nothing can be left undrawn | The cost still grows with the window |
| Draw only what changed | Least work for a letter or the cursor | Scrolling changes nearly everything anyway; a mistake leaves old pixels on the screen |
| Draw at half the size at 200% | Simple | Blurred text |

The coordinator chose the first for Cropy, who can still ask for the second if it lags.

## The change

- A changed copy of Floem's processor renderer: [vendor/README.md](../../../vendor/README.md) lists what differs.
- The layout of the graph moves with every picture the screen shows. Each step is a part of one step of the site, as long as the time that passed, so the nodes come to rest in the same time and nearly the same place.

Left out: changes to drawing with a graphics card, and to typing, which measured light.

Results: [smooth-drawing-results.md](../../smooth-drawing-results.md).
