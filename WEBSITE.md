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

The hero terminal, memory map, system architecture diagram, benchmark quality gates and interface previews are conceptual descriptions of the target system (not screenshots, live telemetry, benchmark results or implemented capabilities). Hardware paths (Vulkan iGPU, CPU SIMD, Snapdragon/ARM64, Apple Silicon/MLX, and capability-gated NPU), SSD streaming, and model targets (Dense decoder, MoE, and Dory 2.0 4B loops 1..4) are design targets, not confirmed compatibility. Apple Silicon/MLX is unvalidated on Linux hosts, and no model weights are stored or verified on disk.

## Publishing from a branch

The intended publishing configuration is GitHub Pages **Deploy from a branch**, using branch `website` and folder `/(root)`. GitHub Pages can publish static files directly when commits are pushed to that branch; a custom workflow is not required.

A repository administrator must select this once in **Repository Settings > Pages > Build and deployment > Source > Deploy from a branch**, then choose `website` and `/(root)`, and save. This setting is repository configuration, not a file in the branch.

GitHub does not run absent workflow files. The previous Actions-based publisher has been removed from this branch; branch-based publishing must be selected in Pages settings before future pushes to `website` will automatically publish.

## Design direction

The site uses a product-led editorial system: expressive sans-serif display typography, readable body copy, precise monospace utility labels, generous spacing, fine rules and flat surfaces. OpenCode informs technical clarity and product framing; Nothing informs the restrained dot-matrix identity and use of negative space. A single signal-red accent carries emphasis. No copied logos, screenshots, assets or proprietary fonts are used.

## Experience improvements

- A layered system map explains the relationship between interaction surfaces, the agent control plane, the inference engine, project tools and execution backends.
- A benchmark quality-gates section describes the inference, agent and visual-interaction measurements required before publishing performance claims.
- Navigation exposes the architecture, workflow, hardware, interfaces, benchmarks and roadmap sections.
- Responsive breakpoints cover wide desktop, compact desktop/tablet and mobile layouts; theme selection follows the operating-system preference until explicitly changed.
- Motion is intentionally restrained and respects the reduced-motion preference.

## Validation status

Source-level checks include HTML tag/ID/anchor consistency, JavaScript syntax, CSS brace balance, palette checks, em-dash checks (antislop R-02), and `scripts/check-clean-brand.sh`. Real-browser visual inspection, assistive-technology review and Lighthouse/Core Web Vitals measurement remain outstanding.
