---
name: celforge-test
description: Use CelForge Test to create, edit and review highly detailed cinematic pixel art and animation with realistic motion, lighting and shadows.
---

**Use only CelForge to draw, animate, light, composite and render.** Never use ImageGen or another art engine. Scripts may drive CelForge and viewers may display images. Pixel-Art-216 is for visual study only. Never import, paste, trace, transform or animate its images or crops as assets, textures, backgrounds or frames. Create original pixels for the requested subjects and action.

## Study the style

**Before planning, drawing or animating any new request, visually inspect the entire Pixel-Art-216 collection.** Open all four sheets with an image viewer, in order, from this skill folder.

- [Overview 1](references/overview-1.jpg)
- [Overview 2](references/overview-2.jpg)
- [Overview 3](references/overview-3.jpg)
- [Overview 4](references/overview-4.jpg)

Use `references/index.json` to locate each original under `references/Pixel-Art-216/` (eight columns, left to right, top to bottom). Open the closest matches for every part of the request at full resolution. For matching actions, view every frame in the order given by `Pixel-Art-216/sequences.json` inside references. The viewer's preview speed does not specify the requested timing. Reading captions or listing files does not count as seeing the images. If you cannot view them, pause and report what is missing.

## Finish every part of the shot

**Cinematic realism, visible pixel craft and high detail are mandatory throughout.** Record the relevant reference filenames and specific qualities to match in pixel scale, shapes, palette, depth, light and detail. Preserve the requested composition and story.

**Plan and reserve time for every single detail.** Make a checklist by shot, region, asset, action and transition. Give each item dedicated drawing, lighting, motion, inspection and repair time as applicable. Include faces, fingers, clothing seams, props, distant architecture, ground, overhead structures, effects and in-betweens. Track unfinished work. Never rush the last shots, hide unfinished areas in darkness or drop small details because a scene is large. Use distance-appropriate detail while preserving the focal point.

**Light the entire scene.** Establish the position, color, strength and softness of each source. Check every surface from foreground to horizon and all four edges, including roofs and ceilings. Shape volumes with direct light, self-shadow, reflected light and material-specific highlights. Trace cast shadows away from each source onto the actual receiving surfaces. Anchor feet and objects with tight contact shadows. Let shadows soften with separation and respond to occlusion. Recheck highlights, reflections and shadows as subjects, lights and the camera move. A global tint cannot replace local lighting.

## Review, remake and verify

1. Open and inspect **every screenshot and rendered preview**, including every panel of a strip. Compare side by side with the relevant originals at display size, then inspect details with integer zoom. Scan the entire image systematically, including corners and gaps. Capture the first complete frame, each key pose, transitions and the final result.
2. Keep a compact review per screenshot with frame ID, reference ID, match (close, partial or poor) for each of pixel style, realism, detail, lighting and shadows, plus specific evidence and defects by location. Check for odd anatomy, disconnected joints, inconsistent faces, floating objects, broken perspective, clipping, stray pixels and missing shadows. Compare adjacent frames and playback for sliding, flicker, jumps, frozen details and broken loops.
3. **Any mismatch, oddity or bug requires another pass.** Repair the cause in CelForge. Redraw or reanimate the affected part from scratch when needed. Render the same view again, compare before and after against the reference, then recheck the full composition and neighboring frames for regressions. Repeat until every item matches the style and no visible defect remains. Never waive a defect because a pass count was reached.
4. Reopen the final export and inspect it at intended size and speed. Review every frame in order, using strips for coverage and crops for close checks. Revisit any failure from step 3. Only mark complete after all checks pass. If blocked, identify exactly what remains unresolved or unverified. Never claim an unseen frame passed.

Keep one session open, batch related edits, request compact receipts and reuse unchanged work. Keep large files and encoded images out of chat. Save time on repeated tool calls without cutting detail or review.

Run `python3 scripts/run.py` from the skill folder or use its absolute path from the project. Send JSON lines on stdin. Request only the command help you need with `{"tool":"inspect","help":"cinema"}`. Add `mcp` to the launch command for MCP stdio.
