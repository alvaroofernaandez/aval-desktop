# Previews: images and visual design proposals you can see (2026-12-08)

The owner says image attachments and visual design proposals must show their preview, and must do what gentle-shell-gpui does.

Shared rules: SPEC-more.md "Shared rules" and PLAIN.md. Every string in the window is plain words.

## What the reference does (docs/features.md, crates/core/src/image_viewer.rs)
**Attachments.**
- Images wait in the composer as numbered thumbnails (#1, #2 in send order, so "in image 2" works), the same size as file tiles, each with ×.
- The sent message shows the same tiles.
- Images over 20 MB are refused. Models without image input refuse images. Shell commands refuse attachments.

**Image viewer** (file viewer).
- Formats: PNG, JPEG, WebP, ICO, SVG.
- Zoom is Fit (never upscales past 100 %) or a scale from 10 % to 800 %, in steps of ×1.25.
- The header shows the format and the pixel size.

**Gentle Design.**
- The agent's design canvas waits in the title bar's instance tray: a circle that counts what agents opened, with a badge in the colour of the one that most needs a look (red error, gold loading or waiting, green ready).
- From the tray it opens in a floating card, bottom-right:
  - drag the header to move it, and any edge to resize it;
  - double-click or the button maximizes it; Restore or Esc puts it back;
  - − hides it to the tray, and × closes it.
- The page reloads live as the design changes. Comments and "Implement" go back to the conversation.

**HTML pages.**
- An agent page is a card in the conversation. Open runs it in place of the conversation, in an isolated web view.
- It has no network unless the agent declares origins, and the card says which. It has no access to files or the app.
- If the page asks to open a link, you confirm first.

Scope note for both boards' footnotes:
- On 2026-12-08 the owner reversed part of issues.md #27, so design proposals and agent pages now get a sandboxed preview card.
- There is still no general browsing and no device simulators.

## 1. ImagePreview.dc.html: images before and after you send (1280×820, interactive)
- **Composer strip.**
  - Image tiles show the picture itself. Draw believable content with divs: a small app screenshot, a design mockup, a photo-like gradient. Never a grey box.
  - Each tile has the badge #1 and ×.
  - Hover shows a 240 px peek above the tile with the name and "1280 × 800 · 240 KB".
  - A click opens the viewer.
- **Viewer** (over the conversation, backdrop dimmed):
  - the image fits the space, on a soft checkerboard when it is transparent;
  - the top bar shows "#2 of 3 · login-before.png";
  - zoom controls: "Fit", the % value, "−" and "+";
  - ← → move between the images; Esc closes;
  - before sending, "Remove from message"; after sending, "Copy image" and "Show in Finder".
- **Sent message:** 96 px thumbnails in the bubble. A click opens the same viewer.
- **Images the agent reads or makes** (a screenshot it took, an image it wrote): an image card in the transcript with the picture, its name and Open (the viewer).
- **Refused, in plain words:**
  - "This model can't see images. Pick another model or remove the image."
  - "Too big to send (24 MB). The limit is 20 MB."
  - "Folders can't be attached."
- **Scenes:** compose, peek, viewer, zoom (200 %), sent, agent, refused.
- **Interaction:**
  - clicking a tile opens the viewer on it; ←/→ and the zoom controls work;
  - no timers are needed, so no loop.
  - Still write a node test that renders every scene in both themes and checks that every hole resolves.

## 2. DesignPreview.dc.html: design proposals you can see (1280×820, interactive, plays itself)
- **In the transcript:** when the agent proposes a visual design, a "Design proposal" card shows live thumbnails of the page, never a bare link.
  - With options, it shows A / B / C side by side, each with "Use this one".
  - Card buttons: Open, Open in browser.
- **Open:** a floating preview card flies out of the thumbnail (FLIP, 420 ms, ease_out_quint) to the bottom-right.
  - Header: an LED (live), the title, "Updated just now", and Reload, Open in browser, Maximize, Hide, Close.
  - Under the header, one muted line: "Runs on its own: no internet, no access to your files." If the agent declared origins, the line says which: "Can load fonts from fonts.googleapis.com".
  - Drag the header to move it, and the edges to resize it. Maximize fills the pane; Esc restores it.
- **Comment:**
  - press "Comment", then click the preview to drop a pin, and type "Make the button bigger";
  - "Send to builder" posts it to the conversation as your message, with a small crop of the spot.
  - "Build this" asks the agent to implement the chosen option.
- **Live update:** when the agent changes the design, the LED thinks, the page cross-fades, and a pill says "Updated · 2 changes" for 2 s.
- **Tray:** Hide flies the card into a circle in the title bar with the badge "1".
  - Its list shows "Login screen · opened by builder · Ready". Click a row to open it, eye to show or hide, × to close.
  - The badge colours are green ready, amber loading, red error.
- **The page asks to open a link:** "This page wants to open example.com", with "Open" and "Don't open" (focused).
- **The mock design inside the preview:** a "Sign in" screen in 3 options (A centred card, B split with an image panel, C minimal).
  - Draw it with divs in a neutral style that is clearly the agent's page, not aval's chrome.
- **Prototype play (about 20 s loop, Take over / Replay as in Onboarding):**
  1. the agent message appears, and the proposal card builds in with 3 thumbnails;
  2. the pointer opens B, and the card flies out;
  3. the pointer drops a comment pin and types, then presses "Send to builder";
  4. the card shows Updating, then the cross-fade and the pill;
  5. the pointer presses "Use this one";
  6. Hide flies the card into the tray (badge 1).
- **Scenes:** play, proposal, open, comment, updating, maximized, tray, link.
- **Reduce motion:** no flights or cross-fades; the states switch at once.
- **Test:** a node test with a mock DCLogic and a fake clock (as more/test-water.mjs and welcome/test-welcome.mjs): every scene in both themes, every hole resolves, and the loop timeline.
