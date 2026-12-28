# Feature master: ID to step
Every scheduled feature appears once. Inventories: the other files in this folder.


## Step 01: Workspace skeleton and UI shell (Foundation)
- K01.1 Cargo workspace with the crates in AGENTS.md
- K01.2 native window with menu bar (only working items: Quit, About)
- K01.3 empty layout with media, viewer, inspector, timeline areas and empty-state text
- K01.4 theme tokens and icons
- K01.5 logging and panic hook
- K01.6 CI workflow running the gates
- K01.7 crates/engine: one API that opens, changes, queries and renders projects with no window; the UI is only a client of it
- K01.8 apps/kiri-cli: runs any registered command (kiri-cli run <command> with JSON params), lists commands with their parameter schemas, structured JSON output and error codes, meaningful exit codes
- K01.9 script mode: kiri-cli batch runs a JSON list of commands in order and stops on the first error

## Step 02: Settings window and layout (Foundation)
- K02.1 settings window with search
- K02.2 settings stored in versioned file, corrupt file falls back to defaults
- K02.3 resizable, dockable, remembered panels
- K02.4 reset layout

## Step 03: Commands, undo and shortcuts (Foundation)
- K03.1 command registry
- K03.2 unlimited undo/redo engine
- K03.3 history panel
- K03.4 command palette
- K03.5 shortcut editor with conflict warnings
- K03.6 own default keymap

## Step 04: Project model and safety (Foundation)
- K04.1 tick time base and rational rates
- K04.2 project, sequence, track, clip model
- K04.3 new/open/save/save as/recent
- K04.4 documented versioned project format with migrations
- K04.5 autosave with rolling versions
- K04.6 crash-recovery journal
- K04.7 welcome screen

## Step 05: Media import and library (Foundation)
- K05.1 import files and folders, drag and drop
- K05.2 probe metadata including VFR detection
- K05.3 bins, labels, search, sort, list and grid
- K05.4 thumbnails generated in background
- K05.5 image sequences and stills
- K05.6 offline media state

## Step 06: Video playback engine (Foundation)
- K06.1 FFmpeg decode behind crates/media trait
- K06.2 wgpu viewer with correct colour matrix and range
- K06.3 play, pause, scrub, frame step, JKL
- K06.4 frame cache with limit
- K06.5 fit and zoom
- K06.6 fullscreen

## Step 07: Audio playback and sync (Foundation)
- K07.1 cpal output with audio as master clock
- K07.2 resampling
- K07.3 volume and mute
- K07.4 audio meters
- K07.5 audio-only files

## Step 08: Source viewer (Foundation)
- K08.1 source and program viewers
- K08.2 in/out points
- K08.3 waveforms
- K08.4 scrub from thumbnails
- K08.5 subclips
- K08.6 drag range to timeline
- K08.7 source tape view of all bin clips

## Step 09: Timeline basics (Editing)
- K09.1 multiple video and audio tracks
- K09.2 add, remove, reorder, rename, lock, hide, mute, solo
- K09.3 move, copy, paste, duplicate, delete clips
- K09.4 linked video/audio and unlink
- K09.5 snapping
- K09.6 zoom and scroll
- K09.7 insert and overwrite
- K09.8 magnetic main track toggle

## Step 10: Trimming (Editing)
- K10.1 razor/split at playhead
- K10.2 delete left or right of playhead
- K10.3 edge trim
- K10.4 ripple, roll, slip, slide
- K10.5 rate stretch
- K10.6 ripple delete and close gap
- K10.7 extend edit
- K10.8 trim view with both frames
- K10.9 multiple edit points
- K10.10 smart insert, close-up and sync bin quick edit actions

## Step 11: Professional edit operations (Editing)
- K11.1 three and four point editing
- K11.2 replace and fit to fill
- K11.3 append and place on top
- K11.4 lift and extract
- K11.5 track targeting and source patching
- K11.6 sync lock
- K11.7 take selector/auditions
- K11.8 spacer tool

## Step 12: Basic export (Editing)
- K12.1 export sequence to H.264/AAC MP4 and VP9/AV1 WebM
- K12.2 resolution, fps, quality
- K12.3 audio only
- K12.4 still frame
- K12.5 progress, cancel, never leave a half file at the target name

## Step 13: Quick Trim (Editing)
- K13.1 open a single file straight into trim view without saving a project
- K13.2 keyframe-aware lossless cut and join
- K13.3 smart cut re-encoding only boundary frames
- K13.4 extract audio free

## Step 14: Hardware acceleration (Editing)
- K14.1 VA-API and Quick Sync on Linux, D3D11VA/QSV on Windows
- K14.2 zero or minimal copy upload
- K14.3 software fallback
- K14.4 performance overlay

## Step 15: Proxies and render cache (Editing)
- K15.1 background proxy generation
- K15.2 proxy toggle
- K15.3 automatic proxy suggestion for heavy media
- K15.4 preview render with green/yellow/red bar
- K15.5 cache manager

## Step 16: Media management (Editing)
- K16.1 metadata editor
- K16.2 ratings, keywords and keyword ranges
- K16.3 smart bins
- K16.4 relink by name, timecode, hash
- K16.5 consolidate and archive project
- K16.6 unused media cleanup
- K16.7 verified copy on ingest

## Step 17: Transform and compositing (Motion and effects)
- K17.1 position, scale, rotation, anchor, crop, flip, opacity
- K17.2 on-viewer handles
- K17.3 blend modes
- K17.4 picture in picture
- K17.5 sequence aspect presets 16:9, 9:16, 1:1, 4:5
- K17.6 canvas background colour, blur or image

## Step 18: Keyframes (Motion and effects)
- K18.1 keyframe any numeric parameter
- K18.2 linear, bezier, hold, ease
- K18.3 keyframe lanes and navigator
- K18.4 copy and paste keyframes and attributes
- K18.5 motion path editing
- K18.6 dynamic zoom

## Step 19: Graph editor (Motion and effects)
- K19.1 value and speed graphs
- K19.2 dope sheet
- K19.3 easing presets
- K19.4 expressions (small sandboxed language)

## Step 20: Speed (Motion and effects)
- K20.1 constant speed 0.1x to 100x
- K20.2 reverse
- K20.3 freeze frame and hold
- K20.4 preserve pitch
- K20.5 frame sampling and blending

## Step 21: Speed curves and smooth slow motion (Motion and effects)
- K21.1 time remapping curve
- K21.2 speed ramp presets with our own names
- K21.3 optical-flow interpolation as a rendered job

## Step 22: Effect system (Motion and effects)
- K22.1 effect stack, reorder, bypass, presets, favourites
- K22.2 apply to clip, track, adjustment clip
- K22.3 blurs (gaussian, directional, radial, zoom, lens), sharpen, mosaic

## Step 23: Creative effects (Motion and effects)
- K23.1 glitch, camera shake, flash, VHS/retro, light leak, lens flare, chromatic aberration, echo, posterize time, whirl and pinch, turbulent distort, corner pin, bevel, vignette, noise, gradient, user GLSL/WGSL shader effect with limits

## Step 24: Transitions (Motion and effects)
- K24.1 dissolve, dip, wipes (including luma), iris, push, slide, zoom, spin, page peel, cube
- K24.2 drag handles to set length
- K24.3 audio crossfades
- K24.4 default transition
- K24.5 animated previews

## Step 25: Masks (Motion and effects)
- K25.1 rectangle, ellipse, linear, mirror, star, heart, polygon, bezier, freehand, text mask
- K25.2 feather, expansion, invert, combine
- K25.3 rotoscoping keyframes
- K25.4 track matte
- K25.5 smooth jump-cut transition (morph cut), rendered job

## Step 26: Keying (Motion and effects)
- K26.1 chroma key, luma key, difference key
- K26.2 spill suppression
- K26.3 matte view and cleanup

## Step 27: Tracking and stabilisation (Motion and effects)
- K27.1 point and planar tracker
- K27.2 attach text, mask, sticker to track
- K27.3 stabiliser
- K27.4 import gyro data workflow
- K27.5 auto match-move zoom

## Step 28: Timeline organisation (Motion and effects)
- K28.1 nested sequences and compound clips with cycle protection
- K28.2 adjustment clips
- K28.3 groups
- K28.4 clip enable
- K28.5 markers with colour, note, duration and chapter
- K28.6 sequence index
- K28.7 stacked timelines

## Step 29: Multicam (Motion and effects)
- K29.1 sync by timecode, audio or marker
- K29.2 multicam viewer
- K29.3 live angle switching
- K29.4 angle edit after cut

## Step 30: Basic colour (Colour)
- K30.1 exposure, contrast, highlights, shadows, whites, blacks, temperature, tint, saturation, vibrance
- K30.2 auto colour and white balance
- K30.3 original looks with intensity
- K30.4 LUT import (.cube)
- K30.5 copy and paste grades
- K30.6 before/after

## Step 31: Scopes and colour management (Colour)
- K31.1 waveform, RGB parade, vectorscope, histogram, CIE
- K31.2 input, timeline, output colour spaces
- K31.3 log camera transforms from published specs
- K31.4 OCIO/ACES support

## Step 32: Curves and wheels (Colour)
- K32.1 lift, gamma, gain, offset and log wheels
- K32.2 shadow/highlight ranges and HDR zones
- K32.3 RGB curves
- K32.4 hue vs hue/sat/luma and sat curves
- K32.5 colour warper
- K32.6 RGB mixer

## Step 33: Secondaries and nodes (Colour)
- K33.1 HSL, RGB, luma and 3D qualifiers
- K33.2 power windows with tracking
- K33.3 node graph: serial, parallel, layer, outside, key mixer
- K33.4 layer-list view of the same graph

## Step 34: Grade management (Colour)
- K34.1 stills gallery and wipe compare
- K34.2 shot match
- K34.3 colour chart match
- K34.4 grade versions and groups
- K34.5 clip grid
- K34.6 LUT export
- K34.7 Simple/Pro mode switch over the same project

## Step 35: HDR and high bit depth (Colour)
- K35.1 10/12-bit decode and export
- K35.2 HEVC, AV1, ProRes, DNxHR 10-bit
- K35.3 PQ and HLG, HDR10 metadata
- K35.4 tone mapping for SDR screens
- K35.5 HDR and SDR trim

## Step 36: Finishing effects (Colour)
- K36.1 spatial and temporal noise reduction
- K36.2 film grain, halation, film look builder
- K36.3 deflicker
- K36.4 dust and dead pixel removal
- K36.5 motion blur
- K36.6 lens correction
- K36.7 mist

## Step 37: Clip audio (Audio)
- K37.1 gain, pan, fades on the clip
- K37.2 volume keyframes
- K37.3 normalise
- K37.4 detach and replace audio
- K37.5 channel mapping
- K37.6 sample-level zoom and edit
- K37.7 sync separate audio by waveform

## Step 38: Mixer (Audio)
- K38.1 track faders, pan, mute, solo
- K38.2 buses, submixes, sends, VCA
- K38.3 track folders
- K38.4 automation read, write, touch, latch
- K38.5 multichannel and surround

## Step 39: Audio effects and plugins (Audio)
- K39.1 parametric EQ, compressor, limiter, gate, de-esser, de-hum, reverb, delay, pitch, voice effects
- K39.2 CLAP then VST3 hosting in an isolated process

## Step 40: Loudness and repair (Audio)
- K40.1 EBU R128 / BS.1770 meters and normalise
- K40.2 noise and reverb reduction
- K40.3 auto ducking
- K40.4 music length fit
- K40.5 dialogue leveller
- K40.6 elastic time stretch

## Step 41: Recording and sound library (Audio)
- K41.1 voice-over recording with countdown and punch-in (ADR)
- K41.2 take layers
- K41.3 teleprompter
- K41.4 foley style sampler
- K41.5 local sound library with licence field

## Step 42: Titles (Text and captions)
- K42.1 text and shape layers edited on the viewer
- K42.2 system and bundled open fonts
- K42.3 stroke, shadow, glow, background, gradient, curved text
- K42.4 complex scripts, right-to-left, emoji and colour fonts
- K42.5 title presets
- K42.6 rolling and crawling titles

## Step 43: Motion graphics templates (Text and captions)
- K43.1 in, out and loop text animations
- K43.2 per character and word animators
- K43.3 shape animation
- K43.4 editable template format with exposed controls
- K43.5 responsive timing
- K43.6 SVG, Lottie and animated sticker import
- K43.7 data burn-in

## Step 44: Caption tracks (Text and captions)
- K44.1 subtitle tracks and editor
- K44.2 SRT, VTT, ASS import and export
- K44.3 CEA-608/708 where FFmpeg supports it
- K44.4 styles for all captions at once
- K44.5 two languages
- K44.6 burn-in or sidecar

## Step 45: AI pack manager (Local AI and short form)
- K45.1 optional model download with size, licence and checksum shown before download
- K45.2 CPU and GPU runtime
- K45.3 job queue
- K45.4 memory limit
- K45.5 delete packs

## Step 46: Auto captions and translation (Local AI and short form)
- K46.1 whisper.cpp transcription with language choice
- K46.2 word timestamps
- K46.3 word-by-word and karaoke styles
- K46.4 keyword emphasis
- K46.5 lyrics mode
- K46.6 offline translation
- K46.7 glossary fixes

## Step 47: Text based editing (Local AI and short form)
- K47.1 transcript panel
- K47.2 delete words to cut
- K47.3 paper edit from selected passages
- K47.4 find and remove filler words and silences with review before apply
- K47.5 speaker labels

## Step 48: Beat sync (Local AI and short form)
- K48.1 beat and downbeat detection
- K48.2 beat markers, manual tap and edit
- K48.3 snap to beats
- K48.4 auto-cut selected clips to beats
- K48.5 pulse, flash and zoom presets driven by beats

## Step 49: Short-form tools (Local AI and short form)
- K49.1 Shorts mode layout
- K49.2 safe-area guides per platform
- K49.3 auto reframe with subject tracking and manual fix
- K49.4 stickers and GIFs from open sets
- K49.5 thumbnail/cover maker

## Step 50: Templates and brand kit (Local AI and short form)
- K50.1 user templates with replaceable slots
- K50.2 create template from a sequence
- K50.3 fill slots from selected clips
- K50.4 brand kit of colours, fonts, logo
- K50.5 import and export template packs

## Step 51: Smart masking (Local AI and short form)
- K51.1 person and object mask (small segmentation model) with tracking
- K51.2 background removal and replacement
- K51.3 text behind subject
- K51.4 depth map effects and focus blur
- K51.5 relight
- K51.6 object removal as rendered job
- K51.7 face tracking, retouch and reshape

## Step 52: AI enhance and voice (Local AI and short form)
- K52.1 upscale
- K52.2 frame interpolation
- K52.3 voice isolation and music stem separation
- K52.4 speech enhance and crosstalk separation
- K52.5 text to speech with licensed voices

## Step 53: Smart assist (Local AI and short form)
- K53.1 scene cut detection
- K53.2 long video to short clip suggestions from transcript
- K53.3 auto rough cut proposal for review
- K53.4 search media by words spoken, visuals and faces, stored locally
- K53.5 slate text reading
- K53.6 eye contact correction and body effects, optional pack

## Step 54: Node compositor (Finishing and ecosystem)
- K54.1 node graph page: merge, transform, mask, paint, key, colour, text nodes
- K54.2 round trip from timeline clip
- K54.3 save node group as timeline effect

## Step 55: 3D, particles and advanced VFX (Finishing and ecosystem)
- K55.1 3D layers, camera, lights, shapes and 3D text
- K55.2 particles
- K55.3 camera tracker
- K55.4 deep and multi-pass EXR
- K55.5 USD/glTF import
- K55.6 audio-driven animation

## Step 56: Delivery (Finishing and ecosystem)
- K56.1 render queue and batch
- K56.2 presets for common platforms
- K56.3 target file size
- K56.4 audio passthrough or lossless choice
- K56.5 hardware and software encoders, two-pass, smart render
- K56.6 GIF, image sequence, ProRes, DNx, FLAC/WAV
- K56.7 individual clips
- K56.8 chapters
- K56.9 watermark that the user adds
- K56.10 DCP/IMF
- K56.11 preflight check
- K56.12 optional upload through official platform APIs with the user's own login

## Step 57: Interchange (Finishing and ecosystem)
- K57.1 OpenTimelineIO, FCPXML, FCP7 XML, CMX3600 EDL, AAF import and export
- K57.2 report of anything that could not be carried over

## Step 58: Capture (Finishing and ecosystem)
- K58.1 screen, window, webcam and mic recording (PipeWire portal and Windows capture)
- K58.2 cursor and click highlight

## Step 59: Stills and photo (Finishing and ecosystem)
- K59.1 photo album
- K59.2 RAW stills through an open library
- K59.3 grade and crop at native resolution
- K59.4 export

## Step 60: Plugins and automation (Finishing and ecosystem)
- K60.1 OpenFX host in an isolated process
- K60.2 frei0r
- K60.3 Lua scripting

## Step 61: Collaboration (Finishing and ecosystem)
- K61.1 shared project on a LAN or shared folder
- K61.2 bin and timeline locking
- K61.3 merge and compare timelines
- K61.4 timecoded review comments export/import
- K61.5 self-hosted only

## Step 62: Pro hardware and immersive (Finishing and ecosystem)
- K62.1 external monitor output
- K62.2 MIDI and colour panel mapping
- K62.3 control surfaces
- K62.4 Blackmagic/AJA output only if licences allow
- K62.5 360 and VR view, effects and export

## Step 63: Accessibility, languages, onboarding (Finishing and ecosystem)
- K63.1 full keyboard use
- K63.2 screen reader labels
- K63.3 high contrast and reduced motion
- K63.4 translation system
- K63.5 interactive first-run tour
- K63.6 plain-language help search
- K63.7 keymap presets for people coming from other editors

## Step 64: MCP server for AI coding agents (Finishing and ecosystem)
- K64.1 apps/kiri-mcp: MCP server using the official Rust SDK (check its current docs), stdio transport, built on crates/engine only, so it works with the app closed
- K64.2 tools generated from the command registry, with clear names, typed input schemas, structured results, read-only and destructive annotations, and errors that say what to do next
- K64.3 small set of higher-level tools: inspect project and timeline with pagination, import and probe media, build a rough cut from a list of clips and times, add captions, apply effects, export
- K64.4 let the client see its work: return a single frame, a contact sheet and a timeline summary as images or text
- K64.5 long jobs (export, transcription) return a job id with progress, result and cancel
- K64.6 safety: file access limited to folders the user allows, no arbitrary shell, never overwrite source media, overwrite or delete needs explicit confirmation, every edit undoable
- K64.7 live mode: when the editor is open, edits go through the running instance over a local socket so the user watches and can undo; no project is written by two processes at once
- K64.8 setup guide and tested config snippets for Claude Code, Antigravity, Codex and other MCP clients; kiri-cli mcp install prints them
- K64.9 a skill file that teaches a client the editing workflow and time format
- K64.10 end-to-end evaluation tasks: trim, join, caption, vertical reframe, export

## Step 65: Parity audit: Premiere Pro (Audit and release)
- K65.1 read the current official manual and release notes for Premiere Pro
- K65.2 add every missing feature to docs/features/feature_premiere_pro.md
- K65.3 write docs/audit/ table: present, partial, missing
- K65.4 propose new numbered prompt files for gaps in the same format
- K65.5 do NOT write any code

## Step 66: Parity audit: DaVinci Resolve (Audit and release)
- K66.1 read the current official manual and release notes for DaVinci Resolve
- K66.2 add every missing feature to docs/features/feature_davinci_resolve.md
- K66.3 write docs/audit/ table: present, partial, missing
- K66.4 propose new numbered prompt files for gaps in the same format
- K66.5 do NOT write any code

## Step 67: Parity audit: CapCut (Audit and release)
- K67.1 read the current official manual and release notes for CapCut
- K67.2 add every missing feature to docs/features/feature_capcut.md
- K67.3 write docs/audit/ table: present, partial, missing
- K67.4 propose new numbered prompt files for gaps in the same format
- K67.5 do NOT write any code

## Step 68: Parity audit: Kdenlive and Final Cut Pro (Audit and release)
- K68.1 read the current official manual and release notes for Kdenlive and Final Cut Pro
- K68.2 add every missing feature to docs/features/feature_kdenlive.md and feature_final_cut.md
- K68.3 write docs/audit/ table: present, partial, missing
- K68.4 propose new numbered prompt files for gaps in the same format
- K68.5 do NOT write any code

## Step 69: Stress and hardening (Audit and release)
- K69.1 fuzz media and project loading
- K69.2 long-session soak
- K69.3 memory and speed profiling against the budget
- K69.4 fix crashes and leaks only

## Step 70: Release (Audit and release)
- K70.1 Arch package/AUR recipe, AppImage, Flatpak, Windows installer and portable
- K70.2 checksums
- K70.3 licence and attribution bundle
- K70.4 user guide
- K70.5 website-ready README
