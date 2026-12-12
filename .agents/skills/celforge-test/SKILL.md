---
name: celforge-test
description: Use CelForge Test to create or edit pixel art and animation.
---

**Before planning, drawing or animating any new request, visually inspect the entire Pixel-Art-216 collection.** Open all four sheets with an image viewer, in order, from this skill folder.

- [Overview 1](references/overview-1.jpg)
- [Overview 2](references/overview-2.jpg)
- [Overview 3](references/overview-3.jpg)
- [Overview 4](references/overview-4.jpg)

Use `references/index.json` to locate each original under `references/Pixel-Art-216/` (eight columns, left to right, top to bottom). Open the closest matches for every part of the request at full resolution. For matching actions, view every frame in the order given by `Pixel-Art-216/sequences.json` inside references. The viewer's preview speed does not specify the requested timing. Reading captions or listing files does not count as seeing the images. If you cannot view them, pause and report what is missing.

**These images set the exact visual target for the entire animation.** Keep the requested subject and action. Match the relevant originals in pixel scale, shapes, color, lighting, shadows and density of detail throughout the shot, including backgrounds, small assets and in-between frames. Compare the first rendered frame, transitions and finished animation side by side with those originals. Correct visible differences before delivery.

Use CelForge for the artwork and animation. Never use ImageGen.

**Give every part of the animation time and attention.** Plan the work first. List every asset, action and transition, including small details. Work through each one. Reserve time to inspect and refine every part. Never leave details unfinished or simplify later parts because the scene is large. Check the complete result before delivery.

Save tokens and time by keeping one session open, batching related edits, requesting compact receipts and reusing unchanged work. Inspect only the frames or regions needed for each decision. Keep large files and encoded images out of chat. Save time on repeated tool calls without cutting detail or review.

Run `python3 scripts/run.py` from the skill folder or use its absolute path from the project. Send JSON lines on stdin. Request only the command help you need with `{"tool":"inspect","help":"cinema"}`. Add `mcp` to the launch command for MCP stdio.
