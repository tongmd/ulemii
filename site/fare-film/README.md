# From chat to mini app

[Watch the film and try the fare checker](index.html) · [TikTok](vertical.mp4) · [X](x.mp4)

## TikTok copy

Watch a chat turn into a mini app. Ulemii remembers I usually check a bag, compares the full fares, then changes its pick when I pack light. Next trip, I can just edit the prices. Demo fares. Apply for trial at ulemii.com.

## X copy

Tell Ulemii you usually check a bag. It adds the fee and finds that Standard saves $35. Flying with a free carry-on this time? Basic saves $20. Ask for a mini app and reuse it on your next trip. Demo fares. Apply for trial at https://ulemii.com/.

## Production files

Both MP4s run for 25 seconds at 30 fps, with H.264 video, AAC audio, English narration and open captions. The portrait cut is 1080 × 1920. The landscape cut is 1920 × 1080.

- The official bear and conversation come from [bear.png](../../assets/bear.png) and [chat.png](../../assets/readme/chat.png). The animation reveals the original chat in stages and adds editorial highlights and totals.
- The typed request and calculator are staged for this film. The calculator follows the [Fare check example](../../assets/readme/fare.gif), including the change from $189 to $179. The preview computes the same comparison in the browser using sample fares.
- The original repository assets are copyright 2026 Tong Zhang. Include [LICENSE](LICENSE) with distributions.
- The speech and instrumental were generated for this film with OpenAI Sound. The editable audio tracks are `narration.m4a` and `bed.m4a`. The instrumental intro repeats before the closing chord. The renderer mixes and limits the two tracks.
- Edit the timeline, captions and artwork in [render.py](render.py). Run `python3 site/fare-film/render.py` from the repository root with Pillow, NumPy and FFmpeg with libx264 on the executable path. To review stills, run the same command with `--preview` and an existing directory as its argument.
- The renderer uses local macOS fonts. Set `FILM_FONT_DIR` to a compatible fonts directory containing HelveticaNeue.ttc, Menlo.ttc and Supplemental/Georgia Italic.ttf. Font files stay on the rendering machine.

## Website handoff

Open `index.html` locally. The small-screen player uses the portrait cut up to 600 CSS pixels. Reset restores the demo fares. A native video player and the transcript remain available with JavaScript disabled.

For a static deployment under `/fare-film/`, publish index.html, film.css, demo.js, both MP4s, poster.jpg, portrait.jpg and LICENSE together. Serve the repository's bear.png and favicon-96x96.png under `/assets/`. The trial button uses the form linked from the Ulemii homepage.

After deployment, check playback and seeking on a phone and desktop, change the bag setting and follow **Apply for trial** to the trial form.
