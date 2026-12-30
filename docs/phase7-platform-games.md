# Phase 7: platform and game foundation

Use the same Alpha Core browser VM and checked maps; no hand-written per-app game logic.
- `examples/apps/arena.alpha`: typed Canvas commands, inline sprites, chart, input, frame events, collision and motion primitives.
- `examples/apps/wireframe.alpha`: bounded vertices, edges, yaw, pitch, scaling. A wireframe renderer; not a GPU 3D engine.
- `examples/apps/platform.alpha`: capability buttons return `{ok,capability,value}`. Deny by default. Simulator returns fictional values. Visibility lifecycle reports active/inactive.
- `alpha app build core SOURCE WASM HTML --ssr`: escaped inert initial markup, then the same validated VM takes over.
- `alpha app pwa core SOURCE WASM NEW_DIRECTORY`: installable manifest and scope-limited service worker cache for offline play on localhost or HTTPS. No automatic publication.
- `alpha app desktop core SOURCE WASM NEW_DIRECTORY POLICY`: Electron shell with context isolation and sandbox; native file selection (bounded UTF-8 text), explicit menu, dialog and notification. No arbitrary filesystem paths or network from Alpha. Camera is denied.
- `alpha app mobile core SOURCE WASM NEW_DIRECTORY POLICY`: Capacitor-ready Android/iOS project using simulator mode. Native device plugins and actual Android/iOS SDK builds are not included. User runs npm install and platform SDK steps locally; real device permissions must be tested before release.

For a desktop development preview, run `npm install` and `npm start` in the generated directory. This is not a signed installer. For mobile, use `npm install`, `npx cap add android` or `npx cap add ios`, and the platform SDK. All outputs are create-only.

Drawing is a bounded Canvas/SVG and wireframe foundation. Audio/video playback exists as checked inline media. Full physics/game engines, native camera/hardware integrations and signed installers are extension work, not claimed complete.
