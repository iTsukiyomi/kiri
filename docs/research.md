# Research memory (compiled 27 Dec 2026)
Read this before re-researching anything. Facts age; re-check versions before relying on them.

## Current versions seen
- DaVinci Resolve 21.x (latest seen 21.2.1, Dec 2026). 21 added Photo page, IntelliSearch, CineFocus, keyframe/curve editing on Edit page, Krokodove Fusion tools, Fairlight folder tracks, MultiMaster trim, layer-list nodes, social upload.
- Premiere Pro 27.0 (10 Nov 2026): Color Mode, AI Assistant beta, Generative Media, Separate Crosstalk; dropped Windows 10 and Intel Macs. 26.x added Object Mask, faster shape masks, Sequence Index, Paper Edit, single-word captions.
- CapCut: multitrack, keyframe graph, speed curves 0.1x-100x, auto captions, templates, beat sync, background removal, long-to-shorts, AI generation suite.
- Kdenlive 26.12 (15 Dec 2026): Auto Duck, ShaderToy effects, Dissolve default transition; already has Whisper/VOSK subtitles and SAM2 object mask. Roadmap: 10/12-bit, OpenFX, dope sheet.

## Corrections to the earlier Gemini summary
- Kdenlive is NOT missing auto-captions (Whisper/VOSK built in), though setup is manual.
- CapCut beat sync and basic editing remain free; the pain is features moving behind Pro, sometimes discovered only at export.

## Pain points (our opportunities)
- Resolve free: 4K UHD/60fps cap, 8-bit H.264/H.265 export, many AI tools and noise reduction paid, no H.264/H.265 decode on Linux, GPU hungry, steep learning curve.
- Premiere: subscription, generative credits, crashes reported, no Linux, needs modern hardware.
- CapCut: paywall creep (e.g. audio extraction reported moving to Pro in Dec 2026), Pro assets blocking export, ToS/privacy concerns, instability after updates, account/cloud.
- Kdenlive: dated UI, preview performance, OpenFX and full 10-bit still on roadmap, AI needs manual setup, stability work ongoing.
- Final Cut: Apple only, paid.

## Existing open-source projects (study before building)
- storytold/filmcraft: pure-Rust, egui+wgpu, Premiere-style NLE, MIT/Apache, alpha. Self-reported (10 Oct 2026) ~86% feature breadth, ~56% ready for real work. Has AGENTS.md + CLAUDE.md. Closest thing to this goal.
- zevem/neptune-video, QDHShamiro/framewave, WeftCut: Rust or Rust-core editors with AGENTS.md and MCP.
- OpenCut (rewrite in progress), Kdenlive, Shotcut (MLT), Olive, LosslessCut, Gyroflow (Rust stabilisation).

## Agent-doc practices borrowed (ideas, not text)
From FilmCraft AGENTS.md: never-crash rule outranks features; every action is a command; integer time base; asset licence sidecars; clean-room rule; quality gates before commit.
Antigravity: reads AGENTS.md and GEMINI.md; rules in .agents/rules/ (12,000 chars per file); workflows run as /name; skills in .agents/skills/.

## Stack decision
Rust stable; egui + wgpu (repaints only when needed; custom timeline); FFmpeg in-process through rsmpeg behind our own trait (ffmpeg-next is maintenance-only); cpal audio; WGSL effects; SQLite for media index; OpenTimelineIO interchange; optional AI packs (whisper.cpp, ONNX Runtime). Licence GPL-3.0-or-later.

## Target hardware: i5-7200U, 8 GB, HD 620
2 cores/4 threads. Quick Sync handles H.264 and HEVC 8/10-bit and VP9 decode; no AV1 hardware. Expect smooth 1080p with proxies; 4K needs proxies; heavy node grading, AI mattes and upscaling will render, not play in real time.

## Sources
blackmagicdesign.com/products/davinciresolve/whatsnew ; documents.blackmagicdesign.com (Resolve 21 New Features Guide) ; adobebasics.com and community.adobe.com (Premiere 26.x) ; onlinevideoplayer.net/adobe-premiere-pro ; pixflow.net/blog/capcut-2026-update ; unstar.app (CapCut audio extract) ; kdenlive.org/news/2026/state-2026 ; loopdesk.ai and pr2xml.com (Resolve free limits) ; github.com/storytold/filmcraft ; dev.to/yeauty (Rust media crates) ; thepromptshelf.dev and firecrawl.dev (Antigravity rules)

## Decision: headless first
Engine plus kiri-cli from step 01; MCP server at step 64 (official Rust SDK, stdio).
