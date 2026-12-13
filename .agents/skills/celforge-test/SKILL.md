---
name: celforge-test
description: Use CelForge Test to create, edit and review highly detailed cinematic pixel art and animation with realistic motion, lighting and shadows.
---

**ImageGen is permitted only for project-specific visual studies after the reference review below.** Use only CelForge to draw, animate, light, composite and render the production artwork. Scripts may drive CelForge and viewers may display images. Keep both generated studies and Pixel-Art-216 outside the production asset tree. Never insert, import, trace, sample, crop into, pixelate, project, warp or animate reference pixels in the video, even as temporary layers, textures, mattes or backgrounds. Build every visible element anew in CelForge by eye.

## Study the style

**Before planning, drawing or animating any new request, visually inspect the entire Pixel-Art-216 collection.** Open all four sheets with an image viewer, in order, from this skill folder.

- [Overview 1](references/overview-1.jpg)
- [Overview 2](references/overview-2.jpg)
- [Overview 3](references/overview-3.jpg)
- [Overview 4](references/overview-4.jpg)

Use `references/index.json` to locate each original under `references/Pixel-Art-216/` (eight columns, left to right, top to bottom). Open the closest matches for every part of the request at full resolution. For matching actions, view every frame in the order given by `Pixel-Art-216/sequences.json` inside references. The viewer's preview speed does not specify the requested timing. Reading captions or listing files does not count as seeing the images. If you cannot view them, pause and report what is missing.

## Generate the primary references before production

After viewing the pack, select relevant originals and supply them as visual inputs to ImageGen. Generate a coordinated library for the user's exact story. For a character scene start with roughly 12–20 distinct studies, expanding for each new subject, location or lighting setup. Group related views into clearly separated panels when useful.

- Give each lead full-body front, profile and three-quarter views, face and expression close-ups, hand interactions, costume details and key action poses.
- Cover each location with a wide composition, foreground, middle distance, background and alternate camera angles. Include the intended time, weather, key light, bounce and shadow direction.
- Show important props at useful angles and in use. Include material, effect and reflection studies and a composed lighting target for each shot.

Open every result. Compare against Pixel-Art-216 and the brief. Reject distorted anatomy, contradictory designs, weak lighting, accidental text and inconsistent pixel scales. Regenerate missing or weak views. Reuse the best generated views as inputs to keep identity and setting consistent. Save the selected studies separately in a project-specific reference folder. Index them by ID, filename, shot and subject. Record the intended native canvas, output size and scale separately.

**The selected generated images are now the main visual references.** Match their designs, proportions, framing, materials, pixel character, light and atmospheric depth as closely as possible in original CelForge pixels. Keep the requested action and correct defects in the studies. Keep the targets fixed during review. Never change them to excuse a weak render. If ImageGen is unavailable, report the missing stage and ask before substituting a pack-only workflow.

## Finish every part of the shot

**Cinematic realism, visible pixel craft and high detail are mandatory throughout.** Record the relevant reference filenames and specific qualities to match in pixel scale, shapes, palette, depth, light and detail. Preserve the requested composition and story.

**Plan and reserve time for every single detail.** Make a checklist by shot, region, asset, action and transition. Give each item dedicated drawing, lighting, motion, inspection and repair time as applicable. Include faces, fingers, clothing seams, props, distant architecture, ground, overhead structures, effects and in-betweens. Track unfinished work. Never rush the last shots, hide unfinished areas in darkness or drop small details because a scene is large. Use distance-appropriate detail while preserving the focal point.

**Light the entire scene.** Establish the position, color, strength and softness of each source. Check every surface from foreground to horizon and all four edges, including roofs and ceilings. Shape volumes with direct light, self-shadow, reflected light and material-specific highlights. Trace cast shadows away from each source onto the actual receiving surfaces. Anchor feet and objects with tight contact shadows. Let shadows soften with separation and respond to occlusion. Recheck highlights, reflections and shadows as subjects, lights and the camera move. A global tint cannot replace local lighting.

## Require a separate critical reviewer

Use a distinct vision-capable review agent who did no production work. Delegate through the host's agent tool when permitted. Give the reviewer [REVIEWER.md](REVIEWER.md), the brief, selected reference files and index, shot dimensions, timing, revision, screenshots, ordered frames and export as available. Require direct visual inspection. Do not prime the reviewer with the artist's conclusions. If delegation is unavailable or requires permission, prepare this handoff for a separate session and report independent review pending. Never label self-review as independent approval.

1. Request an independent review of the first fully lit frame for each shot before extending it. Then request a separate review of key poses, in-betweens, transitions and playback. Have the reviewer inspect every screenshot, including every panel of each strip. Supply native views and integer-enlarged detail crops.
2. Keep the reviewer's findings by frame and location. For every mismatch, oddity or bug, fix the cause in CelForge. Remake the affected artwork or movement when needed. Render the same view and neighboring frames, then send them back for independent retesting. Repeat until clean. Never stop solely because a pass count was reached.
3. Reopen the finished export. Require another independent review of every shot and frame in sequence against the primary studies, including lighting, resolution, motion and cross-shot continuity. After any change, repeat affected reviews and verify the new export. Only report completion after the reviewer passes the current export with no outstanding issues. Disclose any blocked check or unresolved defect.

Keep one session open, batch related edits, request compact receipts and reuse unchanged work. Keep large files and encoded images out of chat. Save time on repeated tool calls without cutting detail or review.

Run `python3 scripts/run.py` from the skill folder or use its absolute path from the project. Send JSON lines on stdin. Request only the command help you need with `{"tool":"inspect","help":"cinema"}`. Add `mcp` to the launch command for MCP stdio.
