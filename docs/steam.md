# How Samrr talks to Steam

Samrr ships nothing of Valve's and signs in to nothing. The Steam client that runs on the computer comes with a library games talk to it through, and Samrr loads that library and talks to it the same way. This page says what it relies on, so that whoever has to repair it after a change of Steam knows where to look.

## The agent

The client binds a program to one app for as long as the program runs, by the environment variable `SteamAppId` it was started with. As that app, a program can read and change what the player achieved in it, and Steam shows the account as playing it.

So Samrr starts itself again, as an agent, for each game that is opened, and once without an app to list the library. The window asks an agent over its standard input and output, a line of JSON for each question and each answer.

- Closing a game ends its agent, and Steam stops showing it as played.
- The client library runs its own code and threads in whatever loads it. If that fails, it takes an agent with it and not the window.
- The library prints to the standard output now and then. Lines of the conversation start with `@samrr `, and any other is passed over.
- An agent ends when its input does, so that none is left behind.

## The client library

| System  | Where Steam is                                                               | Library                                                  |
| ------- | ---------------------------------------------------------------------------- | -------------------------------------------------------- |
| Windows | `SteamPath` in `HKCU\Software\Valve\Steam`, or `InstallPath` in `HKLM`        | `steamclient64.dll`                                      |
| Linux   | `~/.steam/root`, `~/.local/share/Steam`, and the folders of Flatpak and Snap | `linux64/steamclient.so`                                 |
| macOS   | `~/Library/Application Support/Steam`                                        | `Steam.AppBundle/Steam/Contents/MacOS/steamclient.dylib` |

On a Mac the library is loaded only by a program made for the same chip, or for the same half of a library that is made for both. An app that is signed for Apple to check it also has to ask for `com.apple.security.cs.disable-library-validation`, as the library is signed by Valve and not by whoever signs Samrr. The packages are signed by nobody in particular, and need no such thing.

It exports `CreateInterface`, which gives an interface by the name of its version, and `Steam_BGetCallback` and `Steam_FreeLastCallback`, which hand over what the client has to say.

| Interface         | Version                               | What for                                               |
| ----------------- | ------------------------------------- | ------------------------------------------------------ |
| `ISteamClient`    | `SteamClient018`                      | Connecting, and getting the others                     |
| `ISteamUser`      | `SteamUser012`                        | The account that is signed in                          |
| `ISteamUserStats` | `STEAMUSERSTATS_INTERFACE_VERSION013` | Achievements and statistics                            |
| `ISteamApps`      | `STEAMAPPS_INTERFACE_VERSION008`      | Whether an app is owned, and the language of the player |
| `ISteamApps`      | `STEAMAPPS_INTERFACE_VERSION001`      | The names of apps, which later versions dropped        |
| `ISteamUtils`     | `SteamUtils005`                       | Which app the client takes the program for             |

## Where compilers disagree

An interface is a C++ object whose methods are called through a table, by their place in it. Two things in it depend on the compiler the client was built with, which is Microsoft's on Windows:

- **Methods that share a name.** `GetStat` and `SetStat` are declared for an `int32` and then for a `float`. Microsoft's compiler puts them in the table the other way around, and every other one as declared.
- **Returning an object.** `GetSteamID` returns an object of 64 bits. Microsoft's compiler has the caller pass where to put it, right after the object the method is called on. The others return it as a number.

`samrr-fake-steam` is a client library in C++ that declares the same interfaces, so the tests of `samrr-steam` run against what the compiler of the platform makes of them.

## Reading and storing

1. `RequestUserStats` asks for the achievements and statistics of the player. The callback `UserStatsReceived`, 1101, says when they are there. Until then the client knows none.
2. The client has then written the schema of the game, which holds the names and the limits.
3. `SetAchievement`, `ClearAchievement` and `SetStat` change them in the client.
4. `StoreStats` sends them. The callback `UserStatsStored`, 1102, says how it went. A result of 8 means that a value went against its limits, and that the client undid the changes.

[Valve documents](https://partner.steamgames.com/doc/api/ISteamUserStats#StoreStats) that what was changed and not stored is stored once the program ends, and that storing every few seconds can be held back. When one change of several is refused, the agent therefore asks for everything again, which undoes the others.

## The files

| File                                                | Form               | What for                                                          |
| --------------------------------------------------- | ------------------ | ----------------------------------------------------------------- |
| `appcache/appinfo.vdf`                              | Binary KeyValues   | Every app the client has met: its name, its kind and its pictures |
| `appcache/stats/UserGameStatsSchema_<app>.bin`      | Binary KeyValues   | What a game defines                                               |
| `appcache/librarycache/`                            | Pictures           | Artwork, before it is downloaded                                  |
| `steamapps/libraryfolders.vdf`                      | Text KeyValues     | What is installed                                                 |
| `userdata/<account>/config/localconfig.vdf`         | Text KeyValues     | What was played on this computer                                  |

No interface lists what an account owns. Samrr asks about every app in `appinfo.vdf`, and keeps those that are owned. The last two files make up for it when it cannot be read.

`appinfo.vdf` starts with a number that says how it is written: `0x07564427` to `0x07564429` are known. The last has a table of keys at its end, whose place follows the header. Each app is then its number, the length of what follows, a header of 40 bytes, a checksum of 20 in all but the first, and its KeyValues.
