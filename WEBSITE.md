# Website

Ditch dGPU's website is a lightweight, static site published from the `website` branch.

- Target URL: https://tirthsaraiya29.github.io/ditch-dgpu/
- Source branch: `website`
- Entry point: `index.html`
- Styles: `assets/site.css`
- Interactions: `assets/site.js`

## Product-accuracy policy

The repository currently documents an early-stage architecture and design direction. The site must distinguish intended architecture from implemented and validated software.

Do not add download buttons, compatibility promises, performance numbers, screenshots of a non-existent application, or claims of working features until they are supported by code, repeatable tests, and documented release evidence.

The hero terminal, memory map and interface previews are expressly labelled conceptual. Hardware paths are design targets, not confirmed compatibility.

## Publishing from a branch

The intended publishing configuration is GitHub Pages **Deploy from a branch**, using branch `website` and folder `/(root)`. GitHub Pages can publish static files directly when commits are pushed to that branch; a custom workflow is not required.

A repository administrator must select this once in **Repository Settings → Pages → Build and deployment → Source → Deploy from a branch**, then choose `website` and `/(root)`, and save. This setting is repository configuration, not a file in the branch.

GitHub does not run absent workflow files. The previous Actions-based publisher has been removed from this branch; branch-based publishing must be selected in Pages settings before future pushes to `website` will automatically publish.

## Design direction

The site is OpenCode-led: a monochrome, monospace-first editorial system, bracketed navigation, terminal-native product framing, fine rules, flat surfaces and restrained hierarchy. Nothing-inspired details are used sparingly: a dot-matrix mark, small geometric motifs and one signal-red accent. No copied logos, screenshots, assets or proprietary fonts are used.
