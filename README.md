# Ibuki

> Standalone Discord audio sending node written in Rust 

<p align="center">
    <img src="https://azurlane.netojuu.com/images/thumb/2/2d/IbukiCasual.png/587px-IbukiCasual.png"> 
</p>

> Artwork from Azur Lane

## Features

- Music
  - [x] Playback
  - [x] Seek
  - [x] Pause/Resume
  - [x] Volume
  - [x] Filters 
    - Supported via Filters SDK (Closed Source for now)
- Websocket
  - [x] Connect
  - [x] Disconnect
  - [x] Resumes
- Rest
  - [x] Get Player
  - [x] Update Player
  - [x] Delete Player
  - [x] Update Session
    - Used to configure resuming capabilities
  - [x] Decode
  - [x] Encode

- Client Support
  - Any client that has support for Lavalink v4 will work. Do note that only the endpoints I mentioned in Rest part of this readme are supported, means other endpoints will return 404
  - One example client that has support for Lavalink v4 is [Shoukaku](https://github.com/shipgirlproject/Shoukaku) and will work as a drop in replacement

## Sources

- Privately developed for now. Sources SDK is currently Closed Source............

> Support for more sources will come in future as I free more time to work on this project. Feel free to open a PR if you want to implement a new source
  
## Downloads

- Keep in mind that **Ibuki is in its alpha state**, and for any users that wants to try it is welcome to do so. For issues, please open an issue in [Issues Tab](https://github.com/Deivu/Ibuki/issues)
- Though you can't try her without any source for now, the stack is semi closed source.

## Contributing
- The dev enviroment used in this project is
  - Windows
  - Rust toolchain: `nightly-x86_64-pc-windows-msvc`
  - Cmake: `3.31.7`
- This should enable you to fork, compile and test the project before opening a PR

## Configuration

- Just put a `config.json` beside the executable
- Plugins will load in their config order, so if you put http source on top, that would render the other sources unusable
- An example config file is available at [example-config.json](https://github.com/Deivu/Ibuki/blob/master/example-config.json) or below

If you need help or ask for help or something, feel free to join our [Discord Server](https://discord.gg/FVqbtGu) and just ping `@ichimakase (Saya)` in `#general` channel or open a thread in `#development-support` forum

## About Closed Source SDK

- I originally planned the SDK for both Filters & Sources Open Source, but due to recent developments, I decided to close source it for now, and while I have plans to OS it in the future, not sure when.
- The reason is simple, I'm quite positive someone would get the SDK and just label it their own on their own implementation (via Claude or whatever), so I decided to let them use their brains for the meantime.
- This also mostly solves my own maintenance problems as I'm more used on Rust in recent times, and should make my life a bit easier.

### Made with ❤ by @ichimakase (Saya)

> The Shipgirl Project