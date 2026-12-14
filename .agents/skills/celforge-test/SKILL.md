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

## Plan the full film

After the initial visual study, assign a dedicated planning agent [PLANNER.md](PLANNER.md), the original prompt, script and reference paths. Have it plan every shot, direct the following study stage and check the locked plan against every requirement before drawing. The coordinator can run ImageGen on the planner's behalf. Keep the planner, drawing agent and reviewer distinct.

## Generate the primary references before production

After viewing the pack, select relevant originals and supply them as visual inputs to ImageGen. Generate a coordinated library for the user's exact story. For a character scene start with roughly 12–20 distinct studies, expanding for each new subject, location or lighting setup. Group related views into clearly separated panels when useful.

- Give each lead full-body front, profile and three-quarter views, face and expression close-ups, hand interactions, costume details and key action poses.
- Cover each location with a wide composition, foreground, middle distance, background and alternate camera angles. Include the intended time, weather, key light, bounce and shadow direction.
- Show important props at useful angles and in use. Include material, effect and reflection studies and a composed lighting target for each shot.

Open every result. Compare against Pixel-Art-216 and the brief. Reject distorted anatomy, contradictory designs, weak lighting, accidental text and inconsistent pixel scales. Regenerate missing or weak views. Reuse the best generated views as inputs to keep identity and setting consistent. Save the selected studies separately in a project-specific reference folder. Index them by ID, filename, shot and subject. Record the intended native canvas, output size and scale separately.

**The selected generated images are now the main visual references.** Match their designs, proportions, framing, materials, pixel character, light and atmospheric depth as closely as possible in original CelForge pixels. Keep the requested action and correct defects in the studies. Keep the targets fixed during review. Never change them to excuse a weak render. If ImageGen is unavailable, report the missing stage and ask before substituting a pack-only workflow.

## Coordinate production and review

Assign all drawing, animation and repairs to a dedicated vision-capable drawing agent following [DRAWING.md](DRAWING.md). Use a different, read-only vision agent for [REVIEWER.md](REVIEWER.md). Give both the production rules, shot plan and actual reference files. Only the drawing agent edits the art. The coordinator tracks coverage and returns every defect to the artist. Use the host’s delegation tools when permitted. Otherwise prepare separate session handoffs and mark unperformed roles pending. Never simulate independent approval.

For each shot, lock a high-resolution composition study and matching detail views before drawing. Resolve contradictions in the studies first. Record the native grid, intended framing, landmarks, lighting and permitted motion changes. Require an exact visual match at the corresponding reference poses, including peripheral detail. Between poses preserve identity, materials, pixel density and lighting while following the action. Recreate the design by eye. Do not copy pixels or freeze the action to match a still.

## Finish every part of the shot

**Cinematic realism, visible pixel craft and high detail are mandatory throughout.** Record the relevant reference filenames and specific qualities to match in pixel scale, shapes, palette, depth, light and detail. Preserve the requested composition and story.

**Plan and reserve time for every single detail.** Make a checklist by shot, region, asset, action and transition. Give each item dedicated drawing, lighting, motion, inspection and repair time as applicable. Include faces, fingers, clothing seams, props, distant architecture, ground, overhead structures, effects and in-betweens. Track unfinished work. Never rush the last shots, hide unfinished areas in darkness or drop small details because a scene is large. Use distance-appropriate detail while preserving the focal point.

**Light the entire scene.** Establish the position, color, strength and softness of each source. Check every surface from foreground to horizon and all four edges, including roofs and ceilings. Shape volumes with direct light, self-shadow, reflected light and material-specific highlights. Trace cast shadows away from each source onto the actual receiving surfaces. Anchor feet and objects with tight contact shadows. Let shadows soften with separation and respond to occlusion. Recheck highlights, reflections and shadows as subjects, lights and the camera move. A global tint cannot replace local lighting.

## Require a separate critical reviewer

Use a distinct vision-capable review agent who did no production work. Delegate through the host's agent tool when permitted. Give the reviewer [REVIEWER.md](REVIEWER.md), the brief, selected reference files and index, shot dimensions, timing, revision, screenshots, ordered frames and export as available. Require direct visual inspection. Do not prime the reviewer with the artist's conclusions. If delegation is unavailable or requires permission, prepare this handoff for a separate session and report independent review pending. Never label self-review as independent approval.

1. Request an independent review of the first fully lit frame for each shot before extending it. Then request a separate review of key poses, in-betweens, transitions and playback. Have the reviewer inspect every screenshot, including every panel of each strip. Supply native views and integer-enlarged detail crops.
2. Keep the reviewer's findings by frame and location. Return every mismatch, oddity or bug to the drawing agent for repair or a full redraw in CelForge. Render the same view and neighboring frames, then send them back for independent retesting. Repeat until clean. Never stop solely because a pass count was reached.
3. Reopen the finished export. Require another independent review of every shot and frame in sequence against the primary studies, including lighting, resolution, motion and cross-shot continuity. After any change, repeat affected reviews and verify the new export. Require two consecutive clean full reviews of the same export, first by shot and then as a continuous film with a fresh detail sweep. Any change resets both reviews. Only report completion with full coverage and no outstanding issues. Disclose any blocked check or unresolved defect.

## Reduce repeated work

Keep each role in a persistent session. Share the original brief, plan and file index once per agent. Pass revision IDs, changed fields, affected frames and issue IDs on subsequent turns. Store detailed notes locally. Group identical observations only with explicit coverage. Reopen the actual visual evidence for each required pass. Preserve full resolution, timing, all studies and both final reviews.

Keep the CLI open. Batch compatible edits. Group crops by frame and pass so they share a single native render. For sequential inspection export once with `{"tool":"export","cinema":true,"path":"r1.apng","sequence":true}` and open the lossless files in `r1.frames/` locally for both passes. Use a fresh path for each revision. Avoid resending encoded pixels as text. Review completed shots while the artist works on independent material after first-frame approval. Recheck all dependencies after revisions.

Run `python3 scripts/run.py` from the skill folder or use its absolute path from the project. Send JSON lines on stdin. Request only the command help you need with `{"tool":"inspect","help":"cinema"}`. Add `mcp` to the launch command for MCP stdio.
