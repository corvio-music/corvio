# How Corvio is organised

Asked for on 30 December 2026: the parts are good, but nobody can tell where they are. This page is the plan for that, and the list of what a player needs. Tasks are in [PLAN.md](../PLAN.md), Phase 6d.

On 1 January 2027 the decks moved to a repository of their own, [corvio-dj](https://github.com/pranavshantagiri/corvio-dj), with their part of this page. Corvio has three places.

## Three places

| Place | Its pages | What it is for |
|---|---|---|
| **Library** | Songs, Albums, Artists, Folders, Playlists, History | The front page. One library for everything: other places take songs from it and have no list of their own |
| **Player** | Listen, Karaoke | One song. Karaoke is a way to play it, so it lives here |
| **Learn** | Lines, Warm-up, Words | Practise singing |

**Rules**
1. The place is in the top bar. Its pages are always in one row right below, under the same words everywhere. Nothing important is only in a menu.
2. The song is at the bottom of every page that has no play button of its own: play or pause, its name, the time, and a key that leads to it and says so: "Open player", "Back to Karaoke 1:24" or "Back to DJ".
3. Back goes one screen back. The song goes to the song. They are never the same button.
4. One sound at a time.
5. A switch looks like a switch: name, lamp, on or off. Plain text is never a button.
6. The same thing has one name, one picture and one place on all screens: play in the middle below, volume at the right.
7. One separation of voice and instruments serves Karaoke, Learn and Dub. A song is separated once and kept.

**Thought about and not taken**
- *Karaoke as a fifth place:* it plays one song like the Player. Two places for that would be two sets of controls.
- *A list of places down the left side:* takes width from the decks and the notes, which need it most.

## Player: what is there and what is missing

From the feature lists of foobar2000, MusicBee, AIMP, Winamp and Poweramp.

| | Has | To add, most missed first | Not now |
|---|---|---|---|
| **Playing** | Gapless, crossfade, shuffle, repeat, speed, key, A to B loop, build up, continue where it ended | Sleep timer; stay awake; stop after this song; fade on pause; remember the place in long files; skip silence | Alarm |
| **Sound** | 10-band equaliser, equal loudness, filter, echo, output device | Saved equaliser presets; preamp; balance; mono; limiter | Own drivers (exclusive, ASIO), VST |
| **Library** | Search, covers, artists, sortable columns, profiles, pins | Folder view; history; most played, recently played, never played; ratings; doubles; files that moved | |
| **Lists** | Queue, playlists, M3U | Lists that fill themselves by a rule; save the queue as a list; undo | |
| **Tags** | Reads them | Nothing: Corvio does not change music files. Corrections would be kept in its own database | Writing into files |
| **Words** | Line and word times, search, own timing, full screen | | |
| **Windows** | Blocks to arrange, small windows, media keys, shortcuts, themes, snapping | Winamp skins; keys on the taskbar picture; tray icon | |
