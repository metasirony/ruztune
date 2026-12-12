# RuzTune backend and port contract

## Evidence and limits

The reference is the supplied x86-64 Windows PE, SHA-256
`d39546b39b3d495b6d23d466dc114d5badd42c5fe46571ccc34ed7888f1cea3e`.
Analysis was offline, scoped to the local player and its bundled UI. The Windows program was not executed. The tests exercise the replacement over loopback with synthetic media and VK responses. No live account or radio provider was used.

Reproduce from the repository root with Craft Anything and Ghidra 12.1.4.

```sh
craft-anything-cli --deep --project /tmp/ruztune-re.cany triage "$PWD/RuzTune.exe"
craft-anything-cli --deep --project /tmp/ruztune-re.cany native-strings-find "$PWD/RuzTune.exe" --mode regex --pattern 'audio\.|/api/|radio-browser|vk.com'
craft-anything-cli --deep --project /tmp/ruztune-re.cany native-function-pseudocode "$PWD/RuzTune.exe" --function 0x140051077
objdump -d -Mintel RuzTune.exe
```

| Evidence in the PE (virtual addresses) | Finding | Independent check |
|---|---|---|
| Router references 0x1400b6fb0–0x1400b8b8e and following static routes | 30 API paths, music, HUD and asset routes | [API client](../app/js/api.js), [player](../app/js/app.js), [HUD](../app/hud.html) and [HTTP tests](../crates/ruztune-core/tests/http.rs) |
| 0x140004997, 0x1401d761e | VK login URL | JS web fallback and desktop redirect test |
| 0x140051077, 0x14005243e–0x14005259f, 0x140052ebc, 0x14005773d, 0x1400785a7, 0x14007d905, 0x14008433b | VK pagination, agents, error handling and method names | VK fixture in [vk.rs](../crates/ruztune-core/src/vk.rs) |
| 0x14005336d, 0x140053bcf–0x140054622, 0x1401d86a8–0x1401d8a1e | Daily mix limit 45, five section limits 30, labels and gradients | Player collection renderer and daily history tests |
| 0x1400b3f4a–0x1400b5df0, 0x1401ded13 onward, 0x14005a63b | Station literals, bitrates, search servers and parameters | [Embedded catalog](../crates/ruztune-core/src/stations.json) and station tests |
| 0x140087dc5 and preceding size comparison, 0x14008f012–0x14008f1f7 | Upload headers, 150 MiB bound, headless switches and port | Upload tests and headless smoke run |

The tables describe the Rust port's wire contract. Route names, frontend payloads and the cited constants have static evidence. Ghidra reported overlapping instructions in optimized Rust code. Exact mix ordering, all error statuses/messages, local filename generation, redirect handling, HLS rewriting and the ordering of remote radio results are reconstructions. The original's dynamic behavior on Windows still needs comparison.

## Transport and data

The standard origin is `http://127.0.0.1:<ephemeral-port>`. Keep it local. State includes a plaintext VK token. The port checks Host and Origin, emits no permissive CORS headers and defaults to `Cache-Control: no-store`. Browser clients use same-origin requests. JSON requests carry `Content-Type: application/json`. Empty actions accept an empty body or `{}`. Successful writes return `{ok:true}` unless specified. Errors use a non-2xx status and `{error:string}` as consumed by `jsonReq`. Invalid input normally yields 400, invalid JSON shape 422, missing resources 404, unsupported media type 415, oversized upload 413, disk errors 500 and provider transport errors 502. Raw range responses can carry 416 with Content-Range instead of JSON.

- **Track** has string `id, source, artist, title, album, url`, numeric `duration` in seconds, nullable string `filename, rawUrl, cover` and nullable signed numeric `vkOwnerId, vkAudioId`. Local IDs start with `local_`. VK IDs use `vk_<owner>_<audio>`. For VK, rawUrl holds the direct media link and url points to the encoded local stream proxy.
- **CustomPlaylist** has string `id, title, source` and `trackIds:string[]`. **VkPlaylist** has `id=vkpl_<owner>_<playlist>`, `source=vk`, numeric `vkOwnerId, vkPlaylistId, count`, strings `accessKey, title` and nullable `description, cover`.
- **Settings** contains theme, accent, dynamicAccent, blur, density, overlayEnabled, overlayPos (0–8), overlaySize (compact/expanded), overlayOpacity, clickThrough, playlistsCollapsed, volume (0–1), shuffle, repeat (off/all/one) and hotkeys (playPause, nextTrack, prevTrack, toggleHud). Defaults follow DEFAULT_SETTINGS in the player.
- **State** contains settings, vkToken, localTracks, customPlaylists, likedIds, likedTracksCache keyed by track ID, and mixHistory with date, playedIds and seedNonce. The server serializes updates and replaces `data/state.json` from a temporary file. The desktop shell uses an existing working-directory `data/` or Tauri's app data directory. Mobile uses app data. The headless default is `./data`.

| Method and path | Input | Result |
|---|---|---|
| GET /api/health | — | `{ok:true,app:"RuzTune",engine:"Rust",desktop:boolean}` |
| GET /api/state | — | `{state:State,desktop:boolean,musicDir:string,downloadsDir:string,commandQueue:true}`. commandQueue advertises the port extension. |
| POST /api/state/settings | `{settings:Settings}` | Replaces settings, updates HUD layout |
| POST /api/state/favorites | `{trackId:string,liked:boolean,trackMeta?:Track|null}` | Adds/removes the ID and caches supplied metadata. Unlike removes the cached entry. |
| POST /api/state/playlists | `{customPlaylists:CustomPlaylist[]}` | Replaces the list |
| POST /api/local/upload | Raw audio, percent-encoded X-File-Name, X-Duration in whole seconds (default 0) | `{ok:true,track:Track}` |
| POST /api/local/duration | `{trackId:string,duration:number}` | Updates duration in seconds |
| DELETE /api/local/tracks/:id | URL-encoded track ID | `{ok:true,deleted:boolean}`, removes file, favorites and playlist references |
| GET /music/:filename | Escaped basename, optional Range | Audio bytes, 200 or 206, Accept-Ranges and Content-Range on partial reads |
| GET /api/download | Query `url` and optional `name` | Attachment with UTF-8 filename* |
| POST /api/download/save | `{url:string,name:string,addToLibrary?:boolean}` | `{ok:true,filename:string,track:Track|null}` |

At startup the port indexes loose audio in `music/`. It splits `Artist - Title.ext` for display and stores uploads with unique filenames. Uploads must contain 1–157286400 bytes. Downloads accept a local music URL, an encoded VK proxy link or an HTTP(S) media URL. Save writes under `downloads/` without overwriting an existing file and optionally copies the bytes into `music/`. The default attachment name is `RuzTune_Track.mp3`. The legacy MP3 naming convention performs no transcoding or HLS assembly.

## VK Music

Desktop login opens the following URL in an isolated window without Tauri permissions.

```text
https://oauth.vk.com/authorize?client_id=6463690&display=page&redirect_uri=https://oauth.vk.com/blank.html&scope=audio,offline&response_type=token&v=5.131
```

On navigation to the exact HTTPS OAuth origin and /blank.html the shell parses access_token from the fragment, dispatches `ruztune-vk-token` with `detail:{token}` to the main document and closes the login view. The web fallback supports pasting the redirect or token. Connect validates the account with users.get before persisting vkToken. Startup reconnects with that saved token. Subsequent requests carry the token explicitly. Disconnect clears the token and mix history.

The port uses GET `https://api.vk.com/method/<method>` with query parameters `v=5.131`, `access_token` and the fields below. It unwraps response or reports error.error_msg. The first User-Agent is the KateMobile string below. Errors 15 and 25 retry with the second string.

```text
KateMobileAndroid/56 lite-460 (Android 4.4.2; SDK 19; x86; unknown Android SDK built for x86; en)
VKAndroidApp/7.26-12345 (Android 12; SDK 31; arm64-v8a; Pixel 6; ru)
```

| Method and path | JSON input or query | Provider and response |
|---|---|---|
| POST /api/vk/connect | `{token:string}` | users.get fields=photo_100,screen_name, audio.get and audio.getPlaylists owner_id=user.id,count=100,offset=0. Returns `{user:{id,firstName,lastName,photo,screenName},tracks:Track[],totalCount:number,playlists:VkPlaylist[],audio_warning:string|null}`. Audio failure can leave a valid user with an empty track list. |
| POST /api/vk/disconnect | `{}` | Standard write result |
| POST /api/vk/playlist_tracks | `{token,ownerId:number,playlistId:number,accessKey?:string}` | audio.get with owner_id, album_id and optional access_key. Returns `{tracks:Track[],totalCount:number}`. |
| POST /api/vk/search | `{token,q:string}` | audio.search q, count=60, auto_complete=1, sort=2. Returns tracks and totalCount. |
| POST /api/vk/audio/add | `{token,ownerId:number,audioId:number}` | audio.add owner_id,audio_id → `{ok:true,newAudioId:number}` |
| POST /api/vk/audio/delete | Same as add | audio.delete owner_id,audio_id → standard write result |
| POST /api/vk/mixes | `{token?:string,forceRefresh?:boolean}` | audio.getRecommendations count=150,shuffle=1 plus library when authenticated. Returns `{mixes:{date,hero:Mix,sections:Mix[]}}`. |
| POST /api/mix/played | `{trackId:string}` | Records a unique played ID for today's mixes |
| GET /api/vk/stream | Query `url`, optional Range | Upstream media or HLS manifest |

audio.get requests count=1000 starting at offset=0, advances by the number received, and stops at totalCount or a page shorter than 50. The observed pauses are 340 ms between pages and 600 ms for VK error 6. The port caps rate-limit retries at three. Artwork uses album.thumb or thumb, preferring photo_300, photo_270, photo_135 then photo_68. Playlist artwork uses photo or thumbs[0].

Mix fields are id, title, subtitle, badge, gradient, covers, trackCount and tracks. The hero is mix_daily. Sections are mix_night, mix_energy, mix_focus, mix_discover and mix_artists. The port combines recommendations, library and cached likes, excludes played IDs and missing URLs, deduplicates by ID and orders each section by a hash of local date (YYYY-MM-DD), section, seedNonce and track ID. Refresh increments the seed. The day boundary clears history. A track may occur in multiple sections.

## Radio and media

| Method and path | Query | Result |
|---|---|---|
| GET /api/radio/stations | Optional `q` and `tag` | `{stations:[{id,name,tags,url,country,bitrate,favicon,accent}]}` |
| GET /api/radio/stream | `url`, optional Range | Streaming fallback after direct playback fails |
| GET /api/cover-proxy | `url` | Image bytes, `Cache-Control: public, max-age=86400`. Non-image input returns `Not an image`. |

Unfiltered radio returns the built-ins. For filtered searches the port matches local names/tags and appends distinct stream URLs from the first successful Radio Browser response. Servers in order are `https://de1.api.radio-browser.info`, `https://at1.api.radio-browser.info`, `https://nl1.api.radio-browser.info`. Each receives GET /json/stations/search with User-Agent RuzTune/1.0, limit=36, hidebroken=true, order=clickcount, reverse=true, optional name and tag. Tag mappings are поп→pop, электроника→electronic, lo-fi→lofi, рок→rock, джаз→jazz, рэп→hiphop, чилл→chillout. Remote IDs use rb_ plus stationuuid. Prefer url_resolved over url, use countrycode for country and `linear-gradient(135deg, #334155, #0f172a)` for accent. On failure retain filtered local results.

All built-ins have country RU and an empty favicon. Bitrates are display metadata in kbps.

| ID | Name | Tags | kbps | URL | Accent |
|---|---|---|---:|---|---|
| radio_record | Radio Record | Электроника, Dance | 320 | https://radiorecord.hostingradio.ru/rr_main96.aacp | `linear-gradient(135deg, #2563eb, #0f172a)` |
| radio_europaplus | Европа Плюс | Поп, Хиты | 128 | https://ep128.hostingradio.ru:8030/ep128 | `linear-gradient(135deg, #db2777, #1e1b4b)` |
| radio_dfm | DFM | Электроника, Клубная | 96 | https://dfm.hostingradio.ru/dfm96.aacp | `linear-gradient(135deg, #7c3aed, #171026)` |
| radio_maximum | Радио MAXIMUM | Рок, Альтернатива | 96 | https://maximum.hostingradio.ru/maximum96.aacp | `linear-gradient(135deg, #dc2626, #1c1010)` |
| radio_montecarlo | Monte Carlo | Чилл, Lounge | 96 | https://montecarlo.hostingradio.ru/montecarlo96.aacp | `linear-gradient(135deg, #d97706, #1c160c)` |
| radio_record_chill | Record Chill-Out | Чилл, Lo-Fi | 96 | https://radiorecord.hostingradio.ru/chil96.aacp | `linear-gradient(135deg, #059669, #0b1c17)` |
| radio_record_synth | Record Synthwave | Синтвейв, Ретро | 96 | https://radiorecord.hostingradio.ru/synth96.aacp | `linear-gradient(135deg, #a855f7, #131126)` |
| radio_record_lofi | Record Lo-Fi | Lo-Fi, Для работы | 96 | https://radiorecord.hostingradio.ru/lofi96.aacp | `linear-gradient(135deg, #65a30d, #101c0e)` |
| radio_record_rap | Record Black / Hip-Hop | Рэп, Хип-хоп | 96 | https://radiorecord.hostingradio.ru/yo96.aacp | `linear-gradient(135deg, #ea580c, #1f140d)` |
| radio_record_deep | Record Deep | Электроника, Deep House | 96 | https://radiorecord.hostingradio.ru/deep96.aacp | `linear-gradient(135deg, #0284c7, #0c1926)` |
| radio_nashe | НАШЕ Радио | Рок, Русский рок | 128 | https://nashe1.hostingradio.ru:18000/nashe20-128.mp3 | `linear-gradient(135deg, #b91c1c, #1a1111)` |
| radio_jazz | Радио JAZZ | Джаз, Инструментал | 128 | https://nashe1.hostingradio.ru/jazz-128.mp3 | `linear-gradient(135deg, #0d9488, #0f1c1c)` |

The media client uses the first VK agent, validates HTTP(S) targets and checks each redirect before connecting to a pinned public address. It forwards Range, status and available Content-Length, Content-Range and Accept-Ranges. Binary bodies stream incrementally. The port resolves HLS relative lines and quoted URI attributes against the final URL and rewrites them through /api/vk/stream. This requires HLS support in the webview. The PE shows stream and byte-range handling, with no conclusive proof of a dedicated HLS parser.

## Player, HUD and shell

| Method and path | Input | Result |
|---|---|---|
| POST /api/player/sync | NowPlaying JSON directly | Replaces in-memory snapshot, calls on_player_sync |
| GET /api/player/state | — | `{nowPlaying:NowPlaying,settings:Settings}` |
| POST /api/player/cmd | `{cmd:string,position?:number}` | Enqueues one command, 429 when full |
| GET /api/player/cmd | — | Port extension. Returns the next command or JSON null after 15 seconds. |
| POST /api/desktop/vk-login | Empty | Opens login |
| POST /api/desktop/fullscreen | Empty | Toggles the main window fullscreen |
| POST /api/desktop/hud/toggle | Empty | Toggles the secondary HUD |
| POST /api/desktop/hud/show | Empty | Shows or creates the HUD |
| POST /api/desktop/hud/hide | Empty | Hides it |

NowPlaying contains string id, title, artist, album, accent, theme and repeat, nullable cover URL, booleans isPlaying, isRadio, inVkLibrary, vkConnected and shuffle, numeric currentTime and duration in seconds, and nullable vkOwnerId and vkAudioId. The player throttles ordinary syncs to 850 ms and pushes transitions immediately. HUD polls every 750 ms and retries after 120 ms on a command. It uses overlaySize, overlayOpacity and theme. Desktop actions return `{ok:true,native:boolean}`. The shell calls onHudShow/onHudHide and dispatches `ruztune-hud-visible` with `detail:{visible}`. Desktop shortcuts H+J (hold one second) and Alt+Enter work in the focused main view. The Tauri HUD uses a port-only POST /api/desktop/hud/drag with an empty body to initiate native dragging. The legacy WebView2 IPC fallback remains in hud.html. System-wide keyboard shortcuts are outside this shell implementation.

The original posts `ruztune-player-cmd` with `detail:{cmd}` to the main view. Legacy play toggles playback. Other HUD commands are prev, next, shuffle, repeat and toggle_vk. The Rust port uses a shared 64-entry FIFO for POST and native controls. The main document long-polls it and dispatches the same event. Native clients can clone RunningServer.commands and send Resume for idempotent play, Pause, Next, Prev or Seek with an absolute position in seconds. Alternatively dispatch `ruztune-media-cmd` with `detail:{cmd:"play"}` or `detail:{cmd:"seek",position:12.5}`. Use one transport per action. The shell injects `window.__RUZTUNE_PLATFORM__ = {os,mobile}`.

Pass an Arc implementing PlatformBridge to start_server. Its callbacks run on the server runtime. The shell manages RunningServer for the app lifetime. Send shutdown and await task for graceful exit. GET / serves embedded index.html, /hud and /hud.html serve the HUD, and other asset paths map under app/. CoreConfig.app_dir overrides individual assets during development. Headless mode uses `--headless` or RUZTUNE_HEADLESS, binds loopback with PORT (default 8787), and reports desktop=false for the web fallbacks.

Run `cargo test --workspace`, `cargo check --workspace` and `cargo build -p ruztune` from the workspace root. Mobile compilation, GUI interaction, live OAuth, actual playback and Windows parity require separate platform verification.
