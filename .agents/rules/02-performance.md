---
trigger: always_on
---
# Performance budget (reference: i5-7200U, 8 GB, HD 620)
These are targets; measure them and report real numbers.
- Cold start under 2 s; idle RAM under 250 MB; idle CPU about 0 percent (repaint only on change).
- 1080p30 H.264 single layer plays with no dropped frames; editing RAM under 1.5 GB.
- Trim or drag response under 50 ms.
- All caches are size-limited with eviction. AI models and heavy modules load on first use and unload.
- Prefer hardware decode/encode, always with software fallback.
- No Electron, no web view, no bundled browser.
- A new dependency needs a written reason and a binary-size check.
