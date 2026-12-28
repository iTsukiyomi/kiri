# What the others miss, and what Kiri does
| Gap | Kiri answer | Step area |
|---|---|---|
| Paywalls, export blocked late | Everything free; no locked asset can exist | licensing rule |
| Accounts, cloud, telemetry | Offline, no account, no telemetry | all |
| Heavy on old laptops | Lazy loading, hardware decode, auto proxies, RAM budget | performance |
| Intimidating UI | Simple and Pro modes over one project | UI |
| Quick trim needs a whole project | Quick Trim window: open file, cut, save; lossless where possible | early |
| Export quietly degrades audio | Audio passthrough/lossless choice, export report shows what changed | export |
| "Make it under X MB" is manual | Target-size export | export |
| No export pre-check | Preflight: offline media, gaps, flash frames, clipping, safe areas | export |
| AI needs manual Python setup | One-click optional packs, run locally | AI |
| Weak crash trust | Journal every edit, atomic saves, decoder isolation | core |
| Linux treated as second class | Arch/Wayland is a first-class target | all |
| Poor interchange | OTIO, FCPXML, FCP7 XML, EDL, AAF | interchange |
| Cannot find a feature | Command palette, plain-language search | UI |
| Project lock-in | Documented, versioned, diffable project format | core |
| VFR phone footage drifts | Detect VFR, exact timestamps | media |

## What we will not promise
- Other apps' templates, music, stickers, fonts, LUTs or icons: they are their owners' property. We ship original or openly licensed ones.
- Proprietary camera SDKs (BRAW, R3D) inside a GPL build, and certified Dolby Vision or Dolby Atmos delivery.
- Server-scale generative AI offline. It can only be an optional connector to a service the user brings, and is not scheduled.
- Real-time 4K with heavy effects on HD 620.

## Known features NOT scheduled
AI video/image/music/sound generation, generative extend, script-to-video, avatars, AI dubbing with lip sync, voice cloning, chat editing agent built in (the MCP server lets an outside agent edit), vendor clouds, stock libraries. Reasons: server GPUs, content rights, or misuse risk. Add later only by explicit decision.
