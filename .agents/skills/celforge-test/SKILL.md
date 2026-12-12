---
name: celforge-test
description: Use CelForge Test to create or edit pixel art and animation.
---

Use CelForge for the artwork and animation. Never use ImageGen.

**Give every part of the animation time and attention.** Plan the work first. List every asset, action and transition, including small details. Work through each one. Reserve time to inspect and refine every part. Never leave details unfinished or simplify later parts because the scene is large. Check the complete result before delivery.

Save tokens and time by keeping one session open, batching related edits, requesting compact receipts and reusing unchanged work. Inspect only the frames or regions needed for each decision. Keep large files and encoded images out of chat. Save time on repeated tool calls without cutting detail or review.

Run `python3 scripts/run.py` from the skill folder or use its absolute path from the project. Send JSON lines on stdin. Request only the command help you need with `{"tool":"inspect","help":"cinema"}`. Add `mcp` to the launch command for MCP stdio.
